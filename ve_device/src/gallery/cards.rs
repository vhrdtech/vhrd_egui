//! One small panel in every state of its connection.

use egui::{Rect, Ui, UiBuilder, Vec2, vec2};

use crate::{
    Kind, Number, PanelButton, PanelCard, Section, State, TextEntry, Value, WordSwitch, row, sign,
};
use ve_theme::Tokens;

/// The size of [`cards`], points.
pub const CARDS_SIZE: Vec2 = vec2(2.0 * CARD.x + 3.0 * GAP, 2.0 * CARD.y + 3.0 * GAP);
/// The room of one card.
const CARD: Vec2 = vec2(402.0, 208.0);
/// Between the cards.
const GAP: f32 = 20.0;

/// How the dongle of a card is.
#[derive(Clone, Copy, PartialEq)]
enum Case {
    Live,
    Refused,
    Reading,
    Gone,
}

/// Draws one small panel four times: live, after a refusal, before the first answer, and with its dongle away.
pub fn cards(ui: &mut Ui) {
    let from = ui.cursor().min + vec2(GAP, GAP);
    for (index, case) in [Case::Live, Case::Refused, Case::Reading, Case::Gone]
        .into_iter()
        .enumerate()
    {
        let step = vec2((index % 2) as f32, (index / 2) as f32) * (CARD + vec2(GAP, GAP));
        let place = Rect::from_min_size(from + step, CARD);
        let builder = UiBuilder::new().max_rect(place).id_salt(("card", index));
        ui.scope_builder(builder, |ui| card(ui, case));
    }
    ui.allocate_space(CARDS_SIZE);
}

fn card(ui: &mut Ui, case: Case) {
    let state = match case {
        Case::Live | Case::Refused => State::Ready,
        Case::Reading => State::unread("Not read from the dongle yet."),
        Case::Gone => State::gone("The dongle is not on USB."),
    };
    let kinds = Kind::Current.color(&Tokens::of(ui.ctx(), ui.theme()));
    let card = PanelCard::new("board", "Portwright rev B")
        .mark(kinds)
        .action(
            sign::FIND,
            "Find it on the bench",
            "Both lights blink for 5 s.",
        )
        .action(sign::GEAR, "Device", "Opens the Device panel.");
    let card = match case {
        Case::Live => card.not_here("SBU as USB", "Only the Plus hub has a port wired to SBU."),
        Case::Refused => card.warning("Refused.", "The header has no VIO."),
        Case::Reading => card
            .state(State::busy("reading").at(0.3))
            .note("Reads the state of every part."),
        Case::Gone => card
            .state(State::trouble("gone 8 s", "The dongle left USB."))
            .trouble("Not on USB since 8 s.", "The last values stay, greyed."),
    };
    card.show(ui, |ui| {
        Section::new(sign::PINS, "Header").show(ui, |ui| {
            row(ui, "level", |ui| {
                let volts = Number::volts(Some(3.301));
                ui.add(
                    Value::new("VIO", "The level of the header's signals.", volts)
                        .state(state.clone()),
                );
            });
            row(ui, "pull-ups", |ui| {
                let about = "4.7 kΩ to VIO on both lines.";
                let switch = match case {
                    Case::Refused => State::refused("The header has no VIO."),
                    _ => state.clone(),
                };
                let _ = WordSwitch::new("Pull-ups", about, Some(true))
                    .state(switch)
                    .show(ui);
            });
        });
        let update = PanelButton::new("Update", "Writes the newer firmware.").state(state.clone());
        Section::new(sign::CHIP, "Device")
            .fact("firmware 1.4.2")
            .show_with(
                ui,
                |ui| ui.add(update),
                |ui| {
                    row(ui, "name", |ui| {
                        let _ = TextEntry::new("Name", "Kept in the dongle.", "board")
                            .state(state.clone())
                            .show(ui);
                    });
                },
            );
    });
}
