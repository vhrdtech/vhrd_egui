//! The parts of a device panel, whole and one by one.

use egui::{Ui, vec2};
use ve_device::{
    ChannelTable, Column, Fold, HardwareState, HardwareSwitch, Level, LevelBar, Notice,
    NoticeAction, PanelHeader, PartState, Reading, SetBy, SettingRow, TableRow, kept, row,
};
use ve_theme::{ActionButton, ConfirmButton, Tone, UiExt as _};

use super::{Pointer, picture, picture_with};

/// The width of a side panel in the pictures.
const PANEL: f32 = 520.0;
/// The scale under a sound card's level bars, dBFS.
const MARKS: [f32; 6] = [-90.0, -72.0, -54.0, -36.0, -18.0, 0.0];
/// The level every picture shows.
const LEVEL: Level = Level {
    value: -21.0,
    peak: Some(-9.0),
    held: Some(-4.2),
};

fn header(ui: &mut Ui) {
    // --8<-- [start:header]
    PanelHeader::new("audio0", "The role this card plays in the project")
        .aside("USB", "How the card is connected")
        .show(ui, |ui| {
            ui.badge("idle", Tone::Neutral, "Connected and not recording");
            ui.label("Example card");
        });
    // --8<-- [end:header]
}

fn notice(ui: &mut Ui) {
    // --8<-- [start:notice]
    let set = NoticeAction::new("Set to 0 dB", "Sets the system's gain to 0 dB");
    let notice = Notice::new(Tone::Warn, "The system amplifies the input by 12 dB.")
        .tag("gain")
        .advice("Turn the card's own knob up instead.")
        .action(set);
    if notice.show(ui).clicked {
        // send the request to the card
    }
    // --8<-- [end:notice]
}

fn levels(ui: &mut Ui) {
    // --8<-- [start:level]
    ui.add(
        LevelBar::new("Input 1", Some(LEVEL), -90.0..=0.0, "dBFS")
            .limit(-1.0)
            .marks(&MARKS),
    );
    row(ui, "Peak", "The loudest sample of the last second", |ui| {
        ui.add(Reading::new("peak", Some("-9.0"), "dBFS").widest("−120.0"));
    });
    // --8<-- [end:level]
}

fn power(ui: &mut Ui, state: &HardwareState) {
    // --8<-- [start:switch]
    let about = "48 V on the input, for microphones that need it";
    let power = HardwareSwitch::new("Phantom power", about, state).show(ui);
    if let Some(_on) = power.wanted {
        // send the request, then pass `HardwareState::Waiting` until the card answers
    }
    // --8<-- [end:switch]
}

fn settings(ui: &mut Ui) {
    // --8<-- [start:setting]
    let by = SetBy::Other {
        who: "this project",
        default: "10 ms",
    };
    let period = SettingRow::new("Period", "How often samples arrive", by);
    let period = period.show(ui, |ui| ui.label("20 ms"));
    if period.reset {
        // go back to the default
    }
    // --8<-- [end:setting]
}

fn table(ui: &mut Ui) {
    // --8<-- [start:table]
    let columns = [
        Column::new("Pin", "The name printed on the board"),
        Column::new("Use", "What the pin does now"),
        Column::new("Level", "What was read last"),
    ];
    ChannelTable::new("pins", &columns).show(ui, |rows| {
        let clock = TableRow::new("PA5").pick("Use this pin").selected(true);
        rows.row(clock, |cells| {
            cells.text("clock");
            cells.mono("high");
        });
        let taken = TableRow::new("PA7")
            .pick("Use this pin")
            .disabled_because(Some("The display uses it"));
        rows.row(taken, |cells| {
            cells.text("display");
            cells.mono("low");
        });
    });
    // --8<-- [end:table]
}

#[test]
fn the_whole_panel() {
    picture("panel", PANEL, |ui| {
        header(ui);
        Fold::new("notices", "Notices (1)", "What the card needs from you")
            .summary("the gain adds noise")
            .show(ui, notice);
        Fold::new("live", "Recording", "What the card records now")
            .summary("48 kHz, 24 bit, 2 channels")
            .actions(|ui| {
                ui.add(ActionButton::new("Record", "Starts a recording"));
            })
            .show(ui, levels);
        Fold::new("inputs", "Inputs", "The card's inputs and their power")
            .summary("1 input")
            .show(ui, |ui| power(ui, &HardwareState::Known(false)));
        Fold::new("settings", "Settings", "How the card is set")
            .summary("20 ms")
            .show(ui, settings);
        Fold::new("versions", "Versions", "The card's hardware and firmware")
            .summary("firmware 1.4")
            .default_open(false)
            .show(ui, |_| ());
    });
}

#[test]
fn the_header() {
    picture("header", PANEL, header);
}

#[test]
fn the_folds() {
    picture("fold", PANEL, |ui| {
        // --8<-- [start:fold]
        Fold::new("recording", "Recording", "What the card records now")
            .badge("live", Tone::Good, "Samples arrive")
            .summary("48 kHz, 24 bit, 2 channels")
            .actions(|ui| {
                ui.add(ActionButton::new("Stop", "Ends the recording"));
            })
            .show(ui, |ui| {
                row(
                    ui,
                    "Clock",
                    "The card's clock against the computer's",
                    |ui| {
                        ui.add(Reading::new("clock", Some("+12.4"), "ppm").widest("−120.0"));
                    },
                );
            });
        Fold::new("settings", "Settings", "How the card is set")
            .summary("48 kHz")
            .closed_because(Some("Closed while the card records"))
            .show(ui, |_| ());
        // --8<-- [end:fold]
    });
}

#[test]
fn the_rows() {
    picture("rows", PANEL, levels);
}

#[test]
fn the_notice() {
    picture("notice", PANEL, |ui| {
        notice(ui);
        Notice::new(Tone::Crit, "The card stopped sending samples.").show(ui);
    });
}

#[test]
fn the_switch() {
    picture("switch", PANEL, |ui| power(ui, &HardwareState::Known(true)));
}

#[test]
fn the_action_that_asks() {
    let size = vec2(PANEL, 54.0);
    picture_with("confirm", size, Pointer::Clicked("Erase…"), |ui| {
        // --8<-- [start:confirm]
        let erase = ConfirmButton::new("erase", "Erase…", "Clears the device's memory")
            .question("Erase all recordings on the device?")
            .confirm("Erase", "They cannot be brought back");
        if ui.horizontal(|ui| erase.show(ui)).inner.confirmed {
            // send the request to the device
        }
        // --8<-- [end:confirm]
    });
}

#[test]
fn the_settings() {
    picture("settings", PANEL, |ui| {
        settings(ui);
        let _ = SettingRow::new("Rate", "Samples a second", SetBy::Default)
            .problem(Some("The card does not take 44.1 kHz"))
            .show(ui, |ui| ui.label("44.1 kHz"));
        let _ = SettingRow::new("Channels", "How many are recorded", SetBy::Default)
            .disabled_because(Some("Fixed while the card records: stop first"))
            .show(ui, |ui| ui.label("2"));
    });
}

#[test]
fn the_table() {
    picture("table", PANEL, table);
}

#[test]
fn the_states() {
    picture("states", PANEL, |ui| {
        // --8<-- [start:states]
        PartState::Empty("Levels show here while the card records.").show(ui);
        PartState::Waiting("Reaching audio0…").show(ui);
        PartState::Gone {
            text: "The card is not on this computer",
            back: "Plug it in: the panel goes on by itself.",
        }
        .show(ui);
        PartState::Unsupported("The device has no mute.").show(ui);
        // --8<-- [end:states]
    });
}

#[test]
fn the_last_values() {
    picture("kept", PANEL, |ui| {
        // --8<-- [start:kept]
        let is_away = true;
        kept(ui, is_away, |ui| {
            row(ui, "Peak", "The loudest sample of the last second", |ui| {
                ui.add(Reading::new("kept", Some("-9.0"), "dBFS").widest("−120.0"));
            });
        });
        // --8<-- [end:kept]
        row(
            ui,
            "Clock",
            "The card's clock against the computer's",
            |ui| {
                ui.add(Reading::new("none", None, "ppm").widest("−120.0"));
            },
        );
    });
}
