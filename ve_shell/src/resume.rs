//! What the shell does while the person cannot see the app or the machine runs short of memory (CHR-29): it keeps
//! the presence ([`ve_os::presence`]) and the pressure watcher ([`ve_os::psi::trigger`]), trims at
//! [`TrimLevel::Hidden`] once the app was surely hidden for [`ResumeSettings::trim_after`], trims at
//! [`TrimLevel::Pressure`] on a pressure edge, and tells [`crate::Shell::show_with`] to draw only the chrome while
//! the app is surely hidden.

use std::time::{Duration, Instant};

use egui::{Event, Grid, Ui, ViewportId};
use ve_basics::trim::TrimLevel;
use ve_os::presence::{Certainty, Facts, Presence, PresenceSettings, Tracker, ViewportFacts};
use ve_os::psi::trigger::{Pressure, PressureSettings, Snapshot, Watch};
use ve_theme::UiExt;

/// When the shell trims and what it watches (CHR-29).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResumeSettings {
    /// Trim at [`TrimLevel::Hidden`] once the app was surely hidden this long; `None`: never on its own.
    pub trim_after: Option<Duration>,
    /// The idle rule's times: Background, a guess of Hidden.
    pub presence: PresenceSettings,
    /// Ask Hyprland whether the window's workspace is shown, when the desktop is Hyprland.
    pub hyprland: bool,
    /// Watch the kernel's memory pressure and trim at [`TrimLevel::Pressure`] on an edge; `None`: off.
    pub pressure: Option<PressureSettings>,
    /// At most one pressure trim within this time; edges in between are counted, not trimmed for.
    pub pressure_trim_gap: Duration,
}

impl Default for ResumeSettings {
    fn default() -> Self {
        Self {
            trim_after: Some(Duration::from_secs(30)),
            presence: PresenceSettings::default(),
            hyprland: true,
            pressure: Some(PressureSettings::default()),
            pressure_trim_gap: Duration::from_secs(30),
        }
    }
}

/// The presence and the pressure watcher, kept from frame to frame.
#[derive(Default)]
pub(crate) struct Resume {
    tracker: Option<Tracker>,
    facts: Facts,
    /// The listener, once looked for.
    hyprland: Option<Option<ve_os::hyprland::Hyprland>>,
    /// The watcher, once started or given ([`crate::ShellOptions::pressure_watcher`]).
    pressure: Option<Pressure>,
    pressure_tried: bool,
    /// The edges already acted on.
    edges_seen: u64,
    last_pressure_trim: Option<Instant>,
    /// Edges that came within [`ResumeSettings::pressure_trim_gap`] of a trim.
    edges_skipped: u64,
    /// A Hidden trim ran in this stretch of sure Hidden.
    hidden_trimmed: bool,
    /// The wake-up asked for, so a frame asks again only for an earlier one.
    wake_at: Option<Instant>,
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

impl Resume {
    /// A watcher the app made instead of the one the settings start.
    pub(crate) fn give_pressure(&mut self, pressure: Pressure, ctx: &egui::Context) {
        let wake = ctx.clone();
        pressure.set_wake(move || wake.request_repaint());
        self.pressure = Some(pressure);
        self.pressure_tried = true;
    }

    /// The presence now.
    pub(crate) fn presence(&self) -> Option<Presence> {
        self.tracker.as_ref().map(Tracker::presence)
    }

    /// The app is hidden and a sure source says so: draw no widgets.
    pub(crate) fn surely_hidden(&self) -> bool {
        self.presence().is_some_and(|p| p.surely_hidden())
    }

    /// Take this frame's facts; returns the trims due. `fresh_input` says the context's input is this frame's
    /// (a ui pass, its first), not one left from the last pass.
    pub(crate) fn frame(
        &mut self,
        ctx: &egui::Context,
        settings: &ResumeSettings,
        fresh_input: bool,
    ) -> [Option<TrimLevel>; 2] {
        let now = Instant::now();
        if settings.hyprland && self.hyprland.is_none() {
            self.hyprland = Some(ve_os::hyprland::for_context(ctx));
        }
        if let (Some(p), false) = (settings.pressure, self.pressure_tried) {
            self.pressure_tried = true;
            let pressure = Pressure::start(&p);
            let wake = ctx.clone();
            pressure.set_wake(move || wake.request_repaint());
            self.pressure = Some(pressure);
        }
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
        self.facts.desktop = self
            .hyprland
            .as_ref()
            .and_then(Option::as_ref)
            .filter(|_| settings.hyprland)
            .and_then(ve_os::hyprland::Hyprland::desktop);
        let tracker = self.tracker.get_or_insert_with(|| Tracker::new(now));
        tracker.update(now, &self.facts, &settings.presence);
        let presence = tracker.presence();
        if let Some(wait) = tracker.next_change_in(now, &self.facts, &settings.presence) {
            self.wake(ctx, now, wait);
        }
        [
            self.hidden_trim(ctx, settings, presence, now),
            self.pressure_trim(settings, now),
        ]
    }

    /// Wake in `wait`, unless an earlier wake-up is asked for already.
    fn wake(&mut self, ctx: &egui::Context, now: Instant, wait: Duration) {
        let at = now + wait;
        if self.wake_at.is_some_and(|asked| asked > now && asked <= at) {
            return;
        }
        self.wake_at = Some(at);
        ctx.request_repaint_after(wait);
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
            self.wake(ctx, now, after - hidden_for);
            return None;
        }
        self.hidden_trimmed = true;
        Some(TrimLevel::Hidden)
    }

    fn pressure_trim(&mut self, settings: &ResumeSettings, now: Instant) -> Option<TrimLevel> {
        let edges = self.pressure.as_ref().map_or(0, Pressure::edges);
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

    /// The Debug window's section: the presence and each source's report, the pressure files and edges.
    pub(crate) fn debug(&self, ui: &mut Ui, settings: &ResumeSettings) {
        ui.collapsing("Presence and pressure", |ui| {
            self.presence_ui(ui, settings);
            ui.separator();
            self.pressure_ui(ui, settings);
        });
    }

    fn presence_ui(&self, ui: &mut Ui, settings: &ResumeSettings) {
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
            seconds(p.since.elapsed())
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
                    let why = if r.source == ve_os::presence::Source::Desktop && !settings.hyprland
                    {
                        "off in the settings"
                    } else {
                        r.why
                    };
                    ui.muted_label(why);
                    ui.end_row();
                }
            });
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
                            "some {:.2} / {:.2} / {:.2} %",
                            r.some.avg10_percent, r.some.avg60_percent, r.some.avg300_percent
                        ),
                        Some(Err(e)) => format!("unreadable: {e}"),
                        None => String::new(),
                    })
                    .on_hover_text("Share of time stalled on memory over 10 s, 60 s and 300 s");
                    ui.end_row();
                }
            });
    }
}

fn seconds(d: Duration) -> String {
    format!("{:.0} s", d.as_secs_f32())
}
