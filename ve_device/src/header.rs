//! The line at the top of a device panel.

use egui::{Align, Layout, Ui};
use ve_theme::{Tokens, Tone, UiExt as _};

/// The line at the top of a device panel: the role as a badge, what the panel adds (label field, state badge, device
/// name), a muted word at the far right, a separator below.
pub struct PanelHeader<'a> {
    role: &'a str,
    about: &'a str,
    aside: Option<(&'a str, &'a str)>,
}

impl<'a> PanelHeader<'a> {
    /// A header for `role` (`audio0`), with what the role is on hover.
    pub fn new(role: &'a str, about: &'a str) -> Self {
        Self {
            role,
            about,
            aside: None,
        }
    }

    /// A muted word at the far right, such as the backend's name, with its tooltip.
    pub fn aside(mut self, text: &'a str, about: &'a str) -> Self {
        self.aside = Some((text, about));
        self
    }

    /// Draws the line; `add` fills it after the role.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let height = Tokens::of_ui(ui).chrome.text_field;
        let inner = ui
            .horizontal(|ui| {
                ui.set_min_height(height);
                ui.badge(self.role, Tone::Neutral, self.about);
                let inner = add(ui);
                if let Some((text, about)) = self.aside {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.muted_label(text).on_hover_text(about);
                    });
                }
                inner
            })
            .inner;
        ui.separator();
        inner
    }
}
