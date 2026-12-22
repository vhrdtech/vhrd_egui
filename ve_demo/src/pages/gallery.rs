//! The ve_theme gallery's sheets, each a page of its own: every egui widget and `UiExt` helper in the window's theme
//! (the command palette is the top bar's own, CHR-22), the property-panel widgets (THM-17), the icons (CHR-7), the settings panel
//! (CHR-10) and the top bar (CHR-8). The tool for tuning tokens (THM-5). The side panel (CHR-6) is the window's own
//! two panels.
//!
//! Run: `cargo run -p ve_demo -- --page widgets` (or `props`, `segments`, `transport`, `icons`, `settings`, `top-bar`)

use ve_theme::UiExt as _;
use ve_theme::gallery::{Gallery, PropsGallery, SettingsGallery};
use ve_theme::icons::gallery::IconsGallery;
use ve_theme::segments::gallery::SegmentsGallery;
use ve_theme::topbar::{TopBarSettings, settings_choices};
use ve_theme::transport::gallery::TransportGallery;

/// Every egui widget and `UiExt` helper.
#[derive(Default)]
pub struct Widgets(Gallery);

impl super::Page for Widgets {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.ui(ui));
    }
}

/// The property-panel widgets: pane, sub-pane, group, property rows, number and axis fields, list.
#[derive(Default)]
pub struct Props(PropsGallery);

impl super::Page for Props {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.ui(ui));
    }
}

/// The segmented control: every kind of section, the sizes, a bar, too little room.
#[derive(Default)]
pub struct Segments(SegmentsGallery);

impl super::Page for Segments {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.ui(ui));
    }
}

/// The transport on a simulated session, then every state.
#[derive(Default)]
pub struct Transport(TransportGallery);

impl super::Page for Transport {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.ui(ui));
    }
}

/// The Phosphor and SVG icons with their colour slots.
#[derive(Default)]
pub struct Icons(IconsGallery);

impl super::Page for Icons {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.0.settings(ui);
        egui::ScrollArea::vertical().show(ui, |ui| self.0.ui(ui));
    }
}

/// The settings panel: categories, search, reset with undo, problems.
#[derive(Default)]
pub struct Settings(SettingsGallery);

impl super::Page for Settings {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let theme = ui.ctx().theme();
        self.0.themed(ui, theme);
    }
}

/// The top bar's settings, which change this window's own bar; narrow the window to see its collapse ladder.
#[derive(Default)]
pub struct TopBar {
    /// The settings as the page shows and changes them.
    settings: TopBarSettings,
    /// The shell's settings as last read: a difference is a change made on the page.
    seen: TopBarSettings,
}

impl super::Page for TopBar {
    fn top(&mut self, settings: &mut TopBarSettings) {
        if self.settings == self.seen {
            self.settings = *settings;
        } else {
            *settings = self.settings;
        }
        self.seen = self.settings;
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.muted_label(
                "These choices change this window's top bar; narrow the window to see it fold",
            );
            settings_choices(ui, &mut self.settings);
        });
    }
}
