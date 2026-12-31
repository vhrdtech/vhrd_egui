//! The choice between the system's theme, light and dark, in words.

use egui::{ThemePreference, Ui};

use crate::props::Segmented;

/// A button each for the system's theme, light and dark, for the whole [`egui::Context`].
///
/// [`egui::global_theme_preference_buttons`] shows icons without a word.
pub fn theme_picker(ui: &mut Ui) {
    let system = match ui.input(|i| i.raw.system_theme) {
        Some(theme) => format!("The system is {} now", ThemePreference::from(theme).name()),
        None => "The system does not say which theme it has".to_owned(),
    };
    let mut picked = ui.ctx().options(|o| o.theme_preference);
    let control = Segmented::new(&mut picked)
        .id_salt("theme_picker")
        .item(
            ThemePreference::System,
            "💻 System",
            format!("Follow the system. {system}"),
        )
        .item(ThemePreference::Dark, "🌙 Dark", "Always dark")
        .item(ThemePreference::Light, "☀ Light", "Always light");
    if control.show(ui).changed() {
        ui.ctx().set_theme(picked);
    }
}
