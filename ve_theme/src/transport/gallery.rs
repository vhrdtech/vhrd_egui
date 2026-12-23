//! The transport's gallery page: a simulated session to play with, then every state standing still.

use egui::{Rect, Sense, Ui, pos2, vec2};

use super::{
    KeyText, Playhead, RecordKey, RecordLight, Transport, TransportAsk, TransportState, speed_text,
};
use crate::{Tokens, UiExt};

/// The height of the page's bars.
const BAR: f32 = 27.0;
/// The speeds offered.
const SPEEDS: [i8; 5] = [1, 2, 4, 8, -1];
/// Where the simulated recordings lie, seconds; the last one goes on to the session's end.
const RECORDED_S: [(f64, f64); 2] = [(1.0, 5.5), (7.5, 12.45)];
/// The longest step of one frame, so a hidden window does not jump.
const STEP_MAX_S: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Play {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// A simulated session: what it holds, where it plays, what records.
#[derive(Clone, Debug)]
pub struct Deck {
    light: RecordLight,
    sources: bool,
    play: Play,
    at_s: f64,
    from_s: f64,
    length_s: f64,
    speed: i8,
    /// It plays to the end of a recording.
    stretch: bool,
    looping: bool,
    selection_s: Option<(f64, f64)>,
    /// Where the play to the end of a recording stops.
    until_s: Option<f64>,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            light: RecordLight::Idle,
            sources: false,
            play: Play::Stopped,
            at_s: 4.0,
            from_s: 4.0,
            length_s: 12.45,
            speed: 1,
            stretch: false,
            looping: false,
            selection_s: Some((3.0, 9.0)),
            until_s: None,
        }
    }
}

impl Deck {
    fn recording(&self) -> bool {
        self.light == RecordLight::Recording
    }

    /// The session `dt` seconds later.
    fn step(&mut self, dt: f64) {
        if self.recording() {
            self.length_s += dt;
            if self.play == Play::Stopped {
                self.at_s = self.length_s;
            }
        }
        if self.play != Play::Playing {
            return;
        }
        self.at_s += dt * f64::from(self.speed);
        if let Some((a, b)) = self.selection_s.filter(|_| self.looping)
            && !(a..b).contains(&self.at_s)
        {
            self.at_s = a;
        }
        if self.stretch
            && let Some(end) = self.until_s.filter(|end| self.passed(*end))
        {
            self.at_s = end;
            self.play = Play::Paused;
            self.stretch = false;
        }
        if !(0.0..self.length_s).contains(&self.at_s) {
            self.at_s = self.at_s.clamp(0.0, self.length_s);
            self.play = Play::Paused;
        }
    }

    /// Whether play reached `end`.
    fn passed(&self, end: f64) -> bool {
        if self.speed < 0 {
            self.at_s <= end
        } else {
            self.at_s >= end
        }
    }

    /// Where the recordings start and end, in order.
    fn edges_s(&self) -> Vec<f64> {
        let edges = RECORDED_S.into_iter().flat_map(|(a, b)| [a, b]);
        edges.filter(|&t| t <= self.length_s).collect()
    }

    /// The nearest start or end before the playhead, else the session's start.
    fn back_s(&self) -> Option<f64> {
        let edge = self.edges_s().into_iter().rfind(|&t| t < self.at_s);
        edge.or((self.at_s > 0.0).then_some(0.0))
    }

    /// The nearest start or end after the playhead.
    fn next_s(&self) -> Option<f64> {
        self.edges_s().into_iter().find(|&t| t > self.at_s)
    }

    /// Where a play to the end of a recording stops.
    fn stop_s(&self) -> Option<f64> {
        if self.speed < 0 {
            let starts = RECORDED_S.into_iter().rev().map(|(a, _)| a);
            return starts.into_iter().find(|&a| a < self.at_s);
        }
        let ends = RECORDED_S.into_iter().map(|(_, b)| b);
        ends.into_iter().find(|&b| b > self.at_s)
    }

    /// Play from the playhead, from the selection's start at the session's end; playing already, it goes on.
    fn begin(&mut self) {
        if self.play == Play::Stopped {
            if self.at_s >= self.length_s {
                self.at_s = self.selection_s.map_or(0.0, |s| s.0);
            }
            self.from_s = self.at_s;
        }
        self.play = Play::Playing;
    }

    fn take(&mut self, ask: TransportAsk) {
        match ask {
            TransportAsk::Record => self.sources = !self.sources,
            TransportAsk::Pause => {
                self.play = Play::Paused;
                self.stretch = false;
            }
            TransportAsk::Stretch => {
                self.until_s = self.stop_s();
                self.stretch = self.until_s.is_some();
                if self.stretch {
                    self.begin();
                }
            }
            TransportAsk::Through => {
                self.stretch = false;
                self.begin();
            }
            TransportAsk::Back => self.at_s = self.back_s().unwrap_or(self.at_s),
            TransportAsk::Next => self.at_s = self.next_s().unwrap_or(self.at_s),
            TransportAsk::Stop => {
                self.play = Play::Stopped;
                self.stretch = false;
                self.at_s = if self.recording() {
                    self.length_s
                } else {
                    self.from_s
                };
            }
            TransportAsk::Rewind => {
                self.at_s = 0.0;
                self.from_s = 0.0;
                if self.recording() && self.play == Play::Stopped {
                    self.play = Play::Paused;
                }
            }
            TransportAsk::Loop => self.looping = !self.looping,
            TransportAsk::Speed(s) => self.speed = s,
        }
    }

    /// Start or stop the simulated recording.
    fn record(&mut self, on: bool) {
        self.light = if on {
            RecordLight::Recording
        } else {
            RecordLight::Idle
        };
        if !on && self.play == Play::Stopped {
            self.from_s = self.at_s;
        }
    }

    fn state(&self) -> TransportState {
        let empty = (self.length_s <= 0.0)
            .then_some("The session holds nothing yet: record, or open a file");
        let stop =
            (self.play == Play::Stopped).then_some("Nothing has played from the playhead yet");
        let back = (self.back_s().is_none()).then_some("The playhead is at the start");
        let next = (self.next_s().is_none()).then_some("Nothing starts or ends after the playhead");
        let no_range = self
            .selection_s
            .is_none()
            .then_some("Select a time range on the timeline first");
        let playing = self.play == Play::Playing;
        let through = playing && !self.stretch && !self.looping;
        let no_end = (!playing && self.stop_s().is_none())
            .then_some("No recording ends that way from the playhead");
        TransportState {
            record: Some(RecordKey {
                light: self.light,
                open: self.sources,
                text: KeyText::new(match self.light {
                    RecordLight::Idle => {
                        "Nothing records. Opens or closes Sources: tick what to record and start"
                    }
                    RecordLight::Recording => {
                        "This project records. Opens or closes Sources, where Stop ends it"
                    }
                    RecordLight::Elsewhere => {
                        "Another open project records: show its tab to stop it. Opens or closes Sources"
                    }
                }),
            }),
            playing,
            play: KeyText::new(if playing {
                "Pause playback"
            } else {
                "Play this recording, or the next one, and pause at the end of the recording"
            })
            .off_because(empty.or(no_end)),
            stop: KeyText::new("Stop playback and put the playhead back where play began")
                .off_because(empty.or(stop)),
            through,
            through_key: KeyText::new(if through {
                "Pause playback"
            } else {
                "Play on through the gaps to the end of the project"
            })
            .off_because(empty),
            back: KeyText::new(
                "Go to the start or end of a recording before the playhead; with Shift, to the very start",
            )
            .off_because(empty.or(back)),
            next: KeyText::new("Go to the start or end of a recording after the playhead")
                .off_because(empty.or(next)),
            looping: self.looping,
            loop_key: KeyText::new(if self.looping {
                "Looping the selection. Click to stop looping"
            } else {
                "Loop the selection"
            })
            .off_because(empty.or(no_range)),
            speed: self.speed,
            speeds: SPEEDS.to_vec(),
            speed_key: KeyText::new(format!("Playback speed: {}", speed_text(self.speed)))
                .off_because(empty),
            playhead: (self.length_s > 0.0).then_some(Playhead {
                at_s: self.at_s,
                length_s: self.length_s,
                live: self.recording() && self.play == Play::Stopped,
                loop_range_s: self.selection_s.filter(|_| self.looping),
            }),
            display_tip: "The playhead's place and the session's length".to_owned(),
        }
    }
}

/// The page's state: the session played with.
#[derive(Clone, Debug, Default)]
pub struct TransportGallery {
    deck: Deck,
}

impl TransportGallery {
    /// The page.
    pub fn ui(&mut self, ui: &mut Ui) {
        ui.muted_label("A simulated session of two recordings: record, play, stop, jump, loop.");
        let dt = ui.input(|i| f64::from(i.stable_dt)).min(STEP_MAX_S);
        self.deck.step(dt);
        if self.deck.recording() || self.deck.play == Play::Playing {
            ui.ctx().request_repaint();
        }
        if let Some(ask) = bar(ui, "deck", &self.deck) {
            self.deck.take(ask);
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let mut on = self.deck.recording();
            if ui
                .switch(&mut on, "Recording")
                .on_hover_text("Start or stop the simulated recording; an app does this in Sources")
                .changed()
            {
                self.deck.record(on);
            }
            if ui
                .button("Empty session")
                .on_hover_text("Throw away what the simulated session holds")
                .clicked()
            {
                self.deck = Deck {
                    length_s: 0.0,
                    at_s: 0.0,
                    from_s: 0.0,
                    ..Deck::default()
                };
            }
            if ui
                .button("Filled session")
                .on_hover_text("A session of 12.45 s with a selection")
                .clicked()
            {
                self.deck = Deck::default();
            }
        });
        ui.section_header("Every state", "Each state of the widget, standing still");
        for (name, deck) in states() {
            ui.muted_label(name);
            bar(ui, name, &deck);
        }
    }
}

/// Every state that looks different, standing still.
fn states() -> Vec<(&'static str, Deck)> {
    let rest = Deck::default;
    let playing = || Deck {
        play: Play::Playing,
        ..Deck::default()
    };
    let recording = || Deck {
        light: RecordLight::Recording,
        at_s: 12.45,
        ..Deck::default()
    };
    vec![
        (
            "Empty",
            Deck {
                length_s: 0.0,
                at_s: 0.0,
                selection_s: None,
                ..rest()
            },
        ),
        (
            "Stopped at the start, no selection",
            Deck {
                at_s: 0.0,
                selection_s: None,
                ..rest()
            },
        ),
        ("Stopped", rest()),
        ("Playing to the end of the project", playing()),
        (
            "Playing to the end of a recording",
            Deck {
                stretch: true,
                ..playing()
            },
        ),
        (
            "Paused",
            Deck {
                play: Play::Paused,
                at_s: 6.2,
                ..rest()
            },
        ),
        (
            "Looping the selection",
            Deck {
                looping: true,
                at_s: 5.0,
                ..playing()
            },
        ),
        (
            "Playing backward",
            Deck {
                speed: -1,
                ..playing()
            },
        ),
        (
            "Sources open",
            Deck {
                sources: true,
                ..rest()
            },
        ),
        ("Recording", recording()),
        (
            "Recording, Sources open",
            Deck {
                sources: true,
                ..recording()
            },
        ),
        (
            "Recording and playing an earlier part",
            Deck {
                play: Play::Playing,
                at_s: 4.0,
                ..recording()
            },
        ),
        (
            "Another project records",
            Deck {
                light: RecordLight::Elsewhere,
                ..rest()
            },
        ),
    ]
}

/// A bottom bar with `deck`'s transport at its left end.
fn bar(ui: &mut Ui, id: &'static str, deck: &Deck) -> Option<TransportAsk> {
    let palette = Tokens::of_ui(ui).colors;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 0.0, palette.surface);
    let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 1.0));
    let ask = Transport::new(id, &deck.state())
        .height(BAR)
        .show_at(ui, &painter, rect.min)
        .ask;
    painter.rect_filled(top, 0.0, palette.line);
    ask
}
