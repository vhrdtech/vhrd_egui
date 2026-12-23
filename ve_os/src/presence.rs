//! Whether the person can see the app (OS-5): [`State::Shown`], [`State::Background`] (unfocused, no input for a
//! while) or [`State::Hidden`], from several sources that each say how sure they are.
//!
//! - The window system ([`ViewportFacts`], egui's `ViewportInfo`): minimized, occluded, focused. winit reports
//!   occlusion on X11, macOS and iOS, so `occluded` is sure whenever it is known; on Wayland it stays unknown
//!   until winit emits `Occluded` there too (winit PRs 4709 and 4710).
//! - The desktop ([`DesktopFacts`], from [`crate::hyprland`]): whether any window of the app is on a shown
//!   workspace, and focus.
//! - The idle rule: no input for [`PresenceSettings::guess_hidden_after`] while unfocused is a guess of Hidden.
//!
//! [`Tracker::update`] combines them: a sure source saying Hidden wins; else a sure source saying shown gives
//! Shown or Background by focus and input; else the idle rule's guess. Time comes in as an argument, so the
//! rules are tested with a fake clock.

use std::time::Duration;

use web_time::Instant;
/// What the person sees of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// On screen, focused or used lately.
    Shown,
    /// On screen as far as is known, but unfocused and without input for a while.
    Background,
    /// Not on screen: minimized, occluded, on another workspace, the screen off.
    Hidden,
}

impl State {
    /// One word for the Debug window.
    pub fn name(self) -> &'static str {
        match self {
            Self::Shown => "shown",
            Self::Background => "background",
            Self::Hidden => "hidden",
        }
    }
}

/// How sure a source is of what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certainty {
    /// The window system or the compositor said so.
    Sure,
    /// Inferred from focus and input alone.
    Guess,
}

/// Where a report came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The window system, through egui's `ViewportInfo`.
    Viewport,
    /// The compositor: Hyprland's IPC.
    Desktop,
    /// Focus and the time since the last input.
    Idle,
}

impl Source {
    /// One word for the Debug window.
    pub fn name(self) -> &'static str {
        match self {
            Self::Viewport => "window system",
            Self::Desktop => "Hyprland",
            Self::Idle => "idle rule",
        }
    }
}

/// What the window system says of the window: egui's `ViewportInfo` fields, `None` where it does not know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewportFacts {
    /// Minimized (iconified).
    pub minimized: Option<bool>,
    /// Covered or on a hidden workspace: winit's `Occluded`.
    pub occluded: Option<bool>,
    /// Has the keyboard focus.
    pub focused: Option<bool>,
}

#[cfg(feature = "egui")]
impl From<&egui::ViewportInfo> for ViewportFacts {
    fn from(info: &egui::ViewportInfo) -> Self {
        Self {
            minimized: info.minimized,
            occluded: info.occluded,
            focused: info.focused,
        }
    }
}

/// What the compositor says of the app's windows together ([`crate::hyprland::Hyprland::desktop`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesktopFacts {
    /// The workspace of one of them at least is shown on a powered monitor.
    pub shown: bool,
    /// One of them has the keyboard focus.
    pub focused: bool,
}

/// Everything the tracker is told each time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The window system's view.
    pub viewport: ViewportFacts,
    /// The compositor's view, `None` without one that tells (not Hyprland, no window found yet, or one whose
    /// place is not told).
    pub desktop: Option<DesktopFacts>,
    /// When the app last had input, `None` before any.
    pub last_input: Option<Instant>,
}

/// The idle rule's times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresenceSettings {
    /// Unfocused and without input this long: Background.
    pub background_after: Duration,
    /// Unfocused and without input this long, with no sure source saying shown: a guess of Hidden.
    pub guess_hidden_after: Duration,
}

impl Default for PresenceSettings {
    fn default() -> Self {
        Self {
            background_after: Duration::from_secs(60),
            guess_hidden_after: Duration::from_secs(15 * 60),
        }
    }
}

/// What one source says now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    /// The source.
    pub source: Source,
    /// What it says; `None`: it does not know.
    pub state: Option<State>,
    /// How sure it is.
    pub certainty: Certainty,
    /// Why, in a few words.
    pub why: &'static str,
}

/// The combined answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presence {
    /// What the person sees.
    pub state: State,
    /// How sure: [`Certainty::Sure`] when a sure source decided.
    pub certainty: Certainty,
    /// The source that decided.
    pub source: Source,
    /// Since when the state and certainty hold.
    pub since: Instant,
}

impl Presence {
    /// Hidden, and a sure source says so: the app may stop drawing and trim.
    pub fn surely_hidden(&self) -> bool {
        self.state == State::Hidden && self.certainty == Certainty::Sure
    }
}

/// A change of the presence: what it was and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// Before.
    pub from: Presence,
    /// Now.
    pub to: Presence,
}

/// Number of sources: one report each.
const SOURCES: usize = 3;

/// Keeps the presence from the facts it is given.
#[derive(Clone, Debug)]
pub struct Tracker {
    presence: Presence,
    reports: [Report; SOURCES],
    /// Stands in for the last input before any.
    started: Instant,
}

impl Tracker {
    /// Shown, as a guess, at `now`.
    pub fn new(now: Instant) -> Self {
        let unknown = |source| Report {
            source,
            state: None,
            certainty: Certainty::Guess,
            why: "not asked yet",
        };
        Self {
            presence: Presence {
                state: State::Shown,
                certainty: Certainty::Guess,
                source: Source::Idle,
                since: now,
            },
            reports: [
                unknown(Source::Viewport),
                unknown(Source::Desktop),
                unknown(Source::Idle),
            ],
            started: now,
        }
    }

    /// The presence now.
    pub fn presence(&self) -> Presence {
        self.presence
    }

    /// What each source said at the last update: the window system, the desktop, the idle rule.
    pub fn reports(&self) -> &[Report] {
        &self.reports
    }

    /// Take the facts at `now`; returns the change when the state or its certainty changed.
    pub fn update(
        &mut self,
        now: Instant,
        facts: &Facts,
        settings: &PresenceSettings,
    ) -> Option<Change> {
        let idle_for = now.saturating_duration_since(facts.last_input.unwrap_or(self.started));
        let focused = facts
            .desktop
            .map(|d| d.focused)
            .or(facts.viewport.focused)
            .unwrap_or(false);
        self.reports = [
            viewport_report(&facts.viewport),
            desktop_report(facts.desktop),
            idle_report(focused, idle_for, settings),
        ];
        let sure = |state| {
            self.reports
                .iter()
                .find(|r| r.certainty == Certainty::Sure && r.state == Some(state))
        };
        let background = !focused && idle_for >= settings.background_after;
        let (state, certainty, source) = if let Some(r) = sure(State::Hidden) {
            (State::Hidden, Certainty::Sure, r.source)
        } else if let Some(r) = sure(State::Shown) {
            let state = if background {
                State::Background
            } else {
                State::Shown
            };
            (state, Certainty::Sure, r.source)
        } else {
            let idle = &self.reports[2];
            (
                idle.state.unwrap_or(State::Shown),
                Certainty::Guess,
                Source::Idle,
            )
        };
        let from = self.presence;
        if from.state == state && from.certainty == certainty {
            self.presence.source = source;
            return None;
        }
        self.presence = Presence {
            state,
            certainty,
            source,
            since: now,
        };
        Some(Change {
            from,
            to: self.presence,
        })
    }

    /// How long until the idle rule may change the presence without new facts, for a wake-up; `None` when no
    /// time alone changes it.
    pub fn next_change_in(
        &self,
        now: Instant,
        facts: &Facts,
        settings: &PresenceSettings,
    ) -> Option<Duration> {
        if self.presence.surely_hidden() {
            return None;
        }
        let idle_for = now.saturating_duration_since(facts.last_input.unwrap_or(self.started));
        [settings.background_after, settings.guess_hidden_after]
            .into_iter()
            .filter(|&at| at > idle_for)
            .map(|at| at - idle_for)
            .min()
    }
}

fn viewport_report(v: &ViewportFacts) -> Report {
    let report = |state, why| Report {
        source: Source::Viewport,
        state,
        certainty: Certainty::Sure,
        why,
    };
    match (v.minimized, v.occluded) {
        (Some(true), _) => report(Some(State::Hidden), "minimized"),
        (_, Some(true)) => report(Some(State::Hidden), "occluded"),
        (_, Some(false)) => report(Some(State::Shown), "not occluded"),
        _ => Report {
            certainty: Certainty::Guess,
            ..report(None, "does not report occlusion")
        },
    }
}

fn desktop_report(d: Option<DesktopFacts>) -> Report {
    match d {
        Some(d) => Report {
            source: Source::Desktop,
            state: Some(if d.shown { State::Shown } else { State::Hidden }),
            certainty: Certainty::Sure,
            why: if d.shown {
                "its workspace is shown"
            } else {
                "its workspace is not shown"
            },
        },
        None => Report {
            source: Source::Desktop,
            state: None,
            certainty: Certainty::Guess,
            why: "no compositor that tells",
        },
    }
}

fn idle_report(focused: bool, idle_for: Duration, s: &PresenceSettings) -> Report {
    let (state, why) = if focused {
        (State::Shown, "focused")
    } else if idle_for >= s.guess_hidden_after {
        (State::Hidden, "unfocused, no input for long")
    } else if idle_for >= s.background_after {
        (State::Background, "unfocused, no input for a while")
    } else {
        (State::Shown, "input lately")
    };
    Report {
        source: Source::Idle,
        state: Some(state),
        certainty: Certainty::Guess,
        why,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: PresenceSettings = PresenceSettings {
        background_after: Duration::from_secs(60),
        guess_hidden_after: Duration::from_secs(600),
    };

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn desktop(shown: bool, focused: bool) -> Option<DesktopFacts> {
        Some(DesktopFacts { shown, focused })
    }

    #[test]
    fn starts_shown_as_a_guess() {
        let t0 = Instant::now();
        let mut t = Tracker::new(t0);
        assert_eq!(t.update(t0, &Facts::default(), &S), None);
        let p = t.presence();
        assert_eq!((p.state, p.certainty), (State::Shown, Certainty::Guess));
        assert!(!p.surely_hidden());
    }

    #[test]
    fn the_desktop_hides_and_shows_for_sure() {
        let t0 = Instant::now();
        let mut t = Tracker::new(t0);
        let mut facts = Facts {
            desktop: desktop(true, true),
            last_input: Some(t0),
            ..Facts::default()
        };
        let shown = t.update(t0, &facts, &S).expect("guess to sure");
        assert_eq!(shown.to.certainty, Certainty::Sure);
        assert_eq!(shown.to.source, Source::Desktop);

        facts.desktop = desktop(false, false);
        let hidden = t.update(t0 + secs(1), &facts, &S).expect("hidden");
        assert!(hidden.to.surely_hidden());
        assert_eq!(hidden.to.since, t0 + secs(1));
        assert_eq!(t.update(t0 + secs(5), &facts, &S), None, "still hidden");
        assert_eq!(t.presence().since, t0 + secs(1), "since the edge");

        facts.desktop = desktop(true, true);
        let back = t.update(t0 + secs(9), &facts, &S).expect("shown again");
        assert_eq!(back.from.state, State::Hidden);
        assert_eq!(back.to.state, State::Shown);
    }

    #[test]
    fn minimized_or_occluded_is_hidden_for_sure() {
        let t0 = Instant::now();
        for viewport in [
            ViewportFacts {
                minimized: Some(true),
                ..ViewportFacts::default()
            },
            ViewportFacts {
                occluded: Some(true),
                ..ViewportFacts::default()
            },
        ] {
            let mut t = Tracker::new(t0);
            let facts = Facts {
                viewport,
                desktop: desktop(true, true),
                last_input: Some(t0),
            };
            let change = t.update(t0, &facts, &S).expect("hidden");
            assert!(
                change.to.surely_hidden(),
                "{viewport:?} wins over a shown desktop"
            );
            assert_eq!(change.to.source, Source::Viewport);
        }
    }

    /// winit's `Occluded(false)` is sure too: once it arrives on Wayland it counts without a desktop source.
    #[test]
    fn not_occluded_is_shown_for_sure() {
        let t0 = Instant::now();
        let mut t = Tracker::new(t0);
        let facts = Facts {
            viewport: ViewportFacts {
                occluded: Some(false),
                focused: Some(true),
                ..ViewportFacts::default()
            },
            ..Facts::default()
        };
        let change = t.update(t0, &facts, &S).expect("sure");
        assert_eq!(
            (change.to.state, change.to.certainty),
            (State::Shown, Certainty::Sure)
        );
    }

    #[test]
    fn unfocused_without_input_goes_to_background() {
        let t0 = Instant::now();
        let mut t = Tracker::new(t0);
        let facts = Facts {
            desktop: desktop(true, false),
            last_input: Some(t0),
            ..Facts::default()
        };
        t.update(t0, &facts, &S);
        assert_eq!(t.next_change_in(t0 + secs(10), &facts, &S), Some(secs(50)));
        assert_eq!(t.update(t0 + secs(59), &facts, &S), None);
        let bg = t.update(t0 + secs(60), &facts, &S).expect("background");
        assert_eq!(
            (bg.to.state, bg.to.certainty),
            (State::Background, Certainty::Sure)
        );
        // A sure source says shown: the idle rule's guess of hidden does not win.
        assert_eq!(t.update(t0 + secs(3600), &facts, &S), None);
        assert_eq!(t.presence().state, State::Background);
    }

    #[test]
    fn the_idle_rule_only_guesses_hidden() {
        let t0 = Instant::now();
        let mut t = Tracker::new(t0);
        let facts = Facts {
            viewport: ViewportFacts {
                focused: Some(false),
                ..ViewportFacts::default()
            },
            ..Facts::default()
        };
        assert_eq!(t.update(t0, &facts, &S), None);
        let bg = t.update(t0 + secs(60), &facts, &S).expect("background");
        assert_eq!(bg.to.certainty, Certainty::Guess);
        assert_eq!(t.next_change_in(t0 + secs(60), &facts, &S), Some(secs(540)));
        let hidden = t.update(t0 + secs(600), &facts, &S).expect("hidden");
        assert_eq!(hidden.to.state, State::Hidden);
        assert!(!hidden.to.surely_hidden(), "a guess is never sure");
        assert_eq!(t.next_change_in(t0 + secs(600), &facts, &S), None);

        // Input brings it back.
        let used = Facts {
            last_input: Some(t0 + secs(700)),
            ..facts
        };
        let back = t.update(t0 + secs(700), &used, &S).expect("shown");
        assert_eq!(back.to.state, State::Shown);
    }

    #[test]
    fn reports_name_each_source() {
        let t0 = Instant::now();
        let mut t = Tracker::new(t0);
        t.update(
            t0,
            &Facts {
                viewport: ViewportFacts {
                    minimized: Some(true),
                    ..ViewportFacts::default()
                },
                desktop: desktop(true, true),
                last_input: None,
            },
            &S,
        );
        let r = t.reports();
        assert_eq!(r[0].source, Source::Viewport);
        assert_eq!(r[0].why, "minimized");
        assert_eq!(r[1].state, Some(State::Shown));
        assert_eq!(r[2].certainty, Certainty::Guess);
    }
}
