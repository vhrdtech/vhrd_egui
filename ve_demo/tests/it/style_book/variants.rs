//! Looks nobody has picked yet, side by side (BOOK-2). Each is drawn from parts that exist; the picked one goes into
//! `ve_device` and its picture leaves this file.

use egui::{Color32, Ui};
use ve_dash::{Status, StatusLight};
use ve_device::{
    HardwareState, HardwareSwitch, Notice, NoticeAction, PartState, SetBy, SettingRow, row,
};
use ve_theme::menu::NotFor;
use ve_theme::props::{Switch, hint};
use ve_theme::segments::{Segment, Segments};
use ve_theme::{ActionButton, Tokens, Tone, UiExt as _};

use super::picture;

/// The width of a picture with its variants.
const WIDTH: f32 = 860.0;
/// What the example switch does.
const POWER: &str = "48 V for the microphone, from the card";

/// Variants beside each other, each under its name.
fn variants(ui: &mut Ui, subject: &str, variants: &[fn(&mut Ui)]) {
    let width = ui.available_width() / variants.len() as f32 - ui.spacing().item_spacing.x;
    ui.horizontal_top(|ui| {
        for (i, variant) in variants.iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.strong(format!("{subject} {}", i + 1));
                ui.add_space(4.0);
                ui.push_id(i, variant);
            });
        }
    });
}

/// A switch on and one off, with the colour `on` takes from the tokens in place of the brand red.
fn switches(ui: &mut Ui, on: fn(&Tokens) -> Color32) {
    let theme = ui.theme();
    let tokens = Tokens::of(ui.ctx(), theme);
    let mut other = (*tokens).clone();
    other.colors.primary = on(&tokens);
    other.apply(ui.ctx(), theme);
    ui.add(Switch::new(&mut true, "Phantom power").tooltip(POWER));
    ui.add(Switch::new(&mut false, "Line input").tooltip(POWER));
    tokens.apply(ui.ctx(), theme);
}

/// The two positions as segments, `now` picked, `asked` in the accent colour.
fn positions(ui: &mut Ui, now: Option<bool>, asked: Option<bool>, why_off: Option<&str>) {
    let items = [(Some(false), "Off"), (Some(true), "On")].map(|(on, text)| {
        let segment = Segment::text(text, "Ask the card for this position")
            .off_because(why_off)
            .held_back(asked.is_some() && asked == on);
        (on, segment)
    });
    // `now` as `None` names no segment: none is picked.
    let _ = Segments::new("positions").choice(&now, items).show(ui);
}

fn light(ui: &mut Ui, status: Status, word: &str) {
    let theme = ve_dash::Theme::from_tokens(&Tokens::of_ui(ui));
    ui.add(StatusLight::new(status, word).theme(theme));
}

#[test]
fn a_switch_that_is_on() {
    picture("variant_on", WIDTH, |ui| {
        variants(
            ui,
            "On",
            &[
                |ui| switches(ui, |t| t.colors.primary),
                |ui| switches(ui, |t| t.colors.accent),
                |ui| switches(ui, |t| t.colors.good),
                |ui| switches(ui, |t| t.colors.off),
            ],
        );
    });
}

#[test]
fn a_switch_that_waits() {
    picture("variant_waiting", WIDTH, |ui| {
        variants(
            ui,
            "Waiting",
            &[
                |ui| {
                    let state = HardwareState::Waiting {
                        now: Some(false),
                        wanted: true,
                    };
                    let _ = HardwareSwitch::new("Phantom power", POWER, &state).show(ui);
                },
                |ui| {
                    ui.horizontal(|ui| {
                        let mut on = false;
                        ui.add(
                            Switch::new(&mut on, "Phantom power")
                                .disabled_because(Some("Waits for the card")),
                        );
                        light(ui, Status::Info, "switching on");
                    });
                },
                |ui| {
                    row(ui, "Phantom power", POWER, |ui| {
                        positions(ui, Some(false), Some(true), None);
                        ui.muted_label("switching on");
                    });
                },
            ],
        );
    });
}

#[test]
fn a_switch_that_was_refused() {
    picture("variant_refused", WIDTH, |ui| {
        variants(
            ui,
            "Refused",
            &[
                |ui| {
                    let state = HardwareState::Refused {
                        now: Some(false),
                        why: "the card is busy".to_owned(),
                    };
                    let _ = HardwareSwitch::new("Phantom power", POWER, &state).show(ui);
                },
                |ui| {
                    ui.horizontal(|ui| {
                        ui.add(Switch::new(&mut false, "Phantom power").tooltip(POWER));
                        ui.badge("refused", Tone::Crit, "The card is busy");
                    });
                },
                |ui| {
                    ui.add(Switch::new(&mut false, "Phantom power").tooltip(POWER));
                    let again = NoticeAction::new("Ask again", "Sends the same request again");
                    Notice::new(Tone::Crit, "The card is busy.")
                        .tag("refused")
                        .action(again)
                        .show(ui);
                },
            ],
        );
    });
}

#[test]
fn a_switch_nobody_knows() {
    picture("variant_unknown", WIDTH, |ui| {
        variants(
            ui,
            "Unknown",
            &[
                |ui| {
                    let state = HardwareState::Unknown {
                        why: "The card does not report it".to_owned(),
                    };
                    let _ = HardwareSwitch::new("Phantom power", POWER, &state).show(ui);
                },
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Phantom power");
                        light(ui, Status::Off, "unknown");
                        ui.add(ActionButton::new("On", "Ask the card to switch it on"));
                        ui.add(ActionButton::new("Off", "Ask the card to switch it off"));
                    });
                },
                |ui| {
                    row(ui, "Phantom power", POWER, |ui| {
                        positions(ui, None, None, None);
                        ui.muted_label("not reported");
                    });
                },
            ],
        );
    });
}

#[test]
fn who_set_a_value() {
    picture("variant_set_by", WIDTH, |ui| {
        variants(
            ui,
            "Set by",
            &[
                |ui| {
                    let by = SetBy::Other {
                        who: "project",
                        default: "10 ms",
                    };
                    let _ = SettingRow::new("Buffer", "How much is kept", by)
                        .show(ui, |ui| ui.label("20 ms"));
                    let _ = SettingRow::new("Period", "How often samples arrive", SetBy::Default)
                        .show(ui, |ui| ui.label("10 ms"));
                },
                |ui| {
                    row(ui, "Buffer", "How much is kept", |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label("20 ms");
                                ui.add(ActionButton::new("Reset", "Go back to 10 ms"));
                            });
                            hint(ui, "Set by project, default 10 ms");
                        });
                    });
                    row(ui, "Period", "How often samples arrive", |ui| {
                        ui.label("10 ms")
                    });
                },
                |ui| {
                    row(ui, "Buffer", "How much is kept", |ui| {
                        ui.label("20 ms");
                        ui.badge(
                            "project",
                            Tone::Neutral,
                            "Set by project; the default is 10 ms",
                        );
                        ui.add(ActionButton::new("Reset", "Go back to 10 ms"));
                    });
                    row(ui, "Period", "How often samples arrive", |ui| {
                        ui.label("10 ms")
                    });
                },
            ],
        );
    });
}

#[test]
fn what_a_device_does_not_offer() {
    picture("variant_unsupported", WIDTH, |ui| {
        variants(
            ui,
            "Unsupported",
            &[
                |ui| {
                    row(ui, "Mute", "Silences the input", |ui| {
                        PartState::Unsupported("The device has no mute.").show(ui)
                    });
                    row(ui, "Rate", "Samples a second", |ui| ui.label("48 kHz"));
                },
                |ui| {
                    row(ui, "Mute", "Silences the input", |ui| {
                        let why = Some("The device has no mute");
                        ui.add(ActionButton::new("Mute", "Silences it").disabled_because(why));
                    });
                    row(ui, "Rate", "Samples a second", |ui| ui.label("48 kHz"));
                },
                |ui| {
                    row(ui, "Rate", "Samples a second", |ui| ui.label("48 kHz"));
                    let _ = NotFor::new("Not offered by this device:")
                        .item("Mute", "The device has no mute")
                        .item("Gain", "The gain is a knob on the device")
                        .show(ui);
                },
            ],
        );
    });
}
