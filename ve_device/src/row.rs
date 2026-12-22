//! A name and what stands beside it.

use egui::{Align2, Sense, Ui, vec2};

use crate::look::{Font, Look};

/// The room of the name in a [`row`], points.
pub const NAME_WIDTH: f32 = 92.0;

/// The name of a value or a control, and that beside it; the names of a section share one width.
pub fn row<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    row_with(ui, name, NAME_WIDTH, add)
}

/// As [`row`] with another width for the names, where a line needs the room for more than one control. Every row of
/// the section takes the same.
pub fn row_with<R>(ui: &mut Ui, name: &str, name_width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let look = Look::of(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(name_width, 24.0), Sense::hover());
        let ink = look.soft();
        let drawn = look.text_within(ui, rect, Align2::LEFT_CENTER, name, (Font::Label, ink));
        if drawn.width() >= rect.width() - 1.0 {
            response.on_hover_text(name);
        }
        add(ui)
    })
    .inner
}
