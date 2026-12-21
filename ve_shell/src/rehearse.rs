//! The swap rehearsal in the shell (OS-3): `ve_os::Rehearsal` pushes the app's memory to swap through its own
//! cgroup, wakes the app, and the shell records the frames that bring it back. Started from the Debug window's
//! *Swap rehearsal* section or by the host ([`crate::Shell::rehearse`]).

use std::time::Duration;

use egui::Ui;
use ve_basics::perf::Recorder;
use ve_os::{
    FrameRow, Phase, Reclaim, Refusal, Rehearsal, RehearsalError, RehearsalSettings, SwitchBack,
};

use crate::Repainter;
use crate::perf::{Ended, Perf};

/// How a rehearsal ended.
#[derive(Debug)]
pub enum RehearsalOutcome {
    /// It ran: the reclaim and the frames of the switch-back.
    Done(SwitchBack),
    /// It woke, but the frames wanted did not all come within [`RehearsalSettings::record_limit`].
    TimedOut {
        /// The reclaim and the frames that did come.
        switch_back: SwitchBack,
        /// The frames wanted.
        wanted: u32,
        /// The limit that passed.
        limit: Duration,
    },
    /// It cannot run here, and why.
    Refused(Refusal),
    /// It failed.
    Failed(RehearsalError),
}

impl std::fmt::Display for RehearsalOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Done(s) => s.fmt(f),
            Self::TimedOut {
                switch_back,
                wanted,
                limit,
            } => write!(
                f,
                "swap rehearsal gave up: {} of {wanted} frames within {:.1} s of the wake\n{switch_back}",
                switch_back.frames.len(),
                limit.as_secs_f64()
            ),
            Self::Refused(r) => write!(f, "swap rehearsal refused: {r}"),
            Self::Failed(e) => write!(f, "swap rehearsal failed: {e}"),
        }
    }
}

/// The frames after the wake, as they end.
#[derive(Debug)]
pub(crate) struct Recording {
    reclaim: Reclaim,
    /// Frames that began before this are not part of the switch-back.
    from_ns: u64,
    /// The first row's begin.
    first_ns: Option<u64>,
    rows: Vec<FrameRow>,
    wanted: usize,
    /// The longest wait for them, from `from_ns`.
    limit: Duration,
}

impl Recording {
    /// `wanted` is at most `ve_os::rehearse::FRAMES_MAX`: the rehearsal refuses more.
    pub(crate) fn new(reclaim: Reclaim, from_ns: u64, wanted: u32, limit: Duration) -> Self {
        let wanted = wanted.min(ve_os::rehearse::FRAMES_MAX) as usize;
        Self {
            reclaim,
            from_ns,
            first_ns: None,
            rows: Vec::with_capacity(wanted),
            wanted,
            limit,
        }
    }

    /// Takes the frame that ended; `true` once it holds every frame wanted.
    pub(crate) fn frame(&mut self, ended: Option<Ended>) -> bool {
        if let Some(e) = ended.filter(|e| e.start_ns >= self.from_ns) {
            let first = *self.first_ns.get_or_insert(e.start_ns);
            self.rows.push(FrameRow {
                at: Duration::from_nanos(e.start_ns.saturating_sub(first)),
                cpu: e.cpu,
                faults: e.faults,
            });
        }
        self.complete()
    }

    /// Whether it holds every frame wanted.
    fn complete(&self) -> bool {
        self.rows.len() >= self.wanted
    }

    /// Whether the wait for the frames is over at `now_ns`.
    fn out_of_time(&self, now_ns: u64) -> bool {
        Duration::from_nanos(now_ns.saturating_sub(self.from_ns)) >= self.limit
    }

    /// The outcome of the recording: done, or given up with the frames it has.
    fn outcome(self, timed_out: bool, swap_after_bytes: Option<u64>) -> RehearsalOutcome {
        if self.complete() || !timed_out {
            return RehearsalOutcome::Done(self.finish(swap_after_bytes));
        }
        let (wanted, limit) = (self.wanted as u32, self.limit);
        RehearsalOutcome::TimedOut {
            switch_back: self.finish(swap_after_bytes),
            wanted,
            limit,
        }
    }

    pub(crate) fn finish(self, swap_after_bytes: Option<u64>) -> SwitchBack {
        SwitchBack {
            reclaim: self.reclaim,
            frames: self.rows,
            swap_after_bytes,
        }
    }
}

/// A rehearsal running.
#[derive(Debug)]
struct Running {
    rehearsal: Rehearsal,
    /// The frames after the wake, once it woke.
    recording: Option<Recording>,
    /// What it is doing, as of this frame.
    doing: &'static str,
}

/// A rehearsal running, and the last one's outcome.
#[derive(Debug, Default)]
pub(crate) struct Rehearsing {
    running: Option<Running>,
    outcome: Option<RehearsalOutcome>,
    /// The outcome is new: [`Self::take_finished`] has not handed it out.
    fresh: bool,
}

impl Rehearsing {
    /// Start one unless one runs.
    pub(crate) fn start(&mut self, settings: RehearsalSettings, repainter: &Repainter) {
        if self.running.is_some() {
            return;
        }
        let repainter = repainter.clone();
        self.running = Some(Running {
            rehearsal: Rehearsal::start(settings, move || repainter.repaint()),
            recording: None,
            doing: Phase::Checking.label(),
        });
    }

    /// What it is doing; `None` while none runs.
    pub(crate) fn running(&self) -> Option<&'static str> {
        self.running.as_ref().map(|r| r.doing)
    }

    /// The last outcome, once, the frame it ends.
    pub(crate) fn take_finished(&mut self) -> Option<&RehearsalOutcome> {
        if !self.fresh {
            return None;
        }
        self.fresh = false;
        self.outcome.as_ref()
    }

    /// Each pass, after the shell's frame began: follows the phases, records the frames after the wake. While it
    /// records it asks for the next frame, as no input may come, and gives up after the settings' record limit.
    /// With the recorder off no frame ends recorded: the report ends with the frames it has.
    pub(crate) fn frame(&mut self, ctx: &egui::Context, perf: &mut Perf) {
        let ended = perf.take_ended();
        let Some(run) = &mut self.running else {
            return;
        };
        let mut timed_out = false;
        let done = match &mut run.recording {
            Some(rec) => {
                let full = rec.frame(ended) || !perf.recorder.is_enabled();
                timed_out = !full && rec.out_of_time(perf.recorder.now_ns());
                full || timed_out
            }
            None => {
                let phase = run.rehearsal.phase();
                run.doing = phase.label();
                match phase {
                    Phase::Woken(r) => {
                        let r = *r;
                        // The frame under way is the first of the switch-back.
                        let from = perf.frame_start().unwrap_or_else(|| perf.recorder.now_ns());
                        let s = run.rehearsal.settings();
                        run.recording = Some(Recording::new(r, from, s.frames, s.record_limit));
                        false
                    }
                    p => p.is_done(),
                }
            }
        };
        if !done {
            if run.recording.is_some() {
                ctx.request_repaint();
            }
            return;
        }
        let Some(run) = self.running.take() else {
            return;
        };
        self.outcome = Some(match (run.recording, run.rehearsal.into_phase()) {
            (Some(rec), _) => {
                rec.outcome(timed_out, ve_os::self_status().ok().map(|s| s.swap_bytes))
            }
            (None, Phase::Refused(r)) => RehearsalOutcome::Refused(r),
            (None, Phase::Failed(e)) => RehearsalOutcome::Failed(e),
            (None, p) => unreachable!(
                "only a refused or failed one ends unwoken, not {}",
                p.label()
            ),
        });
        self.fresh = true;
    }

    /// The Debug window's part: the button, what runs, the last outcome.
    pub(crate) fn debug(
        &mut self,
        ui: &mut Ui,
        rec: &Recorder,
        settings: RehearsalSettings,
        repainter: &Repainter,
    ) {
        ui.collapsing("Swap rehearsal", |ui| {
            let why_not = if let Some(doing) = self.running() {
                Some(format!("A rehearsal is running: {doing}"))
            } else if !rec.is_enabled() {
                Some("Frame recording is off; it records the switch-back".to_owned())
            } else {
                None
            };
            let button = ui.add_enabled(why_not.is_none(), egui::Button::new("Rehearse a swap-out"));
            let button = match &why_not {
                Some(why) => button.on_disabled_hover_text(why),
                None => button.on_hover_text(format!(
                    "Waits {:.0} s for the app to go quiet, pushes up to {} MiB of its memory to swap through its \
                     own cgroup (memory.reclaim, swappiness {}), holds it out {:.0} s, then records {} frames of \
                     the switch-back, for {:.0} s at most. Only when the app has a cgroup of its own.",
                    settings.settle.as_secs_f64(),
                    settings.reclaim_bytes >> 20,
                    settings.swappiness,
                    settings.hold.as_secs_f64(),
                    settings.frames,
                    settings.record_limit.as_secs_f64()
                )),
            };
            if button.clicked() {
                self.start(settings, repainter);
            }
            if let Some(doing) = self.running() {
                ui.weak(format!("Running: {doing}"));
            }
            match &self.outcome {
                Some(o @ (RehearsalOutcome::Done(_) | RehearsalOutcome::TimedOut { .. })) => {
                    ui.label(egui::RichText::new(o.to_string()).monospace());
                }
                Some(o) => {
                    ui.label(o.to_string());
                }
                None => {
                    ui.weak("No rehearsal yet");
                }
            }
        });
    }
}

#[cfg(test)]
// Native-only tests that wait on the real clock; never reach a wasm build.
#[allow(clippy::disallowed_methods)]
mod tests {
    use ve_basics::perf::Readout;
    use ve_os::{Faults, Reclaimed, Status};

    use super::*;
    use crate::process::ProcessSettings;

    fn reclaim() -> Reclaim {
        Reclaim {
            reclaimed: Reclaimed::All,
            before: Status::default(),
            after: Status::default(),
            took: Duration::ZERO,
            swap_free_bytes: 0,
        }
    }

    /// A rehearsal that just woke and wants `wanted` frames. Its thread is refused at once: with a recording
    /// under way the shell no longer asks it anything.
    fn woken(perf: &Perf, wanted: u32, limit: Duration) -> Rehearsing {
        let settings = RehearsalSettings {
            frames: 0,
            ..RehearsalSettings::default()
        };
        Rehearsing {
            running: Some(Running {
                rehearsal: Rehearsal::start(settings, || {}),
                recording: Some(Recording::new(
                    reclaim(),
                    perf.recorder.now_ns(),
                    wanted,
                    limit,
                )),
                doing: "recording the switch-back",
            }),
            ..Rehearsing::default()
        }
    }

    /// The shell's frames on a window nobody touches: after the first, only a repaint the last one asked for
    /// brings the next.
    fn idle_window(ctx: &egui::Context, perf: &mut Perf, r: &mut Rehearsing) {
        for _ in 0..100 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                perf.begin(ui.ctx());
                r.frame(ui.ctx(), perf);
                perf.end(ui.ctx());
            });
            out.textures_delta.clear();
            let delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            if delay > Duration::from_secs(5) {
                return;
            }
            std::thread::sleep(delay);
        }
    }

    /// OS-4: no input arrives after the wake, and the rehearsal still gets its frames.
    #[test]
    fn the_switch_back_ends_on_an_idle_window() {
        let ctx = egui::Context::default();
        let mut perf = Perf::new(None, Readout::default(), ProcessSettings::default());
        let mut r = woken(&perf, 20, Duration::from_secs(30));
        idle_window(&ctx, &mut perf, &mut r);
        let left = r.running();
        match r.take_finished() {
            Some(RehearsalOutcome::Done(s)) => assert_eq!(s.frames.len(), 20),
            o => panic!("{o:?}, still {left:?}"),
        }
    }

    fn ended(start_ns: u64, majflt: u64) -> Option<Ended> {
        Some(Ended {
            start_ns,
            cpu: Duration::from_millis(start_ns / 1000),
            faults: Faults { minflt: 0, majflt },
        })
    }

    /// OS-4: frames that do not all come in time end the rehearsal with the ones that did.
    #[test]
    fn a_switch_back_past_the_record_limit_gives_up_with_its_frames() {
        let ctx = egui::Context::default();
        let mut perf = Perf::new(None, Readout::default(), ProcessSettings::default());
        // More frames than the window's hundred.
        let mut r = woken(&perf, 600, Duration::from_millis(50));
        let t0 = std::time::Instant::now();
        while r.running().is_some() {
            assert!(t0.elapsed() < Duration::from_secs(10), "never gave up");
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                perf.begin(ui.ctx());
                r.frame(ui.ctx(), &mut perf);
                perf.end(ui.ctx());
            });
            out.textures_delta.clear();
            std::thread::sleep(Duration::from_millis(5));
        }
        let o = r.take_finished().expect("an outcome");
        let text = o.to_string();
        let RehearsalOutcome::TimedOut {
            switch_back,
            wanted,
            ..
        } = o
        else {
            panic!("{text}");
        };
        assert_eq!(*wanted, 600);
        assert!((1..600).contains(&switch_back.frames.len()), "{text}");
        assert!(text.starts_with("swap rehearsal gave up: "), "{text}");
        assert!(
            text.contains(" of 600 frames within 0.1 s of the wake\nreclaim: "),
            "{text}"
        );
    }

    #[test]
    fn the_switch_back_takes_the_frames_from_the_wake_on() {
        let mut rec = Recording::new(reclaim(), 10_000, 2, Duration::from_micros(30));
        assert!(!rec.frame(ended(5_000, 1)), "before the wake");
        assert!(!rec.frame(None), "no frame ended");
        assert!(!rec.frame(ended(10_000, 40)));
        assert!(!rec.out_of_time(39_999));
        assert!(rec.out_of_time(40_000), "the limit runs from the wake");
        assert!(rec.frame(ended(26_000, 3)));
        let s = rec.finish(Some(4096));
        let rows: Vec<(u128, u64)> = s
            .frames
            .iter()
            .map(|r| (r.at.as_micros(), r.faults.majflt))
            .collect();
        assert_eq!(rows, [(0, 40), (16, 3)]);
        assert_eq!(s.faults().majflt, 43);
        assert_eq!(s.swap_after_bytes, Some(4096));
    }
}
