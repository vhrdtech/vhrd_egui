//! What every view shares: sizes, kind colours, the linked hover, the buffer and what a view returns.

use egui::{Color32, Context, FontId, Id, Response, Ui, Vec2};
use ve_theme::Tokens;

use crate::layout::{Kind, Layout};

/// Smallest [`BitStyle::scale`].
pub const SCALE_MIN: f32 = 0.5;
/// Largest [`BitStyle::scale`].
pub const SCALE_MAX: f32 = 4.0;

/// Sizes of the views, points at scale 1, and the scale they are drawn at.
///
/// The defaults suit the theme's 12.5-point monospace. `scale` grows cells, gaps and the views' text (the table's
/// too) apart from the app's own zoom, so the bits can be large while the rest of the app stays as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct BitStyle {
    /// How large the views are drawn: 1 the defaults, from [`SCALE_MIN`] to [`SCALE_MAX`].
    pub scale: f32,
    /// One bit's cell.
    pub cell: Vec2,
    /// The hex line under a byte of the strip.
    pub hex_height: f32,
    /// Between two bytes.
    pub byte_gap: f32,
    /// Between two rows.
    pub row_gap: f32,
    /// The bit numbers above a register's cells.
    pub number_height: f32,
    /// The bit numbers' font, points.
    pub number_font_pt: f32,
    /// The field names under a register's cells, written across.
    pub name_height: f32,
    /// The most the names may take when a field is too narrow for its name and it is written upwards.
    pub name_height_max: f32,
    /// How much of a kind's colour tints its cells: 0 none, 1 all.
    pub tint: f32,
    /// The tint of the highlighted field's cells.
    pub tint_highlight: f32,
}

impl Default for BitStyle {
    fn default() -> Self {
        Self {
            scale: 1.0,
            cell: Vec2::new(11.0, 18.0),
            hex_height: 16.0,
            byte_gap: 5.0,
            row_gap: 8.0,
            number_height: 13.0,
            number_font_pt: 8.0,
            name_height: 18.0,
            name_height_max: 72.0,
            tint: 0.22,
            tint_highlight: 0.5,
        }
    }
}

impl BitStyle {
    /// This style drawn at `scale`.
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// The scale within [`SCALE_MIN`] and [`SCALE_MAX`]; 1 when it is no number (a hand-edited settings file).
    pub fn clamped_scale(&self) -> f32 {
        if self.scale.is_finite() {
            self.scale.clamp(SCALE_MIN, SCALE_MAX)
        } else {
            1.0
        }
    }

    /// The sizes multiplied by the scale, as a view draws them; `scale` stays for the fonts. Once per `show`.
    pub(crate) fn resolved(self) -> Self {
        let f = self.clamped_scale();
        Self {
            scale: f,
            cell: self.cell * f,
            hex_height: self.hex_height * f,
            byte_gap: self.byte_gap * f,
            row_gap: self.row_gap * f,
            number_height: self.number_height * f,
            number_font_pt: self.number_font_pt * f,
            name_height: self.name_height * f,
            name_height_max: self.name_height_max * f,
            tint: self.tint,
            tint_highlight: self.tint_highlight,
        }
    }
}

/// Grows the text and the controls of `ui` by `scale`: the table and the legend follow the bits.
pub(crate) fn scale_ui(ui: &mut Ui, scale: f32) {
    if scale == 1.0 {
        return;
    }
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= scale;
    }
    let s = &mut style.spacing;
    s.item_spacing *= scale;
    s.button_padding *= scale;
    s.interact_size *= scale;
    s.indent *= scale;
    s.combo_width *= scale;
    s.icon_width *= scale;
    s.icon_width_inner *= scale;
    s.icon_spacing *= scale;
}

/// The colour of a kind: its ink (text, outlines) and its cell fill at `tint`.
///
/// Fields use the theme's categorical colours, which avoid the alert hues; padding and skipped bits are
/// neutral.
pub fn kind_colors(tokens: &Tokens, kind: Kind, tint: f32) -> (Color32, Color32) {
    let c = &tokens.colors;
    let ink = match kind {
        Kind::Tag => c.cat[0],
        Kind::Flag => c.cat[1],
        Kind::Header => c.cat[2],
        Kind::Coded => c.cat[3],
        Kind::Value => c.cat[4],
        Kind::Padding | Kind::Skipped => c.text_muted,
    };
    let fill = match kind {
        Kind::Padding | Kind::Skipped => c.surface_raised.lerp_to_gamma(ink, tint * 0.7),
        _ => c.surface.lerp_to_gamma(ink, tint),
    };
    (ink, fill)
}

/// The monospace font of the theme at `scale`.
pub(crate) fn mono(tokens: &Tokens, scale: f32) -> FontId {
    FontId::monospace(tokens.type_scale.monospace.size * scale)
}

/// The small monospace font at `scale`: hex, offsets, names.
pub(crate) fn mono_small(tokens: &Tokens, scale: f32) -> FontId {
    FontId::monospace(tokens.type_scale.caption.size * scale)
}

/// The bytes a view shows, and may change.
pub(crate) enum Buf<'a> {
    Shown(&'a [u8]),
    Edited(&'a mut [u8]),
}

impl Buf<'_> {
    pub(crate) fn bytes(&self) -> &[u8] {
        match self {
            Self::Shown(b) => b,
            Self::Edited(b) => b,
        }
    }

    pub(crate) fn editable(&self) -> bool {
        matches!(self, Self::Edited(_))
    }

    /// The same bytes for one more view.
    pub(crate) fn reborrow(&mut self) -> Buf<'_> {
        match self {
            Self::Shown(b) => Buf::Shown(b),
            Self::Edited(b) => Buf::Edited(b),
        }
    }

    pub(crate) fn bytes_mut(&mut self) -> Option<&mut [u8]> {
        match self {
            Self::Shown(_) => None,
            Self::Edited(b) => Some(b),
        }
    }
}

/// One change a view made to the bytes, for the app's undo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// The bytes before the change: put them back to undo it.
    pub before: Vec<u8>,
    /// What changed, for an undo entry: `Flip bit 49`, `Set humidity to 50`.
    pub label: String,
    /// The field changed, if the change was in one.
    pub field: Option<usize>,
}

/// What a view returns.
#[derive(Debug)]
pub struct BitsResponse {
    /// The view as a whole.
    pub response: Response,
    /// The field under the pointer, in this view.
    pub hovered: Option<usize>,
    /// The change made this frame, if any.
    pub edit: Option<Edit>,
}

/// What views of one layout share: the field and bit under the pointer in any of them, and who set it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Hover {
    pub(crate) field: Option<usize>,
    pub(crate) bit: Option<usize>,
}

/// The key the views of one layout share their hover under.
pub(crate) fn link_key(salt: Id) -> Id {
    Id::new(("ve_bits::hover", salt))
}

/// The hover set by any view of the link last frame.
pub(crate) fn hovered(ctx: &Context, key: Id) -> Hover {
    ctx.data(|d| d.get_temp::<(Hover, Id)>(key))
        .map(|(h, _)| h)
        .unwrap_or_default()
}

/// Reports what `owner` has under the pointer now; the other views light it up next frame.
pub(crate) fn report(ui: &Ui, key: Id, owner: Id, now: Option<Hover>) {
    let current = ui.data(|d| d.get_temp::<(Hover, Id)>(key));
    match now {
        Some(h) if current != Some((h, owner)) => {
            ui.data_mut(|d| d.insert_temp(key, (h, owner)));
            ui.ctx().request_repaint();
        }
        None if current.is_some_and(|(_, o)| o == owner) => {
            ui.data_mut(|d| d.remove::<(Hover, Id)>(key));
            ui.ctx().request_repaint();
        }
        _ => {}
    }
}

/// The tooltip of bit `bit`: where it is, its field and value, and what a click does.
pub(crate) fn bit_tooltip(layout: &Layout, bytes: &[u8], bit: usize, editable: bool) -> String {
    let (byte, pos) = layout.order().locate(bit);
    let mut lines = vec![format!("bit {bit}: byte {byte}, bit {pos}")];
    let missing = byte >= bytes.len();
    match layout.owner(bit) {
        Some(i) => {
            let f = &layout.fields()[i];
            let ty = if f.ty.is_empty() {
                String::new()
            } else {
                format!(", {}", f.ty)
            };
            lines.push(format!("{} ({}{ty})", f.name, f.kind.name()));
            lines.push(format!("= {}", layout.display(i, bytes)));
        }
        None => lines.push("in no field".to_owned()),
    }
    if missing {
        lines.push(format!(
            "missing: the buffer ends after {} bytes",
            bytes.len()
        ));
    } else if editable {
        match layout
            .owner(bit)
            .and_then(|i| layout.fields()[i].read_only_reason())
        {
            Some(why) => lines.push(format!("read-only: {why}")),
            None => lines.push("click to flip it".to_owned()),
        }
    }
    lines.join("\n")
}

/// Flips `bit` when the view edits and its field allows it; the edit made, if any.
pub(crate) fn flip(layout: &Layout, buf: &mut Buf<'_>, bit: usize) -> Option<Edit> {
    let field = layout.owner(bit);
    if field.is_some_and(|i| layout.fields()[i].read_only_reason().is_some()) {
        return None;
    }
    let bytes = buf.bytes_mut()?;
    let before = bytes.to_vec();
    layout.flip(bit, bytes).ok()?;
    let label = match field {
        Some(i) => format!("Flip bit {bit} of {}", layout.fields()[i].name),
        None => format!("Flip bit {bit}"),
    };
    Some(Edit {
        before,
        label,
        field,
    })
}
