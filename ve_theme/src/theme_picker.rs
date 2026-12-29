//! The choice between the system's theme, light and dark, in words.

use egui::{ThemePreference, Ui};

/// A button each for the system's theme, light and dark, for the whole [`egui::Context`].
///
/// [`egui::global_theme_preference_buttons`] shows icons without a word.
pub fn theme_picker(ui: &mut Ui) {
    let system = match ui.input(|i| i.raw.system_theme) {
        Some(theme) => format!("The system is {} now", ThemePreference::from(theme).name()),
        None => "The system does not say which theme it has".to_owned(),
    };
    let choices = [
        (
            ThemePreference::System,
            "💻 System",
            format!("Follow the system. {system}"),
        ),
        (ThemePreference::Dark, "🌙 Dark", "Always dark".to_owned()),
        (ThemePreference::Light, "☀ Light", "Always light".to_owned()),
    ];
    let current = ui.ctx().options(|o| o.theme_preference);
    ui.horizontal(|ui| {
        for (theme, name, tip) in choices {
            let button = ui.selectable_label(current == theme, name);
            if button.on_hover_text(tip).clicked() {
                ui.ctx().set_theme(theme);
            }
        }
    });
}
