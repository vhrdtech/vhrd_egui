//! A tooltip on screen: the pointer rests on a button that is off.

use egui::{Ui, vec2};
use ve_theme::ActionButton;

use super::{Pointer, picture_with};

#[test]
fn a_button_that_is_off_says_why() {
    picture_with(
        "tooltip",
        vec2(420.0, 90.0),
        Pointer::Rests("Record"),
        |ui: &mut Ui| {
            // --8<-- [start:tooltip]
            let why = Some("No card is connected: plug one in to record");
            ui.add(ActionButton::new("Record", "Starts a recording").disabled_because(why));
            // --8<-- [end:tooltip]
        },
    );
}
