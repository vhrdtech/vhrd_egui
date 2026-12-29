//! What every view shares: sizes, kind colours, the cell painter, the linked hover, the buffer and what a view
//! returns.

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Id, Rect, Response, Stroke, StrokeKind, Ui,
    Vec2, pos2,
};
use ve_theme::{Pair, Tokens};

use crate::layout::{BitOrder, Kind, Layout};

/// Smallest [`BitStyle::scale`].
pub const SCALE_MIN: f32 = 0.5;
/// Largest [`BitStyle::scale`].
pub const SCALE_MAX: f32 = 4.0;

/// Sizes of the drawn bits, points at scale 1, and the scale they are drawn at.
///
/// `scale` grows the cells, gaps and digits of the strip and the registers apart from the app's zoom; the legend
/// and the field table keep the app's text size.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct BitStyle {
    /// How large the bits are drawn: 1 the defaults, from [`SCALE_MIN`] to [`SCALE_MAX`].
    pub scale: f32,
    /// One bit's cell.
    pub cell: Vec2,
    /// The digits under a byte of the strip.
    pub hex_height: f32,
    /// Between two bytes.
    pub byte_gap: f32,
    /// Between the parts of a byte the strip splits into nibbles or octal digits ([`crate::Grouping`]).
    pub group_gap: f32,
    /// Between two rows.
    pub row_gap: f32,
    /// The bar on the cell where a field starts.
    pub start_bar: f32,
    /// The bit numbers above a register's cells.
    pub number_height: f32,
    /// The bit numbers' font, points.
    pub number_font_pt: f32,
    /// The field names under a register's cells, written across.
    pub name_height: f32,
    /// The most the names may take when a field is too narrow for its name and it is written upwards.
    pub name_height_max: f32,
    /// How much of its ink the highlighted field's fill takes: 0 none, 1 all.
    pub highlight: f32,
}

impl Default for BitStyle {
    fn default() -> Self {
        Self {
            scale: 1.0,
            cell: Vec2::new(14.0, 22.0),
            hex_height: 20.0,
            byte_gap: 6.0,
            group_gap: 2.0,
            row_gap: 8.0,
            start_bar: 2.0,
            number_height: 14.0,
            number_font_pt: 9.0,
            name_height: 20.0,
            name_height_max: 80.0,
            highlight: 0.3,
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
            group_gap: self.group_gap * f,
            row_gap: self.row_gap * f,
            start_bar: self.start_bar * f,
            number_height: self.number_height * f,
            number_font_pt: self.number_font_pt * f,
            name_height: self.name_height * f,
            name_height_max: self.name_height_max * f,
            highlight: self.highlight,
        }
    }
}

/// The colours of a kind: the theme's figure pairs, as the docs' figures draw them.
pub fn kind_colors(tokens: &Tokens, kind: Kind) -> Pair {
    let f = &tokens.colors.figure;
    match kind {
        Kind::Header => f.blue,
        Kind::Tag => f.purple,
        Kind::Flag => f.teal,
        Kind::Value => f.green,
        Kind::Coded => f.pink,
        Kind::Padding | Kind::Skipped => f.neutral,
    }
}

/// The monospace font of the theme at `scale`.
pub(crate) fn mono(tokens: &Tokens, scale: f32) -> FontId {
    FontId::monospace(tokens.type_scale.monospace.size * scale)
}

/// The small monospace font at `scale`: offsets, names.
pub(crate) fn mono_small(tokens: &Tokens, scale: f32) -> FontId {
    FontId::monospace(tokens.type_scale.caption.size * scale)
}

/// Paints bytes of bit cells the same way in every view: the kind's fill, the digit in its ink, a bar where a field
/// starts, the lit field brighter, the hovered bit in its colours swapped.
pub(crate) struct Cells<'a> {
    pub(crate) tokens: &'a Tokens,
    pub(crate) st: &'a BitStyle,
    pub(crate) layout: &'a Layout,
    pub(crate) font: FontId,
    pub(crate) lit: Option<usize>,
    pub(crate) hovered_bit: Option<usize>,
}

impl Cells<'_> {
    /// The fill and ink of field `f`, its fill brighter when it is lit.
    pub(crate) fn colors(&self, f: usize) -> Pair {
        let p = kind_colors(self.tokens, self.layout.fields()[f].kind);
        if self.lit == Some(f) {
            Pair {
                ink: p.ink,
                fill: p.fill.lerp_to_gamma(p.ink, self.st.highlight),
            }
        } else {
            p
        }
    }

    /// The corner radius of a box of cells.
    pub(crate) fn byte_radius(&self) -> f32 {
        f32::from(self.tokens.radius.m) * self.st.scale
    }

    /// A box `frame` of cells: a byte or a part of one, `bits` from left to right with their values (`None` past
    /// the buffer's end), and the box's border, dashed when the bits are missing. The cells keep inside the box's
    /// rounded corners, as the docs' figure clips them; `hex_below` keeps the bottom corners for the digits under
    /// them.
    pub(crate) fn paint_box(
        &self,
        ui: &Ui,
        frame: Rect,
        bits: &[(usize, Option<bool>)],
        hex_below: bool,
    ) {
        let border = BYTE_BORDER;
        let inner = Rect::from_min_max(
            frame.min + Vec2::splat(border),
            pos2(
                frame.right() - border,
                if hex_below {
                    frame.top() + self.st.cell.y
                } else {
                    frame.bottom() - border
                },
            ),
        );
        let w = inner.width() / bits.len() as f32;
        let r = (self.byte_radius() - border).max(0.0);
        let r = CornerRadius::from(r);
        for (i, &(bit, set)) in bits.iter().enumerate() {
            let cell = Rect::from_min_size(
                pos2(inner.left() + i as f32 * w, inner.top()),
                Vec2::new(w, inner.height()),
            );
            let mut corners = CornerRadius::ZERO;
            if i == 0 {
                corners.nw = r.nw;
                corners.sw = if hex_below { 0 } else { r.sw };
            }
            if i + 1 == bits.len() {
                corners.ne = r.ne;
                corners.se = if hex_below { 0 } else { r.se };
            }
            self.paint_cell(ui, cell, corners, bit, set);
        }
        let c = &self.tokens.colors;
        if bits.iter().all(|(_, set)| set.is_none()) {
            // Bits past the buffer's end: their box dashed.
            let corners = [
                frame.left_top(),
                frame.right_top(),
                frame.right_bottom(),
                frame.left_bottom(),
                frame.left_top(),
            ];
            let stroke = Stroke::new(border, c.line_strong);
            ui.painter()
                .extend(egui::Shape::dashed_line(&corners, stroke, 3.0, 3.0));
        } else {
            let stroke = Stroke::new(border, c.line);
            ui.painter()
                .rect_stroke(frame, self.byte_radius(), stroke, StrokeKind::Inside);
        }
    }

    /// Cell `cell` with `corners` showing bit `bit`: the hovered bit in its colours swapped.
    fn paint_cell(
        &self,
        ui: &Ui,
        cell: Rect,
        corners: CornerRadius,
        bit: usize,
        set: Option<bool>,
    ) {
        let painter = ui.painter();
        let neutral = self.tokens.colors.figure.neutral;
        let owner = self.layout.owner(bit);
        let mut p = match owner {
            Some(f) => self.colors(f),
            None => Pair {
                ink: neutral.ink.gamma_multiply(0.5),
                fill: Color32::TRANSPARENT,
            },
        };
        if self.hovered_bit == Some(bit) {
            let fill = if owner.is_some() {
                p.fill
            } else {
                neutral.fill
            };
            p = Pair {
                ink: fill,
                fill: p.ink,
            };
        }
        let start = owner.is_some() && self.layout.starts(bit);
        if start {
            // The bar where the field starts, on the side its first bit faces: the cell in ink, then the fill
            // beside the bar, so the bar follows the box's rounded corner.
            let bar = self.st.start_bar;
            let ink = owner.map_or(p.ink, |f| self.colors(f).ink);
            painter.rect_filled(cell, corners, ink);
            let (rest, rest_corners) = match self.layout.order() {
                BitOrder::MsbFirst => (
                    Rect::from_min_max(pos2(cell.left() + bar, cell.top()), cell.max),
                    CornerRadius {
                        nw: 0,
                        sw: 0,
                        ..corners
                    },
                ),
                BitOrder::LsbFirst => (
                    Rect::from_min_max(cell.min, pos2(cell.right() - bar, cell.bottom())),
                    CornerRadius {
                        ne: 0,
                        se: 0,
                        ..corners
                    },
                ),
            };
            painter.rect_filled(rest, rest_corners, p.fill);
        } else {
            painter.rect_filled(cell, corners, p.fill);
        }
        if owner.is_some_and(|f| self.layout.fields()[f].kind == Kind::Skipped) {
            painter.line_segment(
                [cell.left_bottom(), cell.right_top()],
                Stroke::new(1.0, p.ink.gamma_multiply(0.4)),
            );
        }
        let glyph = match set {
            Some(true) => "1",
            Some(false) => "0",
            None => "·",
        };
        painter.text(
            cell.center(),
            Align2::CENTER_CENTER,
            glyph,
            self.font.clone(),
            p.ink,
        );
    }
}

/// The border of a byte's box, points: a hairline at every scale.
const BYTE_BORDER: f32 = 1.0;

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
    Id::unique(("ve_bits::hover", salt))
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
