//! The parts as pictures, in both themes: a whole panel, and every state of the parts.

use egui::{Theme, Ui, vec2};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_device::{
    ChannelTable, Column, Fold, HardwareState, HardwareSwitch, Level, LevelBar, Notice,
    NoticeAction, PanelHeader, PartState, Reading, SetBy, SettingRow, TableRow, kept, row,
};
use ve_theme::props::TextField;
use ve_theme::{ActionButton, ConfirmButton, Tokens, Tone, UiExt as _};

/// The scale under a sound card's level bars.
const DBFS_MARKS: [f32; 7] = [-90.0, -72.0, -54.0, -36.0, -18.0, -6.0, 0.0];

fn picture(name: &str, width: f32, add: fn(&mut Ui)) {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = Harness::builder()
            .with_size(vec2(width, 900.0))
            .with_theme(theme)
            .build_ui(move |ui| {
                let bg = Tokens::of(ui.ctx(), theme).colors.surface;
                ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
                egui::Frame::new().inner_margin(12.0).show(ui, add);
            });
        ve_theme::setup(&h.ctx);
        // No animation time is reduced motion: a spinner stands still, the same on every run.
        h.ctx.all_styles_mut(|style| style.animation_time = 0.0);
        h.fit_contents();
        h.run_steps(4);
        h.snapshot_options(
            format!("{name}_{suffix}"),
            &SnapshotOptions::new().max_failed_pixels(20),
        );
        results.extend(h.take_snapshot_results());
    }
}

#[test]
fn a_whole_panel() {
    picture("panel", 560.0, |ui| {
        PanelHeader::new("audio0", "The role this card plays in the project")
            .aside("WASAPI", "The system's interface to the card")
            .show(ui, |ui| {
                let label = "Microphone".to_owned();
                let _ = TextField::new(&label)
                    .width(104.0)
                    .tooltip("Your name for the role")
                    .show(ui);
                ui.badge("recording", Tone::Crit, "The card records into the project");
                ui.label("UMC202HD");
            });
        Fold::new("notices", "Notices (1)", "What the card needs from you")
            .summary("the gain adds noise")
            .show(ui, |ui| {
                Notice::new(Tone::Warn, "The system amplifies the input by 12 dB.")
                    .tag("gain")
                    .advice("Turn the card's own knob up instead.")
                    .action(NoticeAction::new(
                        "Set to 0 dB",
                        "Sets the system's gain to 0 dB",
                    ))
                    .show(ui);
            });
        Fold::new("recording", "Recording", "What the card records now")
            .badge("live", Tone::Good, "Samples arrive")
            .summary("48 kHz, 24 bit, 2 channels")
            .actions(|ui| {
                ui.add(ActionButton::new("Stop", "Ends the recording"));
            })
            .show(ui, |ui| {
                let level = Level {
                    value: -21.0,
                    peak: Some(-9.0),
                    held: Some(-4.2),
                };
                ui.horizontal_top(|ui| {
                    ui.add(
                        LevelBar::new("Input 1", Some(level), -90.0..=0.0, "dBFS")
                            .limit(-1.0)
                            .marks(&DBFS_MARKS)
                            .width(340.0),
                    );
                    ui.add(Reading::new("peak", Some("-9.0"), "dBFS").widest("−120.0"));
                });
                row(ui, "Clock", "The card's clock against the PC's", |ui| {
                    ui.add(Reading::new("clock", Some("+12.4"), "ppm").widest("−120.0"));
                });
            });
        Fold::new("setup", "Settings", "How the card is set")
            .summary("48 kHz")
            .closed_because(Some("Closed while the card records"))
            .show(ui, |_| ());
    });
}

#[test]
fn the_switch_in_every_state() {
    picture("switch", 420.0, |ui| {
        let unknown = HardwareState::Unknown {
            why: "The card does not report it".to_owned(),
        };
        let refused = HardwareState::Refused {
            now: Some(false),
            why: "the card is busy".to_owned(),
        };
        for (name, state) in [
            ("Reported off", HardwareState::Known(false)),
            ("Reported on", HardwareState::Known(true)),
            (
                "Waiting",
                HardwareState::Waiting {
                    now: Some(false),
                    wanted: true,
                },
            ),
            (
                "Waiting, unknown before",
                HardwareState::Waiting {
                    now: None,
                    wanted: false,
                },
            ),
            ("Refused", refused),
            ("Unknown", unknown),
        ] {
            ui.push_id(name, |ui| {
                HardwareSwitch::new(name, "48 V on the input", &state).show(ui)
            });
        }
        let _ = HardwareSwitch::new("Not now", "48 V on the input", &HardwareState::Known(true))
            .disabled_because(Some("The card records"))
            .show(ui);
    });
}

#[test]
fn a_form_and_a_table() {
    picture("form", 560.0, |ui| {
        let by = SetBy::Other {
            who: "this project",
            default: "10 ms",
        };
        let _ = SettingRow::new("Period", "How often samples arrive", SetBy::Default)
            .show(ui, |ui| ui.label("10 ms"));
        let _ = SettingRow::new("Buffer", "How much is kept", by).show(ui, |ui| ui.label("20 ms"));
        let _ = SettingRow::new("Rate", "Samples a second", by)
            .problem(Some("The card does not take 44.1 kHz"))
            .show(ui, |ui| ui.label("44.1 kHz"));
        let _ = SettingRow::new("Channels", "How many are recorded", by)
            .disabled_because(Some("Fixed while the card records: stop first"))
            .show(ui, |ui| ui.label("2"));
        ui.separator();
        let columns = [
            Column::new("Pin", "The pin's name"),
            Column::new("Use", "What it does"),
            Column::new("State", "What was read last"),
        ];
        ChannelTable::new("pins", &columns).show(ui, |rows| {
            let pick = "Use this pin";
            rows.row(TableRow::new("PA5").pick(pick).selected(true), |cells| {
                cells.text("clock");
                cells.add(|ui| ui.badge("high", Tone::Good, "Read just now"));
            });
            rows.row(TableRow::new("PA6").pick(pick), |cells| {
                cells.text("free");
                cells.mono("low");
            });
            let used = TableRow::new("PA7")
                .pick(pick)
                .disabled_because(Some("The display uses it"));
            rows.row(used, |cells| {
                cells.text("display");
                cells.mono("low");
            });
        });
        ui.separator();
        let erase = ConfirmButton::new("erase", "Erase…", "Clears the device's memory");
        let _ = erase.question("Erase all recordings?").show(ui);
    });
}

#[test]
fn the_states_without_live_values() {
    picture("states", 420.0, |ui| {
        PartState::Empty("Levels show here while the card records.").show(ui);
        PartState::Waiting("Reaching audio0…").show(ui);
        PartState::Gone {
            text: "UMC202HD is not on this computer",
            back: "Plug it in: the panel goes on by itself.",
        }
        .show(ui);
        PartState::Unsupported("The device has no mute.").show(ui);
        kept(ui, true, |ui| {
            let level = Level {
                value: -30.0,
                peak: None,
                held: Some(-12.0),
            };
            ui.add(LevelBar::new(
                "Last recording",
                Some(level),
                -90.0..=0.0,
                "dBFS",
            ));
            ui.add(Reading::new("kept", Some("-30.0"), "dBFS"));
        });
        ui.add(LevelBar::new("Nothing measured", None, -90.0..=0.0, "dBFS").marks(&DBFS_MARKS));
        ui.add(Reading::new("none", None, "dBFS").widest("−120.0"));
        ui.add(Reading::new("high", Some("71.5"), "°C").tone(Tone::Crit));
    });
}
