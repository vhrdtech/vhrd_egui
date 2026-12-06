//! What every view shares: sizes, kind colours, the linked hover, the buffer and what a view returns.

use egui::{Color32, Context, FontId, Id, Response, Ui, Vec2};
use ve_theme::Tokens;

use crate::layout::{Kind, Layout};

/// Sizes of the views, points. The defaults suit the theme's 12.5-point monospace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BitStyle {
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

/// The monospace font of the theme.
pub(crate) fn mono(tokens: &Tokens) -> FontId {
    tokens.type_scale.monospace.font_id()
}

/// The small monospace font: bit numbers, offsets.
pub(crate) fn mono_small(tokens: &Tokens) -> FontId {
    FontId::monospace(tokens.type_scale.caption.size)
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
