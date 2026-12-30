//! Brand fonts: IBM Plex Sans and IBM Plex Mono, the vhrd_brand web faces (THM-3).
//!
//! Embedded so apps look the same everywhere without system fonts, and match the datasheets and web pages.
//! [`install_fonts`] puts Plex Sans first in the proportional family and Plex Mono first in the monospace
//! family; egui's built-in fonts stay as fallback for glyphs Plex lacks (box drawing).
//!
//! Emoji come from [`NOTO_EMOJI`], a subset of Noto Emoji (monochrome, OFL) that sits right after Plex, ahead
//! of egui's built-in emoji fonts, which lack newer emoji (🧪 draws as a box) or draw a different picture
//! (THM-14). The code points kept are listed in `ve_theme/fonts/emoji-glyphs.txt`; `just emoji-font`
//! regenerates the file.
//!
//! With the feature `phosphor`, the Phosphor regular icon font (MIT) is installed too: its own family
//! (`icons::ICON_FAMILY`) and a fallback after every text face, so a glyph also works inside a label (CHR-7).
//!
//! The faces are © IBM Corp., SIL Open Font License 1.1 (`ve_theme/fonts/LICENSE.txt`); the OFL permits
//! embedding, the fonts themselves remain under the OFL.

use egui::epaint::text::{FontData, FontInsert, FontPriority, InsertFontFamily};
use egui::{FontFamily, FontId, RichText};

/// IBM Plex Sans Regular, TTF bytes.
pub const PLEX_SANS: &[u8] = include_bytes!("../fonts/IBMPlexSans-Regular.ttf");
/// IBM Plex Mono Regular, TTF bytes.
pub const PLEX_MONO: &[u8] = include_bytes!("../fonts/IBMPlexMono-Regular.ttf");

/// Noto Emoji Regular (monochrome), subset to the code points of `fonts/emoji-glyphs.txt`, TTF bytes (35 KB).
pub const NOTO_EMOJI: &[u8] = include_bytes!("../fonts/NotoEmoji-subset.ttf");

/// IBM Plex Mono Bold, TTF bytes: the face of [`number_font`].
pub const PLEX_MONO_BOLD: &[u8] = include_bytes!("../fonts/IBMPlexMono-Bold.ttf");

/// IBM Plex Sans Bold, TTF bytes: the face of [`brand_font`].
pub const PLEX_SANS_BOLD: &[u8] = include_bytes!("../fonts/IBMPlexSans-Bold.ttf");

/// egui's name of its own monospace face.
const EGUI_MONO: &str = "Hack";
/// The name it has as a fallback of the proportional family; a font is added once by name.
const RAISED: &str = "egui mono behind text";

/// Name of the bold sans family [`install_fonts`] registers for wordmarks and titles.
pub const BRAND_FAMILY: &str = "ve-brand";

/// The wordmark font: IBM Plex Sans Bold at `size` (take the size from `Tokens::type_scale.brand`). Falls back
/// to the proportional face until [`install_fonts`] has taken effect (egui applies it at the start of the next
/// frame).
pub fn brand_font(ctx: &egui::Context, size: f32) -> FontId {
    let family = FontFamily::Name(BRAND_FAMILY.into());
    let bound = ctx.fonts(|f| f.definitions().families.contains_key(&family));
    FontId::new(
        size,
        if bound {
            family
        } else {
            FontFamily::Proportional
        },
    )
}

/// Name of the bold monospace family [`install_fonts`] registers for numbers.
pub const NUMBER_FAMILY: &str = "ve-number";

/// The font for live numbers: IBM Plex Mono Bold. Every digit has the same advance (tabular figures), so a
/// value ticking from `199` to `200` does not move its neighbours; bold makes the number the first thing
/// the eye finds. Falls back to the plain monospace face (still tabular) until [`install_fonts`] (or
/// [`crate::setup`]) has taken effect, which egui does at the start of the next frame.
pub fn number_font(ctx: &egui::Context, size: f32) -> FontId {
    let family = FontFamily::Name(NUMBER_FAMILY.into());
    let bound = ctx.fonts(|f| f.definitions().families.contains_key(&family));
    FontId::new(size, if bound { family } else { FontFamily::Monospace })
}

/// `text` in [`number_font`] at `size`; colour it with `.color(..)`.
///
/// ```ignore
/// ui.label(number_text(ui.ctx(), "1 234", 13.0).color(tokens.colors.text));
/// ```
pub fn number_text(ctx: &egui::Context, text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(number_font(ctx, size))
}

/// Install only the Phosphor icon font, for an app that keeps text faces of its own.
///
/// A family of its own ([`crate::icons::ICON_FAMILY`]) for `IconImage`, and a fallback after every text face so a
/// glyph of [`crate::icons::ph`] works inside a label; its code points are in the private use area, so it never
/// shadows a letter. [`install_fonts`] includes it; calling it again is harmless.
#[cfg(feature = "phosphor")]
pub fn install_icon_font(ctx: &egui::Context) {
    let fallback = [FontFamily::Proportional, FontFamily::Monospace]
        .into_iter()
        .map(|family| InsertFontFamily {
            family,
            priority: FontPriority::Lowest,
        });
    ctx.add_font(FontInsert::new(
        "Phosphor",
        FontData::from_static(crate::icons::PHOSPHOR),
        std::iter::once(InsertFontFamily {
            family: FontFamily::Name(crate::icons::ICON_FAMILY.into()),
            priority: FontPriority::Highest,
        })
        .chain(fallback)
        .collect(),
    ));
}

/// Install the brand fonts as the primary proportional and monospace faces.
///
/// [`crate::setup`] calls this; call it directly only when not using `setup`. Calling it again is harmless
/// (egui replaces fonts by name).
pub fn install_fonts(ctx: &egui::Context) {
    // Added first: each `Highest` goes to the front, so the Plex faces below end up ahead of the emoji, and
    // the emoji ahead of egui's own fonts. The subset holds no Latin letters, so it never shadows Plex.
    ctx.add_font(FontInsert::new(
        "Noto Emoji",
        FontData::from_static(NOTO_EMOJI),
        [
            FontFamily::Proportional,
            FontFamily::Monospace,
            FontFamily::Name(BRAND_FAMILY.into()),
            FontFamily::Name(NUMBER_FAMILY.into()),
        ]
        .into_iter()
        .map(|family| InsertFontFamily {
            family,
            priority: FontPriority::Highest,
        })
        .collect(),
    ));
    ctx.add_font(FontInsert::new(
        "IBM Plex Sans",
        FontData::from_static(PLEX_SANS),
        vec![InsertFontFamily {
            family: FontFamily::Proportional,
            priority: FontPriority::Highest,
        }],
    ));
    ctx.add_font(FontInsert::new(
        "IBM Plex Mono",
        FontData::from_static(PLEX_MONO),
        vec![InsertFontFamily {
            family: FontFamily::Monospace,
            priority: FontPriority::Highest,
        }],
    ));
    ctx.add_font(FontInsert::new(
        "IBM Plex Sans Bold",
        FontData::from_static(PLEX_SANS_BOLD),
        vec![InsertFontFamily {
            family: FontFamily::Name(BRAND_FAMILY.into()),
            priority: FontPriority::Highest,
        }],
    ));
    ctx.add_font(FontInsert::new(
        "IBM Plex Sans",
        FontData::from_static(PLEX_SANS),
        vec![InsertFontFamily {
            family: FontFamily::Name(BRAND_FAMILY.into()),
            priority: FontPriority::Lowest,
        }],
    ));
    // The last fallback of the proportional family is egui's monospace face: it alone has the raised minus of `10⁻⁶`.
    // From the start, so a chart needs no font of its own and its first frame has every letter.
    if let Some(mono) = egui::FontDefinitions::default().font_data.get(EGUI_MONO) {
        ctx.add_font(FontInsert::new(
            RAISED,
            FontData::clone(mono),
            vec![InsertFontFamily {
                family: FontFamily::Proportional,
                priority: FontPriority::Lowest,
            }],
        ));
    }
    #[cfg(feature = "phosphor")]
    install_icon_font(ctx);
    // The number family: Plex Mono Bold first, then the regular monospace stack for glyphs Bold lacks.
    let number = || FontFamily::Name(NUMBER_FAMILY.into());
    ctx.add_font(FontInsert::new(
        "IBM Plex Mono Bold",
        FontData::from_static(PLEX_MONO_BOLD),
        vec![InsertFontFamily {
            family: number(),
            priority: FontPriority::Highest,
        }],
    ));
    ctx.add_font(FontInsert::new(
        "IBM Plex Mono",
        FontData::from_static(PLEX_MONO),
        vec![InsertFontFamily {
            family: number(),
            priority: FontPriority::Lowest,
        }],
    ));
}
