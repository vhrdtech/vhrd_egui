//! The parts of a device panel.

use egui::vec2;
use ve_device::gallery;
use ve_device::{State, WireSwitch};
use ve_theme::ConfirmButton;

use super::{Pointer, picture, picture_with};

#[test]
fn the_states() {
    // the gallery's width and the margins
    picture("states", gallery::STATES_SIZE.x + 24.0, gallery::states);
}

#[test]
fn a_switch_that_waits() {
    picture("switch", 160.0, |ui| {
        let (reported, asked) = (Some(false), Some(true));
        // --8<-- [start:switch]
        let state = match (reported, asked) {
            (_, Some(on)) => State::switching(on),
            (None, None) => State::unread("Not read from the dongle yet."),
            _ => State::Ready,
        };
        let vbus = WireSwitch::new("Plug VBUS", "Power to the device", reported)
            .state(state)
            .show(ui);
        if let Some(_on) = vbus.wanted {
            // send the request; `reported` changes when the device has answered
        }
        // --8<-- [end:switch]
    });
}

#[test]
fn the_action_that_asks() {
    let size = vec2(520.0, 54.0);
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
