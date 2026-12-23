//! The frames of the app's other OS windows (PLT-21): each window has a recorder of its own, with the main one's
//! settings and clock. The main window's readout shows the numbers of the window the person works in, and its stall log
//! has the slow frames of all.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;

use egui::ViewportId;
use ve_basics::Repainter;
use ve_basics::perf::{Readout, ReadoutSettings, Recorder, RingRecorder, Shown};

use crate::perf::{Perf, RecorderClock};
use crate::process::{Process, ProcessSettings, Stall};

/// What the recorders of the other OS windows follow and where they report, from [`crate::Shell::window_frames`]; any
/// thread may hold one.
#[derive(Clone)]
pub struct WindowFrames(Arc<Shared>);

struct Shared {
    main: Recorder,
    readout: ReadoutSettings,
    process: ProcessSettings,
    calls: Option<im_promise::Runtime>,
    /// The main window's: a window on the same one counts no page faults, which are the thread's.
    thread: ThreadId,
    heard: Mutex<Heard>,
    /// Wakes the main window.
    wake: Repainter,
}

/// What the windows told.
#[derive(Default)]
struct Heard {
    /// The windows open now.
    open: usize,
    /// The number of the newest one.
    newest: u64,
    focused: Option<Focused>,
    /// For the stall log, at most [`ProcessSettings::stalls_kept`].
    stalls: VecDeque<Stall>,
}

impl Heard {
    /// Queues `stalls`, dropping the oldest past `kept`.
    fn keep(&mut self, stalls: &mut VecDeque<Stall>, kept: usize) {
        self.stalls.append(stalls);
        let over = self.stalls.len().saturating_sub(kept);
        self.stalls.drain(..over);
    }
}

/// The numbers of the focused window.
#[derive(Clone)]
pub(crate) struct Focused {
    window: u64,
    pub(crate) title: Arc<str>,
    pub(crate) shown: Shown,
}

impl WindowFrames {
    /// Call it on the main window's thread.
    pub(crate) fn new(perf: &Perf, process: ProcessSettings, wake: Repainter) -> Self {
        Self(Arc::new(Shared {
            main: perf.recorder.clone(),
            readout: perf.readout.settings(),
            process,
            calls: perf.process.calls.clone(),
            thread: std::thread::current().id(),
            heard: Mutex::default(),
            wake,
        }))
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        // A panic under this lock leaves whole data: nothing of the app runs under it.
        self.0.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether other windows are open now.
    pub(crate) fn has_windows(&self) -> bool {
        self.heard().open > 0
    }

    /// The numbers of the window the person works in, when it is not the main one.
    pub(crate) fn focused(&self) -> Option<Focused> {
        self.heard().focused.clone()
    }

    /// Moves the other windows' stalls into the main one's log.
    pub(crate) fn drain(&self, log: &mut Process) {
        let stalls = std::mem::take(&mut self.heard().stalls);
        for stall in stalls {
            log.keep(stall);
        }
    }
}

/// The recorder of one other OS window; made and used on that window's thread.
pub struct WindowRecorder {
    frames: WindowFrames,
    window: u64,
    perf: Perf,
    title: Arc<str>,
    /// The recorder found in the context, put back at the end: windows that share a context have one each.
    found: Option<Recorder>,
}

impl WindowRecorder {
    /// A recorder for a window that opens on this thread.
    pub fn new(frames: WindowFrames) -> Self {
        let shared = &frames.0;
        let clock = RecorderClock(shared.main.clone());
        // The settings of a recorder that runs are valid, and so are those of a readout.
        let recorder = RingRecorder::with_clock(shared.main.settings(), clock).ok();
        let readout = Readout::new(shared.readout).unwrap_or_default();
        let mut process = shared.process.clone();
        process.faults &= std::thread::current().id() != shared.thread;
        let mut perf = Perf::new(recorder.map(Recorder::new), readout, process);
        perf.process.calls.clone_from(&shared.calls);
        let window = {
            let mut heard = frames.heard();
            heard.open += 1;
            heard.newest += 1;
            heard.newest
        };
        Self {
            frames,
            window,
            perf,
            title: "".into(),
            found: None,
        }
    }

    /// The recorder, while this frame is recorded: scopes go into it.
    pub fn recorder(&self) -> Option<&Recorder> {
        self.perf.recording().then_some(&self.perf.recorder)
    }

    /// At the start of each pass of the window's ui, before [`Self::end`]: until then the context's recorder
    /// (`ve_basics::perf::recorder`) is this window's. `cpu` and `refresh_hz` as in [`crate::Shell::host_frame`].
    pub fn begin(
        &mut self,
        ctx: &egui::Context,
        title: &str,
        cpu: Option<Duration>,
        refresh_hz: Option<&dyn Fn() -> Option<f32>>,
    ) {
        self.follow();
        if *self.title != *title {
            self.title = title.into();
            self.perf.process.window = Some(self.title.clone());
        }
        self.perf.host(cpu, refresh_hz);
        self.perf.begin(ctx);
        self.found = ve_basics::perf::recorder(ctx);
        ve_basics::perf::install(ctx, self.perf.recorder.clone());
        let is_focused = ctx.input(|i| {
            let window = i.viewport();
            window.focused == Some(true) && window.visible() != Some(false)
        });
        self.tell(is_focused && self.perf.recorder.is_enabled());
    }

    /// At the end of each pass of the window's ui.
    pub fn end(&mut self, ctx: &egui::Context) {
        self.perf.end(ctx);
        if let Some(found) = self.found.take() {
            ve_basics::perf::install(ctx, found);
        }
    }

    /// Call it from the window's logic while nobody sees the window: it runs no ui then, and may still have the focus.
    /// The main window's readout goes back to its own numbers.
    pub fn hidden(&mut self) {
        self.tell(false);
    }

    /// Takes over the main recorder's settings and whether it records.
    fn follow(&self) {
        let (main, own) = (&self.frames.0.main, &self.perf.recorder);
        if own.is_enabled() != main.is_enabled() {
            own.set_enabled(main.is_enabled());
        }
        let settings = main.settings();
        if own.settings() != settings
            && let Err(e) = own.set_settings(settings)
        {
            log::warn!("ve_shell: a window records with its old settings: {e}");
        }
    }

    /// Tells the main window what changed: at most once per tick of the readout, and nothing while this window idles.
    fn tell(&mut self, is_focused: bool) {
        if self.note(is_focused) {
            self.frames.0.wake.repaint_of(ViewportId::ROOT);
        }
    }

    /// Notes this window's numbers and stalls for the main one; whether any are new to it.
    fn note(&mut self, is_focused: bool) -> bool {
        let shown = *self.perf.readout.shown();
        let mut stalls = self.perf.process.take_stalls();
        let mut heard = self.frames.heard();
        let mut is_news = !stalls.is_empty();
        heard.keep(&mut stalls, self.frames.0.process.stalls_kept);
        let is_told = |f: &Focused| f.window == self.window;
        if is_focused {
            let is_same = heard
                .focused
                .as_ref()
                .is_some_and(|f| is_told(f) && reads_same(&f.shown, &shown) && f.title == self.title);
            if !is_same {
                heard.focused = Some(Focused {
                    window: self.window,
                    title: self.title.clone(),
                    shown,
                });
                is_news = true;
            }
        } else if heard.focused.take_if(|f| is_told(f)).is_some() {
            is_news = true;
        }
        is_news
    }
}

/// Whether both read the same. How long a window idles grows without end and is not shown, only that it does.
fn reads_same(a: &Shown, b: &Shown) -> bool {
    let numbers = |s: &Shown| Shown { idle: None, ..*s };
    a.idle.is_some() == b.idle.is_some() && numbers(a) == numbers(b)
}

impl Drop for WindowRecorder {
    fn drop(&mut self) {
        // No frame comes that would check the last one.
        self.perf.finish();
        let mut stalls = self.perf.process.take_stalls();
        {
            let mut heard = self.frames.heard();
            heard.keep(&mut stalls, self.frames.0.process.stalls_kept);
            heard.open -= 1;
            heard.focused.take_if(|f| f.window == self.window);
        }
        self.frames.0.wake.repaint_of(ViewportId::ROOT);
    }
}

#[cfg(test)]
mod tests {
    use egui::{Context, RawInput, ViewportInfo};
    use ve_basics::perf::{CounterStats, ManualClock, Settings};

    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// The main window's recording, and another window with a context of its own.
    struct Bench {
        clock: ManualClock,
        main: Perf,
        frames: WindowFrames,
        ctx: Context,
        window: WindowRecorder,
        is_focused: bool,
    }

    impl Bench {
        fn new() -> Self {
            let clock = ManualClock::default();
            let ring = RingRecorder::with_clock(Settings::default(), clock.clone())
                .expect("the default settings are valid");
            let settings = ProcessSettings::default();
            let main = Perf::new(
                Some(Recorder::new(ring)),
                Readout::default(),
                settings.clone(),
            );
            let wake = Repainter::new(Context::default());
            let frames = WindowFrames::new(&main, settings, wake);
            Self {
                clock,
                main,
                window: WindowRecorder::new(frames.clone()),
                frames,
                ctx: Context::default(),
                is_focused: false,
            }
        }

        /// A frame of the other window, whose previous one took `cpu`; `draw` gets the context's recorder.
        fn frame(&mut self, cpu: Duration, draw: impl Fn(&Recorder)) {
            self.clock.advance(100 * MS);
            let mut input = RawInput::default();
            let info = ViewportInfo {
                focused: Some(self.is_focused),
                ..ViewportInfo::default()
            };
            input.viewports.insert(ViewportId::ROOT, info);
            let out = self.ctx.run_ui(input, |ui| {
                self.window.begin(ui.ctx(), "Plot", Some(cpu), None);
                draw(&ve_basics::perf::recorder(ui.ctx()).expect("installed"));
                self.window.end(ui.ctx());
            });
            out.drop_without_applying_deltas();
        }
    }

    fn counted(rec: &Recorder) -> Vec<String> {
        let mut counters: Vec<CounterStats> = Vec::new();
        rec.counters(rec.last(Duration::from_secs(60)), &mut counters);
        counters.iter().map(|c| c.name.to_string()).collect()
    }

    #[test]
    fn a_window_s_frames_go_into_its_own_recorder() {
        let mut bench = Bench::new();
        bench.frame(MS, |rec| rec.count("drawn", 1));
        bench.frame(MS, |_| {});
        assert!(!counted(&bench.main.recorder).contains(&"drawn".to_owned()));
        assert!(counted(&bench.window.perf.recorder).contains(&"drawn".to_owned()));
    }

    #[test]
    fn a_shared_context_gets_its_recorder_back() {
        let mut bench = Bench::new();
        ve_basics::perf::install(&bench.ctx, bench.main.recorder.clone());
        bench.frame(MS, |rec| rec.count("drawn", 1));
        let found = ve_basics::perf::recorder(&bench.ctx).expect("installed");
        found.set_enabled(false);
        assert!(!bench.main.recorder.is_enabled(), "the main one is back");
    }

    #[test]
    fn a_window_s_recorder_follows_the_main_one_s_settings() {
        let mut bench = Bench::new();
        let settings = Settings {
            idle_after: Duration::from_secs(2),
            ..Settings::default()
        };
        bench.main.recorder.set_settings(settings).expect("valid");
        bench.frame(MS, |_| {});
        assert_eq!(bench.window.perf.recorder.settings(), settings);
        bench.main.recorder.set_enabled(false);
        bench.frame(MS, |_| {});
        assert!(!bench.window.perf.recorder.is_enabled());
    }

    #[test]
    fn a_slow_frame_reaches_the_main_log_with_the_window_s_title() {
        let mut bench = Bench::new();
        bench.frame(MS, |_| {});
        bench.frame(250 * MS, |_| {});
        bench.frames.drain(&mut bench.main.process);
        let stalls = bench.main.process.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert_eq!(stalls[0].window.as_deref(), Some("Plot"));
        assert_eq!(stalls[0].seq, 1);
        assert_eq!(stalls[0].at_ns, 100_000_000, "on the main one's clock");
        assert!(
            stalls[0].to_string().starts_with("Plot: 250.0 ms"),
            "{}",
            stalls[0]
        );
    }

    #[test]
    fn the_last_frame_of_a_closing_window_reaches_the_main_log() {
        let mut bench = Bench::new();
        bench.frame(MS, |_| {});
        let clock = bench.clock.clone();
        bench.frame(MS, |_| clock.advance(250 * MS));
        let Bench {
            mut main,
            frames,
            window,
            ..
        } = bench;
        frames.drain(&mut main.process);
        assert!(main.process.stalls().is_empty(), "no frame came after it");
        drop(window);
        frames.drain(&mut main.process);
        let stalls = main.process.stalls();
        assert_eq!(stalls.len(), 1, "{stalls:?}");
        assert_eq!(stalls[0].window.as_deref(), Some("Plot"));
        assert_eq!(stalls[0].cpu, 250 * MS);
    }

    #[test]
    fn a_hidden_window_s_numbers_are_not_shown() {
        let mut bench = Bench::new();
        bench.is_focused = true;
        bench.frame(MS, |_| {});
        assert!(bench.frames.focused().is_some());
        // Hidden with the focus: its logic runs, its ui does not.
        bench.window.hidden();
        assert!(bench.frames.focused().is_none());
        bench.frame(MS, |_| {});
        assert!(bench.frames.focused().is_some(), "seen again");
    }

    #[test]
    fn an_idle_window_is_news_once() {
        let mut bench = Bench::new();
        bench.is_focused = true;
        for _ in 0..3 {
            bench.frame(MS, |_| {});
        }
        let mut wait = || {
            bench.clock.advance(Duration::from_secs(60));
            let perf = &mut bench.window.perf;
            perf.readout.update(&*perf.recorder);
            let idle = perf.readout.shown().idle.expect("idle");
            (idle, bench.window.note(true))
        };
        let (first, is_news) = wait();
        assert!(is_news, "it went idle");
        let (second, is_news) = wait();
        assert!(second > first);
        assert!(!is_news);
    }

    #[test]
    fn stalls_wait_in_a_bounded_queue() {
        let mut bench = Bench::new();
        let kept = ProcessSettings::default().stalls_kept;
        for _ in 0..kept + 5 {
            bench.frame(250 * MS, |_| {});
        }
        assert_eq!(bench.frames.heard().stalls.len(), kept);
    }

    #[test]
    fn the_focused_window_s_numbers_are_the_ones_shown() {
        let mut bench = Bench::new();
        assert!(bench.frames.has_windows());
        let clock = bench.clock.clone();
        let draw = |_: &Recorder| clock.advance(7 * MS);
        bench.frame(7 * MS, draw);
        assert!(bench.frames.focused().is_none());
        bench.is_focused = true;
        for _ in 0..3 {
            bench.frame(7 * MS, draw);
        }
        let focused = bench.frames.focused().expect("focused");
        assert_eq!(&*focused.title, "Plot");
        assert_eq!(focused.shown.cpu, 7 * MS);
        bench.is_focused = false;
        bench.frame(7 * MS, draw);
        assert!(bench.frames.focused().is_none());

        bench.is_focused = true;
        bench.frame(7 * MS, draw);
        let Bench { frames, window, .. } = bench;
        drop(window);
        assert!(frames.focused().is_none() && !frames.has_windows());
    }
}
