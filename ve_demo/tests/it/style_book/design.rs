//! What every panel shares: colours, type, buttons, menus, and the status lights of the timeline.

use egui::{Color32, RichText, Sense, Ui, vec2};
use ve_dash::{Status, StatusLight, Theme};
use ve_theme::menu::{Group, Header, NotFor, PANEL_WIDTH, Row, footer, menu_panel};
use ve_theme::props::Segmented;
use ve_theme::segments::{Segment, Segments};
use ve_theme::{ActionButton, Tokens, Tone, UiExt as _, typography};

use super::picture;

const WIDTH: f32 = 520.0;
/// A colour's sample, points.
const SWATCH: egui::Vec2 = vec2(44.0, 18.0);
/// Room for a sample's name, points.
const NAME: f32 = 110.0;

/// A colour, its name in the tokens and what it says.
fn swatch(ui: &mut Ui, color: Color32, name: &str, says: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(SWATCH, Sense::hover());
        let edge = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter()
            .rect(rect, 3.0, color, edge, egui::StrokeKind::Inside);
        ui.vertical(|ui| {
            ui.set_width(NAME);
            ui.monospace(name);
        });
        ui.label(says);
    });
}

#[test]
fn the_colours() {
    picture("colours", WIDTH, |ui| {
        let c = Tokens::of_ui(ui).colors;
        for (color, name, says) in [
            (c.text, "text", "what is read"),
            (c.text_muted, "text_muted", "names, units, hints"),
            (c.surface, "surface", "the ground of a panel"),
            (c.line, "line", "between parts"),
            (c.good, "good", "works, live"),
            (c.warn, "warn", "needs attention"),
            (c.crit, "crit", "failed, refused, away"),
            (
                c.status.info.solid,
                "status.info",
                "going on, nothing to do",
            ),
            (c.off, "off", "off, or nothing known"),
            (c.accent, "accent", "something to notice, the first series"),
            (c.primary, "primary", "the one prominent button"),
            (c.selection, "selection", "what is picked"),
        ] {
            swatch(ui, color, name, says);
        }
    });
}

#[test]
fn the_badges() {
    picture("badges", WIDTH, |ui| {
        ui.horizontal(|ui| {
            // --8<-- [start:badges]
            ui.badge("idle", Tone::Neutral, "Connected and not recording");
            ui.badge("live", Tone::Good, "Samples arrive");
            ui.badge("late", Tone::Warn, "Samples arrive 40 ms late");
            ui.badge("failed", Tone::Crit, "The card stopped sending samples");
            ui.badge("off", Tone::Off, "Nobody uses this input");
            // --8<-- [end:badges]
        });
    });
}

#[test]
fn the_type() {
    picture("type", WIDTH, |ui| {
        // --8<-- [start:type]
        ui.heading("Heading: the name of a page");
        ui.label(RichText::new("Title: a panel or a dialog").text_style(typography::title()));
        ui.label("Body: values and running text");
        ui.monospace("Monospace: 1024, PA5, 0x40");
        ui.label(RichText::new("Caption: units and hints").text_style(typography::caption()));
        // --8<-- [end:type]
    });
}

#[test]
fn the_numbers() {
    picture("numbers", WIDTH, |ui| {
        // --8<-- [start:numbers]
        use ve_device::{Number, Value, row};
        for (name, number) in [
            ("To the device", Number::amps(Some(0.069))),
            ("With a load", Number::amps(Some(1.39))),
            ("Back", Number::amps(Some(-0.2463))),
            ("Not known", Number::volts(None)),
        ] {
            row(ui, name, |ui| {
                ui.add(Value::new(name, "Measured at the plug", number))
            });
        }
        // --8<-- [end:numbers]
    });
}

#[test]
fn the_buttons() {
    picture("buttons", WIDTH, |ui| {
        ui.horizontal(|ui| {
            // --8<-- [start:buttons]
            ui.add(ActionButton::new("Start test", "Runs all steps on the bench").primary());
            ui.add(ActionButton::new(
                "Save setup",
                "Writes it into the project",
            ));
            ui.add(ActionButton::new(
                "Copy report",
                "Copies what the card can do as text",
            ));
            ui.add(ActionButton::new("Erase…", "Clears the device's memory").danger());
            let why = Some("The card records: stop first");
            ui.add(ActionButton::new("Test tone", "Plays 1 kHz").disabled_because(why));
            // --8<-- [end:buttons]
        });
    });
}

#[test]
fn the_segments() {
    picture("segments", WIDTH, |ui| {
        // --8<-- [start:segments]
        let rate = 48_000;
        let rates = [
            (44_100, Segment::text("44.1", "Record at 44.1 kHz")),
            (48_000, Segment::text("48", "Record at 48 kHz")),
            (
                96_000,
                Segment::text("96", "Record at 96 kHz")
                    .off_because(Some("The card stops at 48 kHz")),
            ),
        ];
        let _ = Segments::new("rate").choice(&rate, rates).show(ui);
        // --8<-- [end:segments]
    });
}

#[test]
fn the_menu() {
    picture("menu", PANEL_WIDTH + 40.0, |ui| {
        // --8<-- [start:menu]
        menu_panel(ui, PANEL_WIDTH, |ui| {
            Header::new("Temperature")
                .subtitle("series")
                .color(ui.tokens().colors.accent)
                .show(ui, |_| ());
            Group::new("Look").show(ui, |ui| {
                Row::new("Draw as").show(ui, |ui| {
                    let mut form = "line";
                    Segmented::new(&mut form)
                        .item("line", "Line", "Joins the samples")
                        .item("dots", "Dots", "One dot a sample")
                        .show(ui);
                });
            });
            NotFor::new("Not for a series:")
                .item("Channels", "A series has one")
                .item("Colour map", "Only a heat map has one")
                .show(ui);
            footer(
                ui,
                |ui| {
                    ui.add(ActionButton::new("Reset", "Back to how the source set it"));
                },
                |ui| {
                    ui.add(ActionButton::new(
                        "Remove lane…",
                        "The recording keeps its data",
                    ));
                },
            );
        });
        // --8<-- [end:menu]
    });
}

#[test]
fn the_lights() {
    picture("lights", WIDTH, |ui| {
        // --8<-- [start:lights]
        let theme = Theme::from_tokens(&Tokens::of_ui(ui));
        for (status, word) in [
            (Status::Good, "live"),
            (Status::Warn, "stale"),
            (Status::Crit, "failed"),
            (Status::Off, "no data yet"),
        ] {
            ui.add(StatusLight::new(status, word).theme(theme.clone()));
        }
        let computing = StatusLight::new(Status::Info, "computing, 60 %").share(Some(0.6));
        ui.add(computing.theme(theme));
        // --8<-- [end:lights]
    });
}
