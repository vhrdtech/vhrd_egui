//! The byte strip (BITS-2): every byte as eight coloured bit cells with its hex under them, wrapped to the width.

use std::fmt::Debug;
use std::hash::Hash;

use egui::{
    Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};
use ve_theme::Tokens;

use crate::layout::{Kind, Layout};
use crate::look::{self, BitStyle, BitsResponse, Buf, Edit, Hover};

/// Every byte of a buffer as eight bit cells, most significant on the left, coloured by the field that holds
/// each bit, with the byte's hex under them.
///
/// Bytes wrap to the width; with more than one row each row starts with its offset. Bytes the layout reaches
/// but the buffer lacks are drawn dashed. Hovering a bit lights up its field here and in every view with the
/// same [`Self::id_salt`]; with [`Self::editable`] a click flips the bit.
///
/// ```ignore
/// let r = BitStrip::new(&layout, &bytes).id_salt("reading").show(ui);
/// ```
#[must_use = "call .show(ui)"]
pub struct BitStrip<'a> {
    layout: &'a Layout,
    buf: Buf<'a>,
    salt: Id,
    style: BitStyle,
    bytes_per_row: Option<usize>,
    highlight: Option<usize>,
}

impl<'a> BitStrip<'a> {
    /// A strip of `bytes`, read-only.
    pub fn new(layout: &'a Layout, bytes: &'a [u8]) -> Self {
        Self::with(layout, Buf::Shown(bytes))
    }

    /// A strip whose bits flip on a click; [`BitsResponse::edit`] says what changed.
    pub fn editable(layout: &'a Layout, bytes: &'a mut [u8]) -> Self {
        Self::with(layout, Buf::Edited(bytes))
    }

    pub(crate) fn with(layout: &'a Layout, buf: Buf<'a>) -> Self {
        Self {
            layout,
            buf,
            salt: Id::new("ve_bits"),
            style: BitStyle::default(),
            bytes_per_row: None,
            highlight: None,
        }
    }

    /// Views with the same salt light up each other's hovered field; views of different layouts need
    /// different salts.
    pub fn id_salt(mut self, salt: impl Hash + Debug) -> Self {
        self.salt = Id::new(salt);
        self
    }

    /// Sizes.
    pub fn style(mut self, style: BitStyle) -> Self {
        self.style = style;
        self
    }

    /// Bytes per row; by default as many as fit.
    pub fn bytes_per_row(mut self, n: usize) -> Self {
        self.bytes_per_row = Some(n.max(1));
        self
    }

    /// Lights up field `field`, as a hover elsewhere in the app would.
    pub fn highlight(mut self, field: Option<usize>) -> Self {
        self.highlight = field;
        self
    }

    /// Draws the strip.
    pub fn show(mut self, ui: &mut Ui) -> BitsResponse {
        let tokens = Tokens::of_ui(ui);
        self.style = self.style.resolved();
        let st = self.style;
        let key = look::link_key(self.salt);
        let id = ui.id().with(("ve_bits::strip", self.salt));
        let n_bytes = self.layout.len_bytes().max(self.buf.bytes().len()).max(1);
        let byte_size = vec2(8.0 * st.cell.x, st.cell.y + st.hex_height);
        let small = look::mono_small(&tokens, st.scale);
        let offset_text = |b: usize| format!("{b:#0w$x}", w = 2 + hex_digits(n_bytes - 1));
        let offset_w = ui
            .painter()
            .layout_no_wrap(offset_text(0), small.clone(), Color32::WHITE)
            .size()
            .x
            + st.byte_gap * 2.0;
        let fit =
            |avail: f32| ((avail + st.byte_gap) / (byte_size.x + st.byte_gap)).floor() as usize;
        let avail = ui.available_width();
        let mut per_row = self.bytes_per_row.unwrap_or_else(|| fit(avail).max(1));
        let mut lead = 0.0;
        if n_bytes > per_row {
            lead = offset_w;
            per_row = self
                .bytes_per_row
                .unwrap_or_else(|| fit(avail - offset_w).max(1));
        }
        let per_row = per_row.min(n_bytes);
        let rows = n_bytes.div_ceil(per_row);
        let size = vec2(
            lead + per_row as f32 * (byte_size.x + st.byte_gap) - st.byte_gap,
            rows as f32 * (byte_size.y + st.row_gap) - st.row_gap,
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let shared = look::hovered(ui.ctx(), key);
        let lit = self.highlight.or(shared.field);
        let mut now = None;
        let mut edit = None;
        for row in 0..rows {
            let top = rect.top() + row as f32 * (byte_size.y + st.row_gap);
            let row_rect = Rect::from_min_size(pos2(rect.left(), top), vec2(size.x, byte_size.y));
            if !ui.is_rect_visible(row_rect) {
                continue;
            }
            if lead > 0.0 {
                ui.painter().text(
                    pos2(rect.left(), top + st.cell.y * 0.5),
                    Align2::LEFT_CENTER,
                    offset_text(row * per_row),
                    small.clone(),
                    tokens.colors.text_muted,
                );
            }
            for b in row * per_row..((row + 1) * per_row).min(n_bytes) {
                let x =
                    rect.left() + lead + (b - row * per_row) as f32 * (byte_size.x + st.byte_gap);
                let byte_rect = Rect::from_min_size(pos2(x, top), byte_size);
                let (hover, e) = self.byte(ui, &tokens, id, byte_rect, b, lit, shared);
                now = now.or(hover);
                edit = edit.or(e);
            }
        }
        look::report(ui, key, id, now);
        BitsResponse {
            response,
            hovered: now.and_then(|h| h.field),
            edit,
        }
    }

    /// One byte: its cells, its hex, its hover and click. Returns what is under the pointer and the edit made.
    #[expect(
        clippy::too_many_arguments,
        reason = "the byte's place and the frame's shared state, used once per byte"
    )]
    fn byte(
        &mut self,
        ui: &mut Ui,
        tokens: &Tokens,
        id: Id,
        rect: Rect,
        b: usize,
        lit: Option<usize>,
        shared: Hover,
    ) -> (Option<Hover>, Option<Edit>) {
        let st = self.style;
        let layout = self.layout;
        let editable = self.buf.editable();
        let value = self.buf.bytes().get(b).copied();
        let sense = if editable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let r = ui.interact(rect, id.with(b), sense);
        let label = match value {
            Some(v) => format!("byte {b}: 0x{v:02x}"),
            None => format!("byte {b}: missing"),
        };
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, label.clone()));
        let cells = Rect::from_min_size(rect.min, vec2(rect.width(), st.cell.y));
        paint_cells(
            ui,
            tokens,
            layout,
            self.buf.bytes(),
            &st,
            cells,
            b,
            lit,
            shared.bit,
        );
        paint_byte_frame(ui, tokens, st.scale, rect, cells, value);

        let mut now = None;
        let mut edit = None;
        if let Some(p) = r.hover_pos() {
            if cells.contains(p) {
                let bit = layout.order().bit_at(b, cell_pos(cells, p, st.cell.x));
                now = Some(Hover {
                    field: layout.owner(bit),
                    bit: Some(bit),
                });
                if r.clicked() && value.is_some() {
                    edit = look::flip(layout, &mut self.buf, bit);
                }
                let tip = look::bit_tooltip(layout, self.buf.bytes(), bit, editable);
                r.on_hover_text_at_pointer(tip);
            } else {
                now = Some(Hover::default());
                let tip = match value {
                    Some(v) => format!("byte {b} = 0x{v:02x} = {v} = 0b{v:08b}"),
                    None => format!(
                        "byte {b} is missing: the buffer has {} bytes, the layout {}",
                        self.buf.bytes().len(),
                        layout.len_bytes()
                    ),
                };
                r.on_hover_text_at_pointer(tip);
            }
        }
        (now, edit)
    }
}

/// Hex digits of `n`, at least two.
fn hex_digits(n: usize) -> usize {
    let mut digits = 1;
    let mut v = n >> 4;
    while v > 0 {
        digits += 1;
        v >>= 4;
    }
    digits.max(2)
}

/// The bit (0 the least significant) of the cell under `p`: cells run from bit 7 on the left.
fn cell_pos(cells: Rect, p: Pos2, cell_w: f32) -> u8 {
    let i = ((p.x - cells.left()) / cell_w).floor().clamp(0.0, 7.0) as u8;
    7 - i
}

/// The cells of byte `b`, most significant on the left.
#[expect(
    clippy::too_many_arguments,
    reason = "a painter of one byte, given what it needs from the strip"
)]
fn paint_cells(
    ui: &Ui,
    tokens: &Tokens,
    layout: &Layout,
    bytes: &[u8],
    st: &BitStyle,
    cells: Rect,
    b: usize,
    lit: Option<usize>,
    hovered_bit: Option<usize>,
) {
    let painter = ui.painter();
    let font = look::mono(tokens, st.scale);
    let c = &tokens.colors;
    let owners: Vec<Option<usize>> = (0..8)
        .map(|i| layout.owner(layout.order().bit_at(b, 7 - i)))
        .collect();
    for i in 0..8_usize {
        let pos = 7 - i as u8;
        let bit = layout.order().bit_at(b, pos);
        let cell = Rect::from_min_size(cells.min + vec2(i as f32 * st.cell.x, 0.0), st.cell);
        let set = bytes.get(b).map(|v| v & (1 << pos) != 0);
        let (ink, text) = match owners[i] {
            Some(f) => {
                let kind = layout.fields()[f].kind;
                let tint = if lit == Some(f) {
                    st.tint_highlight
                } else {
                    st.tint
                };
                let (ink, fill) = look::kind_colors(tokens, kind, tint);
                painter.rect_filled(cell, CornerRadius::ZERO, fill);
                if kind == Kind::Skipped {
                    hatch(ui, cell, c.line);
                }
                (
                    ink,
                    if kind == Kind::Padding {
                        c.text_muted
                    } else {
                        c.text
                    },
                )
            }
            None => (c.text_muted, c.text_muted.gamma_multiply(0.6)),
        };
        if i > 0 && owners[i] != owners[i - 1] {
            painter.vline(cell.left(), cell.y_range(), Stroke::new(1.5, ink));
        }
        if hovered_bit == Some(bit) {
            painter.rect_stroke(
                cell.shrink(1.0),
                2.0,
                Stroke::new(1.0, c.focus),
                StrokeKind::Inside,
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
            font.clone(),
            text,
        );
    }
    if let Some(f) = lit {
        outline_runs(ui, tokens, st, cells, &owners, f);
    }
}

/// The runs of field `f`'s cells in a byte, outlined in the focus colour.
fn outline_runs(
    ui: &Ui,
    tokens: &Tokens,
    st: &BitStyle,
    cells: Rect,
    owners: &[Option<usize>],
    f: usize,
) {
    let mut i = 0;
    while i < owners.len() {
        if owners[i] != Some(f) {
            i += 1;
            continue;
        }
        let start = i;
        while i < owners.len() && owners[i] == Some(f) {
            i += 1;
        }
        let run = Rect::from_min_max(
            cells.min + vec2(start as f32 * st.cell.x, 0.0),
            pos2(cells.left() + i as f32 * st.cell.x, cells.bottom()),
        );
        ui.painter().rect_stroke(
            run,
            2.0,
            Stroke::new(1.5, tokens.colors.focus),
            StrokeKind::Inside,
        );
    }
}

/// The byte's outline and its hex line; a missing byte dashed.
fn paint_byte_frame(
    ui: &Ui,
    tokens: &Tokens,
    scale: f32,
    rect: Rect,
    cells: Rect,
    value: Option<u8>,
) {
    let painter = ui.painter();
    let c = &tokens.colors;
    let radius = f32::from(tokens.radius.s);
    match value {
        Some(v) => {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, c.line_strong),
                StrokeKind::Inside,
            );
            painter.hline(rect.x_range(), cells.bottom(), Stroke::new(1.0, c.line));
            painter.text(
                pos2(rect.center().x, (cells.bottom() + rect.bottom()) * 0.5),
                Align2::CENTER_CENTER,
                format!("{v:02x}"),
                look::mono_small(tokens, scale),
                c.text_muted,
            );
        }
        None => {
            let corners = [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
                rect.left_top(),
            ];
            painter.extend(Shape::dashed_line(
                &corners,
                Stroke::new(1.0, c.line_strong),
                3.0,
                3.0,
            ));
            painter.text(
                pos2(rect.center().x, (cells.bottom() + rect.bottom()) * 0.5),
                Align2::CENTER_CENTER,
                "--",
                look::mono_small(tokens, scale),
                c.text_muted,
            );
        }
    }
}

/// A diagonal line across a skipped cell.
pub(crate) fn hatch(ui: &Ui, cell: Rect, color: Color32) {
    ui.painter().line_segment(
        [cell.left_bottom(), cell.right_top()],
        Stroke::new(1.0, color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Vec2;

    #[test]
    fn offsets_have_at_least_two_hex_digits() {
        assert_eq!(hex_digits(0), 2);
        assert_eq!(hex_digits(0xff), 2);
        assert_eq!(hex_digits(0x100), 3);
    }

    #[test]
    fn the_left_cell_is_the_top_bit() {
        let cells = Rect::from_min_size(Pos2::ZERO, Vec2::new(80.0, 10.0));
        assert_eq!(cell_pos(cells, pos2(1.0, 5.0), 10.0), 7);
        assert_eq!(cell_pos(cells, pos2(79.0, 5.0), 10.0), 0);
    }
}
