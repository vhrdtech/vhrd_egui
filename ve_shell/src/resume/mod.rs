//! What the shell does while the person cannot see the app, when it comes back, and when the machine runs short of
//! memory (CHR-29, CHR-32).
//!
//! - [`ResumeGuard`] keeps the presence ([`ve_os::presence`]) and the return's stages ([`ve_os::resume`]): on a
//!   return it starts the prefetch and warms the app part by part ([`part`]) under a frame budget. Apps without
//!   the shell keep their own.
//! - The shell adds the pressure watcher ([`ve_os::psi`]) and the trims: at [`TrimLevel::Hidden`]
//!   once the app was surely hidden for [`ResumeSettings::trim_after`], at [`TrimLevel::Pressure`] on a pressure
//!   edge. [`crate::Shell::show_with`] draws only the chrome while the app is surely hidden.

mod guard;
mod page;
mod warm;

use std::time::{Duration, Instant};

use egui::{Grid, Ui};
use ve_basics::trim::TrimLevel;
use ve_os::PrefetchSettings;
use ve_os::presence::{Presence, PresenceSettings};
use ve_os::psi::{Snapshot, Watch, Watcher, WatcherSettings};
use ve_os::resume::Rules;
use ve_theme::UiExt;

pub use guard::{OverBudget, ResumeGuard};
pub(crate) use page::{ComingBack, coming_back_settings};
pub use warm::{COMING_BACK, part};

/// When the shell trims, what it watches, and how the app comes back (CHR-29, CHR-32).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResumeSettings {
    /// Trim at [`TrimLevel::Hidden`] once the app was surely hidden this long; `None`: never on its own.
    pub trim_after: Option<Duration>,
    /// The idle rule's times: Background, a guess of Hidden.
    pub presence: PresenceSettings,
    /// Ask Hyprland whether the window's workspace is shown, when the desktop is Hyprland.
    pub hyprland: bool,
    /// Watch the kernel's memory pressure and trim at [`TrimLevel::Pressure`] on an edge; `None`: off.
    pub pressure: Option<WatcherSettings>,
    /// At most one pressure trim within this time; edges in between are counted, not trimmed for.
    pub pressure_trim_gap: Duration,
    /// While a return warms, parts not drawn since it started are drawn only while the frame took less than
    /// this (250 ms); `None`: every part at once.
    pub frame_budget: Option<Duration>,
    /// When a return starts and the longest warming ([`Rules::warm_max`]).
    pub rules: Rules,
    /// Bring swapped memory back on a return ([`ve_os::Prefetch`]); `None`: off.
    pub prefetch: Option<PrefetchSettings>,
}

/// The frame budget of a warming: a frame a person still reads as an answer to the switch.
pub const FRAME_BUDGET_DEFAULT: Duration = Duration::from_millis(250);

impl Default for ResumeSettings {
    fn default() -> Self {
        Self {
            trim_after: Some(Duration::from_secs(30)),
            presence: PresenceSettings::default(),
            hyprland: true,
            pressure: Some(WatcherSettings::default()),
            pressure_trim_gap: Duration::from_secs(30),
            frame_budget: Some(FRAME_BUDGET_DEFAULT),
            rules: Rules::default(),
            prefetch: Some(PrefetchSettings::default()),
        }
    }
}

/// The guard, the pressure watcher and the trims, kept from frame to frame.
pub(crate) struct Resume {
    pub(crate) guard: ResumeGuard,
    /// The watcher, once started or given ([`crate::ShellOptions::pressure_watcher`]).
    pressure: Option<Watcher>,
    pressure_tried: bool,
    /// The edges already acted on.
    edges_seen: u64,
    last_pressure_trim: Option<Instant>,
    /// Edges that came within [`ResumeSettings::pressure_trim_gap`] of a trim.
    edges_skipped: u64,
    /// A Hidden trim ran in this stretch of sure Hidden.
    hidden_trimmed: bool,
}

impl Resume {
    pub(crate) fn new(guard: ResumeGuard) -> Self {
        Self {
            guard,
            pressure: None,
            pressure_tried: false,
            edges_seen: 0,
            last_pressure_trim: None,
            edges_skipped: 0,
            hidden_trimmed: false,
        }
    }

    /// A watcher the app made instead of the one the settings start.
    pub(crate) fn give_pressure(&mut self, pressure: Watcher, ctx: &egui::Context) {
        let wake = ctx.clone();
        pressure.set_wake(move || wake.request_repaint());
        self.pressure = Some(pressure);
        self.pressure_tried = true;
    }

    /// The presence now.
    pub(crate) fn presence(&self) -> Option<Presence> {
        self.guard.presence()
    }

    /// The app is hidden and a sure source says so: draw no widgets.
    pub(crate) fn surely_hidden(&self) -> bool {
        self.guard.surely_hidden()
    }

    /// Take this frame's facts with `settings`; returns the trims due. `fresh_input` says the context's input is
    /// this frame's (a ui pass, its first), not one left from the last pass.
    pub(crate) fn frame(
        &mut self,
        ctx: &egui::Context,
        settings: ResumeSettings,
        fresh_input: bool,
    ) -> [Option<TrimLevel>; 2] {
        let now = Instant::now();
        if let (Some(p), false) = (settings.pressure, self.pressure_tried) {
            self.pressure_tried = true;
            let pressure = Watcher::start(&p);
            let wake = ctx.clone();
            pressure.set_wake(move || wake.request_repaint());
            self.pressure = Some(pressure);
        }
        self.guard.set_settings(settings);
        self.guard.frame_with(ctx, fresh_input);
        let presence = self
            .guard
            .presence()
            .expect("the guard's frame made the tracker");
        [
            self.hidden_trim(ctx, &settings, presence, now),
            self.pressure_trim(&settings, now),
        ]
    }

    fn hidden_trim(
        &mut self,
        ctx: &egui::Context,
        settings: &ResumeSettings,
        presence: Presence,
        now: Instant,
    ) -> Option<TrimLevel> {
        if !presence.surely_hidden() {
            self.hidden_trimmed = false;
            return None;
        }
        let after = settings.trim_after?;
        if self.hidden_trimmed {
            return None;
        }
        let hidden_for = now.saturating_duration_since(presence.since);
        if hidden_for < after {
            self.guard.wake(ctx, now, after - hidden_for);
            return None;
        }
        self.hidden_trimmed = true;
        Some(TrimLevel::Hidden)
    }

    fn pressure_trim(&mut self, settings: &ResumeSettings, now: Instant) -> Option<TrimLevel> {
        let edges = self.pressure.as_ref().map_or(0, Watcher::edges);
        if edges <= self.edges_seen {
            return None;
        }
        self.edges_seen = edges;
        let recent = self
            .last_pressure_trim
            .is_some_and(|at| now.saturating_duration_since(at) < settings.pressure_trim_gap);
        if recent {
            self.edges_skipped += 1;
            return None;
        }
        self.last_pressure_trim = Some(now);
        Some(TrimLevel::Pressure)
    }

    /// The Debug window's sections: coming back (the stage, the prefetch, the frame budget), then the presence
    /// and each source's report, the trim state, the pressure files and edges.
    pub(crate) fn debug(&self, ui: &mut Ui, settings: &ResumeSettings) {
        ui.collapsing("Coming back", |ui| self.guard.stage_ui(ui));
        ui.collapsing("Presence and pressure", |ui| {
            self.guard.presence_ui(ui);
            self.trim_ui(ui, settings);
            ui.separator();
            self.pressure_ui(ui, settings);
        });
    }

    fn trim_ui(&self, ui: &mut Ui, settings: &ResumeSettings) {
        let trim = match settings.trim_after {
            Some(after) if self.hidden_trimmed => {
                format!("Trimmed after {} surely hidden", seconds(after))
            }
            Some(after) => format!("Trims after {} surely hidden", seconds(after)),
            None => "Trimming when hidden is off".to_owned(),
        };
        ui.muted_label(trim);
    }

    fn pressure_ui(&self, ui: &mut Ui, settings: &ResumeSettings) {
        let Some(pressure) = &self.pressure else {
            ui.muted_label(if settings.pressure.is_none() {
                "Memory pressure: off in the settings"
            } else {
                "Memory pressure: not started yet"
            });
            return;
        };
        let s: Snapshot = pressure.snapshot();
        let last = s.last_edge.map_or_else(
            || "none yet".to_owned(),
            |at| format!("{} ago", seconds(at.elapsed())),
        );
        ui.label(format!(
            "Memory pressure: {} edges, last {last}; {} within the trim gap of {}",
            s.edges,
            self.edges_skipped,
            seconds(settings.pressure_trim_gap)
        ));
        if let Some(why) = &s.failure {
            ui.muted_label(format!("Watcher stopped: {why}"));
        }
        Grid::new("ve_shell_pressure_sources")
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                for source in &s.sources {
                    ui.label(source.scope.name()).on_hover_text(&source.path);
                    ui.label(match &source.watch {
                        Watch::Armed => format!("watched, {} edges", source.edges),
                        Watch::Off(why) => format!("off: {why}"),
                        Watch::Closed(why) => format!("closed: {why}"),
                    });
                    ui.muted_label(match &source.reading {
                        Some(Ok(r)) => format!(
                            "some {:.2} %, full {:.2} %",
                            r.some_avg10_pct, r.full_avg10_pct
                        ),
                        Some(Err(e)) => format!("unreadable: {e}"),
                        None => String::new(),
                    })
                    .on_hover_text(
                        "Share of the last 10 s some task, or every task, stalled on memory",
                    );
                    ui.end_row();
                }
            });
    }
}

fn seconds(d: Duration) -> String {
    format!("{:.0} s", d.as_secs_f32())
}
