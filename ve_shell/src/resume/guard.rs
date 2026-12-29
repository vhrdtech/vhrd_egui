//! [`ResumeGuard`]: the presence, the return's stages and its prefetch, and the warm gate, for any egui app; the
//! shell keeps one, an app without the shell keeps its own.

use std::sync::Arc;
use std::time::Duration;

use egui::{Event, Grid, Ui, ViewportId};
use ve_basics::perf::{Clock, SystemClock};
use ve_basics::trim::{self, TrimLevel};
use ve_os::presence::{Certainty, Facts, Presence, Tracker, ViewportFacts};
use ve_os::resume::{End, Input, Machine, Prefetcher, Probe, SelfProbe, Stage};
use ve_theme::UiExt;
use web_time::Instant;

use super::ResumeSettings;
use super::warm::Warm;

/// The frames over the budget, for the Debug window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverBudget {
    /// Frames whose time reached [`ResumeSettings::frame_budget`].
    pub frames: u64,
    /// Of them, frames while a return warmed.
    pub warming: u64,
    /// The longest frame over it.
    pub worst: Duration,
}

/// The return of an app from hidden or swapped out (OS-9, CHR-32), for any egui app: the presence (OS-5), the
/// stages ([`Stage`]), the prefetch started on the return's edge (OS-7) and the warm gate behind
/// [`super::part`].
///
/// Call [`Self::frame`] once per frame before drawing, then draw each part of the app through
/// [`super::part`]. While a return warms, the parts are drawn one by one as long as the frame stays within
/// [`ResumeSettings::frame_budget`]; the rest show "Coming back…" until a later frame. The shell keeps one of
/// these; an app without it keeps its own:
///
/// ```no_run
/// # fn ui(ctx: &egui::Context, ui: &mut egui::Ui, guard: &mut ve_shell::ResumeGuard) {
/// guard.frame(ctx);
/// ve_shell::resume::part(ui, egui::Id::unique("plot"), |ui| ui.label("an expensive plot"));
/// # }
/// ```
pub struct ResumeGuard {
    settings: ResumeSettings,
    tracker: Option<Tracker>,
    facts: Facts,
    /// The listener, once looked for. Hyprland is a Linux compositor: Unix only.
    #[cfg(unix)]
    hyprland: Option<Option<ve_os::hyprland::Hyprland>>,
    /// The hook that starts an early prefetch is on the listener.
    #[cfg(unix)]
    hooked: bool,
    /// The wake-up asked for, so a frame asks again only for an earlier one.
    wake_at: Option<Instant>,
    machine: Machine,
    probe: Box<dyn Probe>,
    prefetcher: Option<Prefetcher>,
    /// The prefetcher came from the app: settings do not replace it.
    given_prefetcher: bool,
    warm: Warm,
    /// The parts that waited in the last frame drawn.
    held_back: usize,
    over_budget: OverBudget,
    /// A Hidden trim ran in this stretch of sure Hidden.
    hidden_trimmed: bool,
    /// The Hidden trim the last frame found due, until the host runs it.
    trim_due: Option<TrimLevel>,
}

impl std::fmt::Debug for ResumeGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResumeGuard")
            .field("stage", &self.machine.stage())
            .field("prefetcher", &self.prefetcher)
            .finish_non_exhaustive()
    }
}

/// One user event: what makes the app used, not just running.
fn is_input(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { .. }
            | Event::Text(_)
            | Event::PointerButton { .. }
            | Event::PointerMoved(_)
            | Event::MouseWheel { .. }
            | Event::Touch { .. }
            | Event::Zoom(_)
            | Event::Paste(_)
            | Event::Copy
            | Event::Cut
    )
}

impl ResumeGuard {
    /// One with `settings`, the system clock, the process's own facts and a real prefetch.
    pub fn new(settings: ResumeSettings) -> Self {
        Self {
            settings,
            tracker: None,
            facts: Facts::default(),
            #[cfg(unix)]
            hyprland: None,
            #[cfg(unix)]
            hooked: false,
            wake_at: None,
            machine: Machine::new(),
            probe: Box::new(SelfProbe::new()),
            prefetcher: settings.prefetch.map(Prefetcher::new),
            given_prefetcher: false,
            warm: Warm::new(Arc::new(SystemClock::default())),
            held_back: 0,
            over_budget: OverBudget::default(),
            hidden_trimmed: false,
            trim_due: None,
        }
    }

    /// Read the frame's time on `clock` (the shell: its recorder's clock; tests: a hand-moved one).
    #[must_use]
    pub fn with_clock(self, clock: Arc<dyn Clock>) -> Self {
        self.warm.set_clock(clock);
        self
    }

    /// Take the faults and the swap from `probe` (tests: `ve_os::resume::FakeProbe`).
    #[must_use]
    pub fn with_probe(mut self, probe: Box<dyn Probe>) -> Self {
        self.probe = probe;
        self
    }

    /// Prefetch through `prefetcher` (tests: `Prefetcher::fake`), whatever [`ResumeSettings::prefetch`] says.
    #[must_use]
    pub fn with_prefetcher(mut self, prefetcher: Prefetcher) -> Self {
        self.prefetcher = Some(prefetcher);
        self.given_prefetcher = true;
        self
    }

    /// The settings from the next frame on.
    pub fn set_settings(&mut self, settings: ResumeSettings) {
        if settings == self.settings {
            return;
        }
        if !self.given_prefetcher {
            match (settings.prefetch, &self.prefetcher) {
                (None, _) => {
                    self.prefetcher = None;
                    #[cfg(unix)]
                    {
                        self.hooked = false;
                    }
                }
                (Some(p), Some(prefetcher)) => prefetcher.set_settings(p),
                (Some(p), None) => {
                    self.prefetcher = Some(Prefetcher::new(p));
                    #[cfg(unix)]
                    {
                        self.hooked = false;
                    }
                }
            }
        }
        self.settings = settings;
    }

    /// The settings it runs with.
    pub fn settings(&self) -> &ResumeSettings {
        &self.settings
    }

    /// The stage now.
    pub fn stage(&self) -> Stage {
        self.machine.stage()
    }

    /// The presence now; `None` before the first frame.
    pub fn presence(&self) -> Option<Presence> {
        self.tracker.as_ref().map(Tracker::presence)
    }

    /// The app is hidden and a sure source says so.
    pub fn surely_hidden(&self) -> bool {
        self.presence().is_some_and(|p| p.surely_hidden())
    }

    /// The returns so far.
    pub fn returns(&self) -> u64 {
        self.machine.returns()
    }

    /// How the last warming ended; `None` before the first ended.
    pub fn last_end(&self) -> Option<End> {
        self.machine.last_end()
    }

    /// The prefetch of the returns; `None` while off.
    pub fn prefetcher(&self) -> Option<&Prefetcher> {
        self.prefetcher.as_ref()
    }

    /// The parts that waited in the last frame drawn.
    pub fn held_back(&self) -> usize {
        self.held_back
    }

    /// The frames over the budget so far ([`Self::frame_took`]).
    pub fn over_budget(&self) -> OverBudget {
        self.over_budget
    }

    /// A frame took `took` (the host's measure: CPU or wall time): counted when it reached the budget.
    pub fn frame_took(&mut self, took: Duration) {
        let Some(budget) = self.settings.frame_budget else {
            return;
        };
        if took < budget {
            return;
        }
        let o = &mut self.over_budget;
        o.frames += 1;
        if matches!(self.machine.stage(), Stage::Warming { .. }) {
            o.warming += 1;
        }
        o.worst = o.worst.max(took);
    }

    /// Take this frame's facts, before anything is drawn; returns the stage the frame is drawn in. Once the app
    /// was surely hidden for [`ResumeSettings::trim_after`] it also trims the context's registry at
    /// [`TrimLevel::Hidden`] ([`ve_basics::trim::run`]), once per hidden stretch; call it from
    /// `eframe::App::logic`, which runs while the window is hidden. A host with trims of its own (the shell) calls
    /// `frame_with` and runs [`Self::take_hidden_trim`] itself.
    pub fn frame(&mut self, ctx: &egui::Context) -> Stage {
        let stage = self.frame_with(ctx, true);
        if let Some(level) = self.take_hidden_trim() {
            trim::run(ctx, level);
        }
        stage
    }

    /// The Hidden trim the last frame found due, once per hidden stretch ([`ResumeSettings::trim_after`]).
    pub fn take_hidden_trim(&mut self) -> Option<TrimLevel> {
        self.trim_due.take()
    }

    /// A Hidden trim ran in this stretch of sure Hidden.
    pub fn hidden_trimmed(&self) -> bool {
        self.hidden_trimmed
    }

    /// Finds the Hidden trim due: the app is surely hidden for `trim_after`, not trimmed in this stretch. Until
    /// then it asks for a frame when the time is up, so a hidden app trims without further events.
    fn hidden_trim_check(&mut self, ctx: &egui::Context, now: Instant) {
        let Some(presence) = self.presence().filter(|p| p.surely_hidden()) else {
            self.hidden_trimmed = false;
            return;
        };
        let Some(after) = self.settings.trim_after else {
            return;
        };
        if self.hidden_trimmed {
            return;
        }
        let hidden_for = now.saturating_duration_since(presence.since);
        if hidden_for < after {
            self.wake(ctx, now, after - hidden_for);
            return;
        }
        self.hidden_trimmed = true;
        self.trim_due = Some(TrimLevel::Hidden);
    }

    /// Puts this guard's warm gate into `ctx`; returns the one that was there, for [`Self::restore_gate`].
    pub(crate) fn swap_gate(&self, ctx: &egui::Context) -> Option<Warm> {
        self.warm.swap_in(ctx)
    }

    /// Puts back the gate [`Self::swap_gate`] found.
    pub(crate) fn restore_gate(&self, ctx: &egui::Context, gate: Option<Warm>) {
        Warm::restore(ctx, gate);
    }

    /// [`Self::frame`]; `fresh_input` says the context's input is this frame's (a ui pass, its first), not one
    /// left from the last pass.
    pub(crate) fn frame_with(&mut self, ctx: &egui::Context, fresh_input: bool) -> Stage {
        self.warm.install(ctx);
        self.presence_frame(ctx, fresh_input);
        // web_time's Instant: std's on native, so clippy's disallowed-methods (PLT-9) flags it there.
        #[allow(clippy::disallowed_methods)]
        let now = Instant::now();
        self.hidden_trim_check(ctx, now);
        let now_ns = self.warm.now_ns();
        if let Some(held) = self.warm.take_held_back() {
            self.held_back = held;
            self.machine.drawn(held);
        }
        let rules = self.settings.rules;
        let swap_bytes = if self.machine.wants_swap(now_ns, &rules) {
            self.probe.swap_bytes()
        } else {
            None
        };
        let input = Input {
            now_ns,
            surely_hidden: self.surely_hidden(),
            majflt: self.probe.majflt(),
            swap_bytes,
            prefetch: self.prefetcher.as_ref().and_then(Prefetcher::state),
        };
        let step = self.machine.frame(&input, &rules);
        if let Some(p) = &self.prefetcher {
            if step.ended.is_some() {
                p.end_return();
            }
            if step.started.is_some() {
                p.begin_return();
            }
            if self.machine.stage() == Stage::Full {
                p.settle();
            }
        }
        let stage = self.machine.stage();
        let warming = matches!(stage, Stage::Warming { .. });
        self.warm.begin(now_ns, warming, self.settings.frame_budget);
        if let Stage::Warming { since_ns, .. } = stage {
            // The longest warming ends on its own, also when nothing else asks for a frame.
            let warmed = Duration::from_nanos(now_ns.saturating_sub(since_ns));
            ctx.request_repaint_after(rules.warm_max.saturating_sub(warmed));
        }
        stage
    }

    /// The presence: the window system's facts, Hyprland's, the idle rule.
    fn presence_frame(&mut self, ctx: &egui::Context, fresh_input: bool) {
        // web_time's Instant: std's on native, so clippy's disallowed-methods (PLT-9) flags it there.
        #[allow(clippy::disallowed_methods)]
        let now = Instant::now();
        let settings = self.settings;
        #[cfg(unix)]
        self.hyprland_frame(ctx);
        let input =
            fresh_input && ctx.input(|i| i.pointer.is_moving() || i.events.iter().any(is_input));
        if input {
            self.facts.last_input = Some(now);
        }
        self.facts.viewport = ctx.input(|i| {
            i.raw
                .viewports
                .get(&ViewportId::ROOT)
                .map(ViewportFacts::from)
                .unwrap_or_default()
        });
        let tracker = self.tracker.get_or_insert_with(|| Tracker::new(now));
        tracker.update(now, &self.facts, &settings.presence);
        if let Some(wait) = tracker.next_change_in(now, &self.facts, &settings.presence) {
            self.wake(ctx, now, wait);
        }
    }

    /// Hyprland's part of the presence: the listener, connected on the first frame that asks for it, with the
    /// early prefetch on its hook, and the desktop's facts.
    #[cfg(unix)]
    fn hyprland_frame(&mut self, ctx: &egui::Context) {
        let settings = self.settings;
        if settings.hyprland && self.hyprland.is_none() {
            self.hyprland = Some(ve_os::hyprland::for_context(ctx));
        }
        if !self.hooked
            && let Some(Some(h)) = &self.hyprland
        {
            let p = self.prefetcher.clone();
            h.on_shown(move || {
                if let Some(p) = &p {
                    p.start_early();
                }
            });
            self.hooked = true;
        }
        self.facts.desktop = self
            .hyprland
            .as_ref()
            .and_then(Option::as_ref)
            .filter(|_| settings.hyprland)
            .and_then(ve_os::hyprland::Hyprland::desktop);
    }

    /// Wake in `wait`, unless an earlier wake-up is asked for already.
    pub(crate) fn wake(&mut self, ctx: &egui::Context, now: Instant, wait: Duration) {
        let at = now + wait;
        if self.wake_at.is_some_and(|asked| asked > now && asked <= at) {
            return;
        }
        self.wake_at = Some(at);
        ctx.request_repaint_after(wait);
    }

    /// The presence and each source's report, for the Debug window.
    pub fn presence_ui(&self, ui: &mut Ui) {
        let Some(tracker) = &self.tracker else {
            ui.muted_label("No frame yet");
            return;
        };
        let p = tracker.presence();
        let sure = match p.certainty {
            Certainty::Sure => "sure",
            Certainty::Guess => "a guess",
        };
        ui.label(format!(
            "Presence: {} ({sure}, by the {}), for {}",
            p.state.name(),
            p.source.name(),
            super::seconds(p.since.elapsed())
        ));
        Grid::new("ve_shell_presence_sources")
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                for r in tracker.reports() {
                    ui.label(r.source.name());
                    ui.label(match (r.state, r.certainty) {
                        (None, _) => "unknown".to_owned(),
                        (Some(s), Certainty::Sure) => s.name().to_owned(),
                        (Some(s), Certainty::Guess) => format!("{} (guess)", s.name()),
                    });
                    let why = if r.source == ve_os::presence::Source::Desktop
                        && !self.settings.hyprland
                    {
                        "off in the settings"
                    } else {
                        r.why
                    };
                    ui.muted_label(why);
                    ui.end_row();
                }
            });
    }

    /// The stage, its cause, the prefetch, the parts held back and the frames over the budget, for the Debug
    /// window.
    pub fn stage_ui(&self, ui: &mut Ui) {
        let now_ns = self.warm.now_ns();
        match self.machine.stage() {
            Stage::Warming { cause, since_ns } => ui.label(format!(
                "Coming back: warming for {:.2} s, since {cause}",
                Duration::from_nanos(now_ns.saturating_sub(since_ns)).as_secs_f64()
            )),
            Stage::Full => ui.label("Coming back: full, every part drawn"),
        };
        let last = self.machine.last_end().map_or_else(
            || "none ended yet".to_owned(),
            |e| format!("the last ended as {}", e.name()),
        );
        ui.muted_label(format!("{} returns; {last}", self.machine.returns()));
        ui.muted_label(format!(
            "Parts: {} warm, {} waited in the last frame",
            self.warm.warm_parts(),
            self.held_back
        ));
        match &self.prefetcher {
            None => ui.muted_label("Prefetch: off in the settings"),
            Some(p) => ui.muted_label(format!(
                "Prefetch: {}; {} started",
                p.describe().unwrap_or_else(|| "none yet".to_owned()),
                p.started()
            )),
        };
        let o = self.over_budget;
        match self.settings.frame_budget {
            None => ui.muted_label("Frame budget: off, every part is drawn at once"),
            Some(budget) => ui.label(format!(
                "Frames over the budget of {} ms: {} ({} while warming), the longest {} ms",
                budget.as_millis(),
                o.frames,
                o.warming,
                o.worst.as_millis()
            )),
        };
    }
}
