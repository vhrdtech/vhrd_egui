//! The shell's frame recording (WID-11): frame begin and end, repaint causes, the display's refresh, the
//! readout's held numbers and the one repaint that lets it say "idle".

use std::time::Duration;

use ve_basics::perf::{Cause, FrameBegin, FrameEnd, Readout, Recorder, RingRecorder, Settings};

use crate::process::{FrameFacts, Process, ProcessSettings};

/// Repaint causes taken from one frame; further ones are left out.
pub const CAUSES_PER_FRAME_MAX: usize = 16;

/// The scope the `logic` of all widgets runs in: one row for all of them, so it names no widget. One scope per
/// widget would double the shell's recording cost per frame and halve how many widgets fit [`NAMES_MAX`].
///
/// [`NAMES_MAX`]: ve_basics::perf::NAMES_MAX
pub const LOGIC_SCOPE: &str = "logic";

/// How often the display's refresh rate is read again, in nanoseconds (the window may move to another monitor).
const REFRESH_RECHECK_NS: u64 = 2_000_000_000;

/// How long after the recorder's idle line ([`Settings::idle_after`]) the shell wakes once to show the readout as idle.
const IDLE_MARGIN: Duration = Duration::from_millis(100);

/// A frame with no repaint request behind it and input in it.
const INPUT: Cause<'static> = Cause::named("input");
/// A frame with neither: the window was resized, exposed or woken by the system.
const SYSTEM: Cause<'static> = Cause::named("window or system");

/// A recorded frame that ended, as the next begin knows it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ended {
    /// Its begin, on the recorder's clock.
    pub(crate) start_ns: u64,
    /// Its CPU time: the host's, else the shell's ui.
    pub(crate) cpu: Duration,
    /// The UI thread's faults from its begin to the next.
    pub(crate) faults: ve_os::Faults,
}

/// The recorder's clock, for what times the frame beside it (CHR-32's warm gate).
pub(crate) struct RecorderClock(pub(crate) Recorder);

impl ve_basics::perf::Clock for RecorderClock {
    fn now_ns(&self) -> u64 {
        self.0.now_ns()
    }
}

pub(crate) struct Perf {
    pub(crate) recorder: Recorder,
    pub(crate) readout: Readout,
    /// The host's CPU time of the previous frame, to hand on after the next begin.
    host_cpu: Option<Duration>,
    /// What asked for this frame, taken at its first pass.
    causes: Vec<egui::RepaintCause>,
    /// This frame is recorded: it began in the first pass and ends with the last.
    recording: bool,
    /// This frame had input.
    input: bool,
    /// When the last recorded frame ended, on the recorder's clock.
    last_end_ns: Option<u64>,
    refresh_read_ns: Option<u64>,
    /// The UI thread's faults, the process's memory, the stall log (CHR-28).
    pub(crate) process: Process,
    /// The last frame was recorded: the faults until the next begin are its own.
    booked: bool,
    /// The recorded frame under way or last ended, for its stall check at the next begin.
    frame: Option<FrameFacts>,
    /// The shell's ui time of the last recorded frame, its CPU time when the host gives none.
    ui_time: Duration,
    /// The recorded frame that ended before this one began, until [`Self::take_ended`]; `None` when the last
    /// frame was not recorded.
    ended: Option<Ended>,
}

impl Perf {
    /// Call it on the UI thread: it opens the thread's stat file.
    pub(crate) fn new(
        recorder: Option<Recorder>,
        readout: Readout,
        process: ProcessSettings,
    ) -> Self {
        let recorder = recorder.unwrap_or_else(|| {
            Recorder::new(
                RingRecorder::new(Settings::default()).expect("the default settings are valid"),
            )
        });
        Self {
            recorder,
            readout,
            host_cpu: None,
            causes: Vec::new(),
            recording: false,
            input: false,
            last_end_ns: None,
            refresh_read_ns: None,
            process: Process::new(process),
            booked: false,
            frame: None,
            ui_time: Duration::ZERO,
            ended: None,
        }
    }

    /// What the host knows: the previous frame's whole CPU time and, through `refresh_hz`, the display's refresh
    /// rate, read again every [`REFRESH_RECHECK_NS`] (the window may move to another monitor).
    pub(crate) fn host(
        &mut self,
        cpu: Option<Duration>,
        refresh_hz: Option<&dyn Fn() -> Option<f32>>,
    ) {
        if !self.recorder.is_enabled() {
            return;
        }
        self.host_cpu = cpu;
        let Some(read) = refresh_hz else {
            return;
        };
        let now = self.recorder.now_ns();
        let due = self
            .refresh_read_ns
            .is_none_or(|t| now.saturating_sub(t) >= REFRESH_RECHECK_NS);
        if due {
            self.refresh_read_ns = Some(now);
            self.recorder.set_display_hz(read());
        }
    }

    /// When this frame began, while it is recorded.
    pub(crate) fn frame_start(&self) -> Option<u64> {
        self.recording
            .then(|| self.frame.map(|f| f.start_ns))
            .flatten()
    }

    /// The recorded frame that ended before this one began, in every pass of this frame.
    pub(crate) fn ended(&self) -> Option<&Ended> {
        self.ended.as_ref()
    }

    /// The recorded frame that ended before this one began, once: egui's later passes of a frame get `None`.
    pub(crate) fn take_ended(&mut self) -> Option<Ended> {
        self.ended.take()
    }

    /// This frame is recorded: scopes go into it.
    pub(crate) fn recording(&self) -> bool {
        self.recording
    }

    /// At the start of the shell's ui. egui may run several passes for one painted frame: only the first begins it.
    pub(crate) fn begin(&mut self, ctx: &egui::Context) {
        if !self.recorder.is_enabled() || ctx.current_pass_index() > 0 {
            return;
        }
        // Before the frame begins, so a frame after a pause first shows how long it was idle.
        self.readout.update(&*self.recorder);
        self.causes = ctx.repaint_causes();
        self.input = ctx.input(|i| !i.events.is_empty() || i.pointer.is_moving());
        // The shell's own wake-up to show "idle" is not the app's frame: nothing but its request, after a quiet
        // second. egui lists every request of the last pass, delayed ones too, so the time decides.
        let now = self.recorder.now_ns();
        let idle_after = self.recorder.settings().idle_after;
        let quiet = self
            .last_end_ns
            .is_none_or(|t| Duration::from_nanos(now.saturating_sub(t)) >= idle_after);
        let own_wakeup = quiet
            && !self.input
            && !self.causes.is_empty()
            && self.causes.iter().all(|c| c.file == file!());
        // The faults since the last begin belong to the frame that ended, its tail included; before this frame
        // begins, so they count into that one, as its stall check does.
        let faults = self.process.faults(&self.recorder, self.booked);
        self.ended = self.frame.take().map(|frame| {
            let cpu = self.host_cpu.unwrap_or(self.ui_time);
            self.process.check_stall(&self.recorder, frame, cpu, faults);
            Ended {
                start_ns: frame.start_ns,
                cpu,
                faults,
            }
        });
        self.recording = !own_wakeup;
        self.booked = self.recording;
        if !self.recording {
            self.recorder.close_tail();
            return;
        }
        self.recorder.frame_begin(FrameBegin {
            continuous: ctx.requested_repaint_last_pass(),
        });
        if let Some(cpu) = self.host_cpu.take() {
            self.recorder.previous_frame_cpu(cpu);
        }
        let swap_before_bytes = if quiet {
            self.process.after_pause(&self.recorder)
        } else {
            None
        };
        self.frame = Some(FrameFacts {
            start_ns: now,
            swap_before_bytes,
            after_pause: quiet && self.last_end_ns.is_some(),
        });
    }

    /// Checks the last frame for a stall when no begin comes after it, by the shell's ui time: the host tells its own
    /// number only with the next frame.
    pub(crate) fn finish(&mut self) {
        if self.recording {
            return;
        }
        let Some(frame) = self.frame.take() else {
            return;
        };
        let faults = self.process.faults(&self.recorder, self.booked);
        self.booked = false;
        self.process
            .check_stall(&self.recorder, frame, self.ui_time, faults);
    }

    /// At the end of the shell's ui; a pass egui will discard is not the end of the frame.
    pub(crate) fn end(&mut self, ctx: &egui::Context) {
        if !self.recording || ctx.will_discard() {
            return;
        }
        self.recording = false;
        let mut causes = [SYSTEM; CAUSES_PER_FRAME_MAX];
        let mut n = 0;
        if self.input {
            causes[0] = INPUT;
            n = 1;
        }
        // The shell's own idle request is never why a frame was painted: its wake-up is not recorded.
        let asked = self.causes.iter().filter(|c| c.file != file!());
        for (slot, c) in causes[n..].iter_mut().zip(asked) {
            *slot = Cause {
                file: c.file,
                line: c.line,
                reason: &c.reason,
            };
            n += 1;
        }
        self.recorder.frame_end(&FrameEnd {
            causes: &causes[..n.max(1)],
        });
        let end = self.recorder.now_ns();
        self.last_end_ns = Some(end);
        if let Some(f) = &self.frame {
            self.ui_time = Duration::from_nanos(end.saturating_sub(f.start_ns));
        }
        // One wake-up once the app goes quiet, so the readout can say so.
        ctx.request_repaint_after(self.recorder.settings().idle_after + IDLE_MARGIN);
    }
}

#[cfg(test)]
mod tests {
    use ve_alloc_count::{CountingAlloc, thread_allocs};

    use super::*;

    #[global_allocator]
    static ALLOC: CountingAlloc = CountingAlloc;

    /// This thread's: the other tests run on threads of their own and allocate meanwhile.
    fn allocs() -> u64 {
        thread_allocs()
    }

    /// WID-11, review finding 18: what the shell's own recording allocates per frame once the recorder's name and
    /// cause tables hold their entries: one vector, egui's `repaint_causes` copy (the shell's own idle request
    /// is in it every frame).
    #[test]
    fn recording_a_frame_allocates_only_egui_s_cause_list() {
        let ctx = egui::Context::default();
        let mut perf = Perf::new(None, Readout::default(), ProcessSettings::default());
        let mut measured = Vec::new();
        for i in 0..12 {
            let mut n = 0;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let before = allocs();
                perf.begin(ui.ctx());
                perf.end(ui.ctx());
                n = allocs() - before;
                if i % 3 == 0 {
                    ui.ctx().request_repaint();
                }
            });
            out.textures_delta.clear();
            measured.push(n);
        }
        let steady = &measured[4..];
        assert!(steady.iter().all(|&n| n == 1), "{measured:?}");
    }
}

/// CHR-28: the UI thread's faults and the stall log, on frames run as the shell runs them.
#[cfg(test)]
mod process_tests {
    use std::hint::black_box;

    use ve_basics::perf::{Breakdown, CounterStats};

    use super::*;
    use crate::process::{MAJOR_FAULTS, MINOR_FAULTS, ProcessSettings};

    /// One frame through `perf`, with `work` inside it.
    fn frame(ctx: &egui::Context, perf: &mut Perf, mut work: impl FnMut(&Recorder)) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            perf.begin(ui.ctx());
            work(&perf.recorder);
            perf.end(ui.ctx());
            ui.ctx().request_repaint();
        });
        out.textures_delta.clear();
    }

    /// Fresh pages fault on their first touch: the faults between two begins count into the frame that ended.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_ui_thread_s_faults_count_into_the_frame_that_ended() {
        let ctx = egui::Context::default();
        let mut perf = Perf::new(None, Readout::default(), ProcessSettings::default());
        frame(&ctx, &mut perf, |_| {});
        frame(&ctx, &mut perf, |_| {
            // 8 MiB of fresh memory, written once: a fault per page, or per 2 MiB with transparent huge pages.
            let pages = vec![1u8; 8 << 20];
            black_box(&pages);
        });
        frame(&ctx, &mut perf, |_| {});
        let mut counters: Vec<CounterStats> = Vec::new();
        perf.recorder
            .counters(perf.recorder.last(Duration::from_secs(60)), &mut counters);
        let minor = counters
            .iter()
            .find(|c| &*c.name == MINOR_FAULTS)
            .unwrap_or_else(|| panic!("{counters:?}"));
        assert!(minor.worst >= 4, "{minor:?}");
    }

    #[test]
    fn faults_off_count_nothing_and_say_why() {
        let ctx = egui::Context::default();
        let settings = ProcessSettings {
            faults: false,
            ..ProcessSettings::default()
        };
        let mut perf = Perf::new(None, Readout::default(), settings);
        for _ in 0..3 {
            frame(&ctx, &mut perf, |_| {
                black_box(vec![1u8; 1 << 20]);
            });
        }
        let mut counters: Vec<CounterStats> = Vec::new();
        perf.recorder
            .counters(perf.recorder.last(Duration::from_secs(60)), &mut counters);
        // Only the fault counters: with ve_basics's alloc-count on (feature unification), allocations count too.
        assert!(
            !counters
                .iter()
                .any(|c| [MAJOR_FAULTS, MINOR_FAULTS].contains(&&*c.name)),
            "{counters:?}"
        );
    }

    /// OS-3: the swap rehearsal's switch-back rows come from here. The frame that ended is handed out at the next
    /// begin, with its begin, the host's CPU time and its faults; once, so egui's later passes do not repeat it.
    #[test]
    fn the_frame_that_ended_is_handed_out_once_at_the_next_begin() {
        let ctx = egui::Context::default();
        let mut perf = Perf::new(None, Readout::default(), ProcessSettings::default());
        let mut starts = Vec::new();
        let mut ended = Vec::new();
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                perf.begin(ui.ctx());
                starts.push(perf.frame_start());
                ended.push(perf.take_ended());
                assert!(perf.take_ended().is_none(), "handed out once");
                perf.end(ui.ctx());
                ui.ctx().request_repaint();
            });
            out.textures_delta.clear();
            perf.host(Some(Duration::from_millis(7)), None);
        }
        assert!(ended[0].is_none(), "no frame before the first");
        // Each frame hands out the one that began before it.
        for (e, start) in ended[1..].iter().zip(&starts) {
            let e = e.unwrap_or_else(|| panic!("{ended:?}"));
            assert_eq!(Some(e.start_ns), *start);
            assert_eq!(e.cpu, Duration::from_millis(7));
        }
    }

    /// A frame whose CPU time, as the host gives it before the next frame, reaches the threshold is kept with its
    /// scopes; a short one is not.
    #[test]
    fn a_long_frame_goes_into_the_stall_log_with_its_scopes() {
        let ctx = egui::Context::default();
        let mut perf = Perf::new(None, Readout::default(), ProcessSettings::default());
        frame(&ctx, &mut perf, |rec| {
            let _s = rec.scope("load");
        });
        perf.host(Some(Duration::from_millis(250)), None);
        frame(&ctx, &mut perf, |_| {});
        perf.host(Some(Duration::from_millis(2)), None);
        frame(&ctx, &mut perf, |_| {});
        let stalls: Vec<_> = perf.process.stalls().iter().collect();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert_eq!(stalls[0].cpu, Duration::from_millis(250));
        assert!(
            stalls[0].scopes.iter().any(|(n, _)| &**n == "load"),
            "{stalls:?}"
        );
        let mut b = Breakdown::default();
        perf.recorder
            .breakdown(perf.recorder.last(Duration::from_secs(60)), &mut b);
        assert!(b.scopes.iter().any(|s| &*s.name == "load"));
    }

    /// A stall prints as one line with its faults, swap and scopes, for a log outside the Debug window.
    #[test]
    fn a_stall_prints_as_one_line_with_its_scopes() {
        let stall = crate::process::Stall {
            seq: 1,
            window: None,
            at_ns: 0,
            cpu: Duration::from_micros(54_250),
            faults: ve_os::Faults {
                minflt: 1200,
                majflt: 135,
            },
            swap_before_bytes: Some(15 << 20),
            after_pause: true,
            scopes: vec![
                ("ui".into(), Duration::from_micros(30_000)),
                ("present".into(), Duration::from_micros(2_500)),
            ],
        };
        assert_eq!(
            stall.to_string(),
            "54.2 ms, 135 major and 1200 minor faults, swapped 15.0 MiB before, after a pause; \
             ui 30.0 ms, present 2.5 ms"
        );
    }

    #[test]
    fn the_stall_log_keeps_the_newest() {
        let ctx = egui::Context::default();
        let settings = ProcessSettings {
            stalls_kept: 2,
            ..ProcessSettings::default()
        };
        let mut perf = Perf::new(None, Readout::default(), settings);
        for ms in [200, 300, 400, 1] {
            frame(&ctx, &mut perf, |_| {});
            perf.host(Some(Duration::from_millis(ms)), None);
        }
        frame(&ctx, &mut perf, |_| {});
        let kept: Vec<u128> = perf
            .process
            .stalls()
            .iter()
            .map(|s| s.cpu.as_millis())
            .collect();
        assert_eq!(kept, [300, 400]);
    }

    /// A slow frame names the calls started in it that still run, oldest first; one under the stall threshold is
    /// logged but not kept.
    #[test]
    fn a_slow_frame_line_names_the_calls_started_in_it() {
        use im_promise::{InFlight, Kind};
        let call = |name, ms| InFlight {
            name,
            kind: Kind::Read,
            age: Duration::from_millis(ms),
            attempt: 1,
        };
        let in_flight = [call("older", 900), call("open", 40), call("scan", 60)];
        let started = crate::process::started_in(&in_flight, Duration::from_millis(70));
        assert_eq!(started, ["scan", "open"]);
        let stall = crate::process::Stall {
            seq: 1,
            window: None,
            at_ns: 0,
            cpu: Duration::from_millis(60),
            faults: ve_os::Faults::default(),
            swap_before_bytes: None,
            after_pause: false,
            scopes: vec![("ui".into(), Duration::from_millis(55))],
        };
        assert_eq!(
            crate::process::slow_line(&stall, Some(&started)),
            "60.0 ms, 0 major and 0 minor faults; ui 55.0 ms; calls started in it, running: scan, open"
        );
        assert_eq!(
            crate::process::slow_line(&stall, Some(&[])),
            "60.0 ms, 0 major and 0 minor faults; ui 55.0 ms; no call started in it runs"
        );

        let ctx = egui::Context::default();
        let settings = ProcessSettings {
            slow_frame: Some(Duration::from_millis(50)),
            ..ProcessSettings::default()
        };
        let mut perf = Perf::new(None, Readout::default(), settings);
        frame(&ctx, &mut perf, |_| {});
        perf.host(Some(Duration::from_millis(60)), None);
        frame(&ctx, &mut perf, |_| {});
        assert!(
            perf.process.stalls().is_empty(),
            "60 ms is slow, not a stall"
        );
    }
}
