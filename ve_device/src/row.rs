//! A row of a name and its value.

use egui::{Align, Label, Layout, RichText, Ui, vec2};
use ve_theme::Tokens;

/// Width of the names in a panel's rows, points.
pub const NAME_WIDTH: f32 = 92.0;

/// A row of a fold: `name`, muted, in a column [`NAME_WIDTH`] wide, then what `value` draws, wrapped at the panel's
/// edge. `about` says what the value is, on hover of the name; a name too long for its column is cut.
pub fn row<R>(ui: &mut Ui, name: &str, about: &str, value: impl FnOnce(&mut Ui) -> R) -> R {
    let muted = Tokens::of_ui(ui).colors.text_muted;
    ui.horizontal_top(|ui| {
        let size = vec2(NAME_WIDTH, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(size);
            ui.add(Label::new(RichText::new(name).color(muted)).truncate())
                .on_hover_text(about);
        });
        ui.horizontal_wrapped(value).inner
    })
    .inner
}
