//! ve_device (DEV-2, DEV-4): every control of a device panel in every state, and a device's panel as a card, as lines and as
//! a strip; the first of each can be tried.
//!
//! Run: `cargo run -p ve_demo -- --page device`

use egui::{ScrollArea, Ui};
use ve_device::gallery;

/// The page keeps nothing: the gallery holds what its first column is set to.
#[derive(Default)]
pub struct Page;

impl super::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        ScrollArea::both().show(ui, |ui| {
            gallery::states(ui);
            gallery::cards(ui);
            gallery::power(ui);
            gallery::meter(ui);
            gallery::lines(ui);
            gallery::strips(ui);
            gallery::board(ui);
        });
    }
}
