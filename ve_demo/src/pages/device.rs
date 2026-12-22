//! ve_device (DEV-1): the panel of a made-up sound card. Its phantom power answers a second after it is asked and
//! refuses every third request; unplugging the card shows what the panel keeps.
//!
//! Run: `cargo run -p ve_demo -- --page device`

use egui::Ui;
use ve_device::{
    ChannelTable, Column, Fold, HardwareState, HardwareSwitch, Level, LevelBar, Notice,
    NoticeAction, PanelHeader, PartState, Reading, SetBy, SettingRow, TableRow, kept, row,
};
use ve_theme::props::ScalarField;
use ve_theme::{ActionButton, Tone, UiExt as _};

/// How long the made-up card takes to answer, seconds.
const ANSWER_AFTER_S: f64 = 1.0;
/// Every how many requests the card refuses one.
const REFUSES_EVERY: u32 = 3;
/// The card's period unless somebody sets it, milliseconds.
const PERIOD_DEFAULT_MS: f32 = 10.0;
/// The scale under the level bar, dBFS.
const MARKS: [f32; 6] = [-90.0, -72.0, -54.0, -36.0, -18.0, 0.0];

/// The made-up card and what the panel knows of it.
pub struct Page {
    plugged: bool,
    recording: bool,
    gain_db: f32,
    period_ms: f32,
    power: HardwareState,
    /// When the card answers the request under way, on egui's clock.
    answer_at_s: f64,
    requests: u32,
    input: usize,
    /// The level of the last frame the card was there.
    level: Option<Level>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            plugged: true,
            recording: false,
            gain_db: 12.0,
            period_ms: PERIOD_DEFAULT_MS,
            power: HardwareState::Unknown {
                why: "The card has not said since it was plugged in".to_owned(),
            },
            answer_at_s: 0.0,
            requests: 0,
            input: 0,
            level: None,
        }
    }
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        self.step(ui);
        ui.check(&mut self.plugged, "The card is plugged in");
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let (state, tone, why) = match (self.plugged, self.recording) {
                (false, _) => ("not connected", Tone::Crit, "The card is away"),
                (true, true) => ("recording", Tone::Crit, "The card records"),
                (true, false) => ("idle", Tone::Neutral, "Connected and not recording"),
            };
            PanelHeader::new("audio0", "The role this card plays")
                .aside("made up", "No real device: this page plays one")
                .show(ui, |ui| {
                    ui.badge(state, tone, why);
                    ui.label("Example card");
                });
            self.notices(ui);
            self.recording(ui);
            self.inputs(ui);
            self.settings(ui);
        });
    }
}

impl Page {
    /// Why nothing can be changed now.
    fn off(&self) -> Option<&'static str> {
        if !self.plugged {
            Some("The card is not connected")
        } else if self.recording {
            Some("Fixed while the card records: stop first")
        } else {
            None
        }
    }

    /// Moves the made-up card on to this frame.
    fn step(&mut self, ui: &Ui) {
        let now_s = ui.input(|i| i.time);
        if !self.plugged {
            self.recording = false;
            return;
        }
        if let HardwareState::Waiting { now, wanted } = self.power {
            if now_s < self.answer_at_s {
                ui.ctx().request_repaint();
            } else if self.requests.is_multiple_of(REFUSES_EVERY) {
                let why = "the card is busy, ask again".to_owned();
                self.power = HardwareState::Refused { now, why };
            } else {
                self.power = HardwareState::Known(wanted);
            }
        }
        if self.recording {
            let value = -30.0 + 8.0 * (now_s * 1.7).sin() as f32 + self.gain_db / 2.0;
            let peak = value + 6.0 + 4.0 * (now_s * 5.3).sin() as f32;
            let held = self.level.and_then(|l| l.held).unwrap_or(peak).max(peak);
            self.level = Some(Level {
                value,
                peak: Some(peak),
                held: Some(held),
            });
            ui.ctx().request_repaint();
        }
    }

    fn notices(&mut self, ui: &mut Ui) {
        let amplified = self.gain_db > 0.0;
        let fold = Fold::new(
            "notices",
            format!("Notices ({})", u8::from(amplified)),
            "What the card needs from you",
        );
        if !amplified {
            fold.show(ui, |ui| {
                PartState::Empty("No notices: the card records as it is set.").show(ui)
            });
            return;
        }
        fold.summary("the gain adds noise").show(ui, |ui| {
            let action = NoticeAction::new("Set to 0 dB", "Sets the system's gain to 0 dB");
            let notice = Notice::new(
                Tone::Warn,
                format!("The system amplifies the input by {:.0} dB.", self.gain_db),
            )
            .tag("gain")
            .advice("Turn the card's own knob up instead.")
            .action(action.disabled_because(self.off()));
            if notice.show(ui).clicked {
                self.gain_db = 0.0;
            }
        });
    }

    fn recording(&mut self, ui: &mut Ui) {
        let (word, about) = if self.recording {
            ("Stop", "Ends the recording")
        } else {
            ("Record", "Starts a recording")
        };
        let away = (!self.plugged).then_some("The card is not connected");
        let mut clicked = false;
        Fold::new("recording", "Recording", "What the card records")
            .summary(if self.recording {
                "48 kHz, 2 channels"
            } else {
                "stopped"
            })
            .actions(|ui| {
                clicked = ui
                    .add(ActionButton::new(word, about).disabled_because(away))
                    .clicked();
            })
            .show(ui, |ui| {
                if !self.plugged {
                    let back =
                        "Plug it in: the panel goes on by itself. Below are its last values.";
                    PartState::Gone {
                        text: "The card is not on this computer",
                        back,
                    }
                    .show(ui);
                }
                let Some(level) = self.level else {
                    PartState::Empty("Levels show here while the card records.").show(ui);
                    return;
                };
                kept(ui, !self.recording, |ui| levels(ui, level));
            });
        if clicked {
            self.recording = !self.recording;
            if self.recording {
                self.level = None;
            }
        }
    }

    fn inputs(&mut self, ui: &mut Ui) {
        Fold::new("inputs", "Inputs", "The card's inputs and their power")
            .summary("2 inputs")
            .show(ui, |ui| {
                let columns = [
                    Column::new("Input", "The number printed on the card"),
                    Column::new("Plug", "What is plugged in"),
                ];
                ChannelTable::new("inputs", &columns).show(ui, |rows| {
                    for (i, (name, plug)) in [("1", "microphone"), ("2", "nothing")]
                        .into_iter()
                        .enumerate()
                    {
                        let row = TableRow::new(name)
                            .selected(self.input == i)
                            .pick("Record this input")
                            .disabled_because(self.off());
                        let row = rows.row(row, |cells| {
                            cells.text(plug);
                        });
                        if row.clicked() {
                            self.input = i;
                        }
                    }
                });
                let away = (!self.plugged).then_some("The card is not connected");
                let power = HardwareSwitch::new(
                    "Phantom power",
                    "48 V on the input, for microphones that need it",
                    &self.power,
                )
                .disabled_because(away)
                .show(ui);
                if let Some(wanted) = power.wanted {
                    self.requests += 1;
                    self.answer_at_s = ui.input(|i| i.time) + ANSWER_AFTER_S;
                    let now = match self.power {
                        HardwareState::Known(on) => Some(on),
                        HardwareState::Refused { now, .. } | HardwareState::Waiting { now, .. } => {
                            now
                        }
                        HardwareState::Unknown { .. } => None,
                    };
                    self.power = HardwareState::Waiting { now, wanted };
                }
                PartState::Unsupported("The card has no mute.").show(ui);
            });
    }

    fn settings(&mut self, ui: &mut Ui) {
        Fold::new("settings", "Settings", "How the card is set")
            .summary(format!("{:.0} ms", self.period_ms))
            .show(ui, |ui| {
                let set_by = if self.period_ms == PERIOD_DEFAULT_MS {
                    SetBy::Default
                } else {
                    SetBy::Other {
                        who: "you",
                        default: "10 ms",
                    }
                };
                let reset = SettingRow::new("Period", "How often samples arrive", set_by)
                    .disabled_because(self.off())
                    .show(ui, |ui| {
                        ui.add(
                            ScalarField::new(&mut self.period_ms)
                                .range(3.0..=50.0)
                                .unit("ms"),
                        )
                    })
                    .reset;
                if reset {
                    self.period_ms = PERIOD_DEFAULT_MS;
                }
            });
    }
}

/// The bar and its numbers.
fn levels(ui: &mut Ui, level: Level) {
    ui.add(
        LevelBar::new("Input", Some(level), -90.0..=0.0, "dBFS")
            .limit(-1.0)
            .marks(&MARKS),
    );
    for (name, about, value) in [
        (
            "Level",
            "The mean of the last tenth of a second",
            Some(level.value),
        ),
        ("Peak", "The loudest sample of that time", level.peak),
        (
            "Highest",
            "The loudest sample of this recording",
            level.held,
        ),
    ] {
        row(ui, name, about, |ui| {
            let text = value.map(|v| format!("{v:.1}"));
            ui.add(Reading::new(name, text.as_deref(), "dBFS").widest("−120.0"));
        });
    }
}
