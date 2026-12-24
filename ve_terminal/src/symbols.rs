//! The symbols of prompts and file lists, which programs print from the private use area, and the emoji and signs that
//! the app's fonts lack (TERM-9).
//!
//! The bundled fonts have a family of its own: an app's icon font gives the same code points other pictures, so the
//! monospace family cannot be asked for them.

use egui::{Context, FontFamily, FontId, Ui};

/// The name of the family of the bundled fonts in egui.
const FAMILY: &str = "ve-terminal-symbols";

/// The bundled fonts, without hints, by their names in egui; the first that has a symbol draws it. Their licenses lie
/// beside them.
#[cfg(feature = "symbols")]
const FONTS: [(&str, &[u8]); 3] = [
    // Symbols Nerd Font Mono 3.5.1, MIT.
    (
        "ve-terminal-nerd",
        include_bytes!("../fonts/SymbolsNerdFontMono.ttf"),
    ),
    // Noto Sans Symbols 2, OFL. Without U+25FB: egui takes every glyph of the font that has it for a missing one.
    (
        "ve-terminal-signs",
        include_bytes!("../fonts/NotoSansSymbols2-subset.ttf"),
    ),
    // Noto Emoji in one colour, OFL.
    (
        "ve-terminal-emoji",
        include_bytes!("../fonts/NotoEmoji.ttf"),
    ),
];

/// Whether the crate has the fonts.
pub(crate) const IS_BUNDLED: bool = cfg!(feature = "symbols");

/// Whether `symbol` has no meaning in Unicode, only in the font of whoever prints it.
pub(crate) fn is_private(symbol: char) -> bool {
    matches!(symbol, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFD}')
}

/// Whether `symbol` is a separator of a powerline prompt: it fills its cell, so that it joins the ground beside it.
pub(crate) fn is_separator(symbol: char) -> bool {
    matches!(symbol, '\u{E0B0}'..='\u{E0D7}')
}

/// Whether `symbol` is a separator that carries on the ground beside it, not only an outline.
pub(crate) fn is_filled_separator(symbol: char) -> bool {
    match symbol {
        '\u{E0B0}'..='\u{E0BF}' => u32::from(symbol).is_multiple_of(2),
        '\u{E0C1}' | '\u{E0C3}' | '\u{E0CD}' => false,
        _ => is_separator(symbol),
    }
}

/// The font of the symbols at `size`.
pub(crate) fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY.into()))
}

/// Whether the symbols can be laid out in `ctx`: egui panics on a family it does not know.
pub(crate) fn is_installed(ctx: &Context) -> bool {
    let family = FontFamily::Name(FAMILY.into());
    ctx.fonts(|fonts| fonts.definitions().families.contains_key(&family))
}

/// Whether one of the installed fonts has `symbol`.
pub(crate) fn has(ui: &Ui, symbol: char) -> bool {
    ui.fonts_mut(|fonts| fonts.has_glyph(&font(1.0), symbol))
}

/// Adds the symbols to `ctx` and asks for the frame that draws with them.
#[cfg(feature = "symbols")]
pub(crate) fn install(ctx: &Context) {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};

    for (name, bytes) in FONTS {
        let family = InsertFontFamily {
            family: FontFamily::Name(FAMILY.into()),
            priority: FontPriority::Lowest,
        };
        let data = egui::FontData::from_static(bytes);
        ctx.add_font(FontInsert::new(name, data, vec![family]));
    }
    // egui adds them at the start of a frame and asks for none itself.
    ctx.request_repaint();
}

/// There is no font to add.
#[cfg(not(feature = "symbols"))]
pub(crate) fn install(_ctx: &Context) {}
