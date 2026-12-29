//! ve_i18n (I18N-1): switch the language between English and the pseudo-language, the unit symbols, a plural
//! message with its count, the app's term in a shared message.
//!
//! Run: `cargo run -p ve_demo -- --page i18n`

use ve_i18n::{LanguageIdentifier, UnitSymbols, t};
use ve_theme::UiExt as _;
use ve_theme::props::Segmented;

/// The page's own state: the count the plural message is formatted with.
pub struct Page {
    count: u32,
}

impl Default for Page {
    fn default() -> Self {
        Self { count: 3 }
    }
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.muted_label(t!("i18n-intro"));
        ui.add_space(8.0);
        egui::Grid::new("i18n").num_columns(2).show(ui, |ui| {
            language(ui);
            ui.end_row();
            units(ui);
            ui.end_row();
            let name = ui
                .label(t!("i18n-count"))
                .on_hover_text(t!("i18n-count.tooltip"));
            ui.add(egui::Slider::new(&mut self.count, 0..=25))
                .labelled_by(name.id);
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.label(t!("i18n-hidden-n", n = self.count));
        ui.label(t!("i18n-quit"));
        ui.label(t!("i18n-close"));
        ui.label(t!("i18n-generation", generation = ve_i18n::generation()))
            .on_hover_text(t!("i18n-generation.tooltip"));
    }
}

/// The shipped languages and the pseudo-language, each named in itself.
fn language(ui: &mut egui::Ui) {
    ui.label(t!("i18n-language"))
        .on_hover_text(t!("i18n-language.tooltip"));
    let mut lang = ve_i18n::language();
    let mut choice = Segmented::new(&mut lang).id_salt("i18n-language");
    for l in ve_i18n::languages() {
        let tip = t!("i18n-tag.tooltip", tag = l.to_string());
        choice = choice.item(l.clone(), ve_i18n::language_name(&l), tip);
    }
    let pseudo: LanguageIdentifier = ve_i18n::pseudo();
    choice = choice.item(
        pseudo.clone(),
        ve_i18n::language_name(&pseudo),
        t!("i18n-pseudo.tooltip"),
    );
    if choice.show(ui).changed() {
        ve_i18n::set_language(lang);
    }
}

fn units(ui: &mut egui::Ui) {
    ui.label(t!("i18n-units"))
        .on_hover_text(t!("i18n-units.tooltip"));
    let mut units = ve_i18n::unit_symbols();
    let changed = Segmented::new(&mut units)
        .id_salt("i18n-units")
        .item(
            UnitSymbols::Language,
            t!("i18n-units-language"),
            t!("i18n-units-language.tooltip"),
        )
        .item(
            UnitSymbols::Latin,
            t!("i18n-units-latin"),
            t!("i18n-units-latin.tooltip"),
        )
        .show(ui)
        .changed();
    if changed {
        ve_i18n::set_unit_symbols(units);
    }
}
