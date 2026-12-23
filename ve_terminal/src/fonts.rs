//! The terminal's font and the size of its cell (TERM-2).

use egui::{FontId, TextStyle, Ui, Vec2, vec2};

/// The font of the screen and the size of one cell in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Font {
    /// The monospace font of the style.
    pub(crate) id: FontId,
    /// One cell, on whole pixels.
    pub(crate) cell: Vec2,
}

impl Font {
    /// The style's monospace font.
    // TODO(TERM-2): bold and italic faces, and a CJK font of the system, loaded when a glyph first needs it.
    pub(crate) fn of(ui: &Ui) -> Self {
        let id = TextStyle::Monospace.resolve(ui.style());
        let pixels = ui.pixels_per_point();
        let whole = |points: f32| (points * pixels).round().max(1.0) / pixels;
        let cell = ui.fonts_mut(|fonts| vec2(fonts.glyph_width(&id, 'M'), fonts.row_height(&id)));
        Self {
            id,
            cell: vec2(whole(cell.x), whole(cell.y)),
        }
    }
}
