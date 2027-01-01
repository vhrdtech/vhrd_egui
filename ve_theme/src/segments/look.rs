//! The colours and fonts of a [`Segments`](super::Segments) control, from the tokens or a caller's own theme.

use egui::{Color32, FontFamily, FontId};

use crate::Tokens;

/// How strong the wash of a lit part is over its ground in dark and in light.
const WASH: (f32, f32) = (0.15, 0.11);

/// How far the ink of what is on but held back goes toward its ground.
const HELD_BACK: f32 = 0.35;

/// How far the ink of what is on and off at once goes toward its ground.
const ON_OFF: f32 = 0.3;

/// The colours and fonts of a control; [`SegmentLook::of`] takes them from the tokens, a view with a theme of its
/// own fills them itself.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentLook {
    /// The ground of a control on its own; a control in a bar has none.
    pub well: Color32,
    /// The ground under the pointer.
    pub hover: Color32,
    /// The ground of a segment that is held down, or of one whose list is open.
    pub press: Color32,
    /// The short line between two segments of a section, and every line of a control in a bar.
    pub line: Color32,
    /// The outline and the full-height lines between sections of a control on its own; the hatch.
    pub edge: Color32,
    /// The ink of what is hovered or held down.
    pub ink: Color32,
    /// The ink of an action, a menu and a value at rest.
    pub ink_act: Color32,
    /// The ink of a choice and a toggle that are not on.
    pub ink_rest: Color32,
    /// The ink of what is off.
    pub ink_off: Color32,
    /// The ground of what is on: turned round, as light as the ink on a dark ground.
    pub on: Color32,
    /// The ink on that ground.
    pub ink_on: Color32,
    /// The ring of the keyboard focus: neutral.
    pub focus: Color32,
    /// The family of the texts.
    pub text: FontFamily,
    /// The family of a value's digits.
    pub digits: FontFamily,
}

impl SegmentLook {
    /// The look of `t`, for a dark ground when `dark`.
    pub fn of(t: &Tokens, dark: bool) -> Self {
        let c = &t.colors;
        let (on, ink_on) = t.turned();
        Self {
            well: if dark { c.surface } else { c.surface_raised },
            hover: c.hover,
            press: c.line_strong,
            line: c.line,
            edge: c.line_strong,
            ink: c.text,
            ink_act: c.text.lerp_to_gamma(c.text_muted, 0.4),
            ink_rest: c.text_muted,
            ink_off: c.text_muted.gamma_multiply(0.7),
            on,
            ink_on,
            focus: c.focus,
            text: t.type_scale.body.font_id().family,
            digits: t.type_scale.monospace.font_id().family,
        }
    }

    /// The look for `ui`: its theme's tokens.
    pub fn of_ui(ui: &egui::Ui) -> Self {
        Self::of(&Tokens::of_ui(ui), ui.visuals().dark_mode)
    }

    /// The ink of what is on, muted where something else holds it back; it stays legible on [`Self::on`].
    pub(crate) fn on_ink(&self, held_back: bool) -> Color32 {
        if held_back {
            self.ink_on.lerp_to_gamma(self.on, HELD_BACK)
        } else {
            self.ink_on
        }
    }

    /// The ink of what is on and off at once: faint, and legible on the ground it keeps, [`Self::press`].
    pub(crate) fn on_ink_off(&self) -> Color32 {
        self.ink.lerp_to_gamma(self.press, ON_OFF)
    }

    /// The font of a text of `size` points.
    pub(crate) fn text_font(&self, size: f32) -> FontId {
        FontId::new(size, self.text.clone())
    }

    /// The font of digits of `size` points.
    pub(crate) fn digit_font(&self, size: f32) -> FontId {
        FontId::new(size, self.digits.clone())
    }
}

/// The tint of `color` under what is lit, on a dark ground when `dark`.
pub(crate) fn wash(color: Color32, dark: bool) -> Color32 {
    color.gamma_multiply(if dark { WASH.0 } else { WASH.1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{AA_TEXT, contrast};

    #[test]
    fn what_is_on_is_legible_and_far_from_what_is_off() {
        for (theme, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false)] {
            let look = SegmentLook::of(&Tokens::of(&egui::Context::default(), theme), dark);
            assert!(contrast(look.ink_on, look.on) >= AA_TEXT, "{theme:?}");
            assert!(
                contrast(look.on_ink(true), look.on) >= AA_TEXT,
                "{theme:?}: held back"
            );
            assert!(
                contrast(look.on, look.well) >= AA_TEXT,
                "{theme:?}: against its neighbours"
            );
        }
    }
}
