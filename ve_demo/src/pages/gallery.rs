//! The ve_theme gallery's sheets, each a page of its own: every egui widget and `UiExt` helper dark and light,
//! the property-panel widgets (THM-17), the icons (CHR-7), the side panel (CHR-6), the settings panel (CHR-10)
//! and the top bar (CHR-8). The tool for tuning tokens (THM-5).
//!
//! Run: `cargo run -p ve_demo -- --page widgets` (or `props`, `icons`, `side-panel`, `settings`, `top-bar`)

use ve_theme::gallery::{Gallery, PanelGallery, PropsGallery, SettingsGallery};
use ve_theme::icons::gallery::IconsGallery;
use ve_theme::topbar::TopBarGallery;

/// Every egui widget and `UiExt` helper, dark and light side by side.
#[derive(Default)]
pub struct Widgets(Gallery);

impl super::Page for Widgets {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.side_by_side(ui));
    }
}

/// The property-panel widgets: pane, sub-pane, group, property rows, number and axis fields, list.
#[derive(Default)]
pub struct Props(PropsGallery);

impl super::Page for Props {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.side_by_side(ui));
    }
}

/// The Phosphor and SVG icons with their colour slots.
#[derive(Default)]
pub struct Icons(IconsGallery);

impl super::Page for Icons {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.side_by_side(ui));
    }
}

/// The side panel and its rail: filter, fold, resize, dock, float, hide, reveal.
#[derive(Default)]
pub struct SidePanel(PanelGallery);

impl super::Page for SidePanel {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let theme = ui.ctx().theme();
        let height = ui.available_height();
        self.0.themed(ui, theme, height);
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

/// The top bar with its settings and its collapse ladder at several widths.
#[derive(Default)]
pub struct TopBar(TopBarGallery);

impl super::Page for TopBar {
    fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.0.ui(ui));
    }
}
