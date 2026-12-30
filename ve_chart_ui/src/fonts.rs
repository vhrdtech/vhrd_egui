//! The glyph that a power of ten needs and a text face can lack: the raised minus of `10⁻⁶`.

use egui::epaint::text::{FontData, FontInsert, FontPriority, InsertFontFamily};
use egui::{Context, FontFamily, FontId};

/// egui's name of its own monospace font, which has that glyph.
const EGUI_MONO: &str = "Hack";
/// Any size: a font has a letter in all of them.
const SIZE: f32 = 12.0;
/// The name it is added under.
const RAISED: &str = "ve-raised-minus";

/// Gives the proportional family of `ctx` egui's own monospace font as its last fallback where it lacks the raised minus,
/// once. `ve_theme::setup` has done so already; for an app without it the font holds from the next pass on, so this one is
/// drawn again.
pub(crate) fn add_raised_minus(ctx: &Context) {
    if ctx.fonts_mut(|fonts| fonts.has_glyph(&FontId::proportional(SIZE), '⁻')) {
        return;
    }
    let font = ctx.fonts(|fonts| {
        let fonts = &fonts.definitions().font_data;
        let is_added = fonts.contains_key(RAISED);
        fonts
            .get(EGUI_MONO)
            .filter(|_| !is_added)
            .map(|font| FontData::clone(font))
    });
    if let Some(font) = font {
        let last = InsertFontFamily {
            family: FontFamily::Proportional,
            priority: FontPriority::Lowest,
        };
        ctx.add_font(FontInsert::new(RAISED, font, vec![last]));
        ctx.request_discard("ve_chart_ui: the font with the raised minus was added");
    }
}
