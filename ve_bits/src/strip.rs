//! The byte strip (BITS-2): every byte as eight coloured bit cells with its hex under them, wrapped to the width;
//! split into nibbles or octal digits on request (BITS-7).

use std::fmt::Debug;
use std::hash::Hash;

use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use ve_theme::Tokens;

use crate::layout::Layout;
use crate::look::{self, BitStyle, BitsResponse, Buf, Cells, Edit, Hover};

/// Every byte of a buffer as eight bit cells, most significant on the left, coloured by the field that holds
/// each bit, with the byte's hex under them; [`Self::grouping`] splits each byte into nibbles or octal digits.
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
    grouping: Grouping,
}

/// How the strip splits each byte, and the digits under each part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Grouping {
    /// One box of eight bits, two hex digits under it.
    #[default]
    Bytes,
    /// Two boxes of four bits, one hex digit under each.
    Nibbles,
    /// Three boxes of two, three and three bits, one octal digit under each: the byte as `0o` digits.
    Octal,
}

impl Grouping {
    /// Every grouping, in the order a picker shows them.
    pub const ALL: [Self; 3] = [Self::Bytes, Self::Nibbles, Self::Octal];

    /// The widths of a byte's parts in bits, most significant first.
    pub fn widths(self) -> &'static [u8] {
        match self {
            Self::Bytes => &[8],
            Self::Nibbles => &[4, 4],
            Self::Octal => &[2, 3, 3],
        }
    }

    /// The digits of byte `v`'s part `width` bits wide whose lowest bit is `shift`.
    fn digits(self, v: u8, shift: u8, width: u8) -> String {
        let d = (u16::from(v) >> shift) & ((1 << width) - 1);
        match self {
            Self::Bytes => format!("{d:02X}"),
            Self::Nibbles => format!("{d:X}"),
            Self::Octal => format!("{d:o}"),
        }
    }

    /// What stands under a part of a missing byte.
    fn missing(self) -> &'static str {
        match self {
            Self::Bytes => "--",
            Self::Nibbles | Self::Octal => "-",
        }
    }

    /// A byte's width, points, with `cell_w` per bit and `gap` between parts.
    fn byte_width(self, cell_w: f32, gap: f32) -> f32 {
        8.0 * cell_w + (self.widths().len() - 1) as f32 * gap
    }

    /// The parts of the byte in `rect`, left to right: each box, its lowest bit and its width.
    fn parts(self, rect: Rect, cell_w: f32, gap: f32) -> impl Iterator<Item = Part> {
        let mut x = rect.left();
        let mut high = 8_u8;
        self.widths().iter().map(move |&width| {
            let w = f32::from(width) * cell_w;
            let part = Part {
                rect: Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height())),
                shift: high - width,
                width,
            };
            x += w + gap;
            high -= width;
            part
        })
    }
}

/// One box of a byte the strip split.
#[derive(Clone, Copy)]
struct Part {
    rect: Rect,
    /// The byte's bit (0 the least significant) at the part's right end.
    shift: u8,
    width: u8,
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
            salt: Id::unique("ve_bits"),
            style: BitStyle::default(),
            bytes_per_row: None,
            highlight: None,
            grouping: Grouping::default(),
        }
    }

    /// Views with the same salt light up each other's hovered field; views of different layouts need
    /// different salts.
    pub fn id_salt(mut self, salt: impl Hash + Debug) -> Self {
        self.salt = Id::unique(salt);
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

    /// Bytes, nibbles or octal digits.
    pub fn grouping(mut self, grouping: Grouping) -> Self {
        self.grouping = grouping;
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
        let id = ui.scope_id().with(("ve_bits::strip", self.salt));
        let n_bytes = self.layout.len_bytes().max(self.buf.bytes().len()).max(1);
        let byte_size = vec2(
            self.grouping.byte_width(st.cell.x, st.group_gap),
            st.cell.y + st.hex_height,
        );
        let small = look::mono_small(&tokens, st.scale);
        let offset_text = |b: usize| format!("{b:#0w$X}", w = 2 + hex_digits(n_bytes - 1));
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

    /// One byte: its parts' cells and digits, its hover and click. Returns what is under the pointer and the edit made.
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
            Some(v) => format!("byte {b}: 0x{v:02X}"),
            None => format!("byte {b}: missing"),
        };
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Unknown, true, label.clone()));
        let cells_paint = Cells {
            tokens,
            st: &st,
            layout,
            font: look::mono(tokens, st.scale),
            lit,
            hovered_bit: shared.bit,
        };
        let grouping = self.grouping;
        for part in grouping.parts(rect, st.cell.x, st.group_gap) {
            let bits = part_bits(&cells_paint, value, b, part);
            cells_paint.paint_box(ui, part.rect, &bits[..usize::from(part.width)], true);
            let digits = value.map_or_else(
                || grouping.missing().to_owned(),
                |v| grouping.digits(v, part.shift, part.width),
            );
            paint_digits(ui, &cells_paint, part.rect, value.is_some(), digits);
        }

        let mut now = None;
        let mut edit = None;
        if let Some(p) = r.hover_pos() {
            let on_cell = grouping
                .parts(rect, st.cell.x, st.group_gap)
                .find(|part| part.rect.contains(p) && p.y < part.rect.top() + st.cell.y);
            if let Some(part) = on_cell {
                let bit = layout.order().bit_at(b, cell_pos(part, p));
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
                    Some(v) => format!("byte {b} = 0x{v:02X} = {v} = 0o{v:o} = 0b{v:08b}"),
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

/// The byte's bit (0 the least significant) of the cell of `part` under `p`: the part's top bit on the left.
fn cell_pos(part: Part, p: Pos2) -> u8 {
    let w = part.rect.width() / f32::from(part.width);
    let last = f32::from(part.width - 1);
    let i = ((p.x - part.rect.left()) / w).floor().clamp(0.0, last) as u8;
    part.shift + part.width - 1 - i
}

/// The bits of `part` of byte `b` (value `value`) from left to right with their values; the first `part.width`
/// are used.
fn part_bits(
    cells_paint: &Cells<'_>,
    value: Option<u8>,
    b: usize,
    part: Part,
) -> [(usize, Option<bool>); 8] {
    std::array::from_fn(|i| {
        let pos = (part.shift + part.width).saturating_sub(1 + i as u8);
        let bit = cells_paint.layout.order().bit_at(b, pos);
        (bit, value.map(|v| v & (1 << pos) != 0))
    })
}

/// The digits under a part's cells; the line between them only under bytes the buffer has.
fn paint_digits(ui: &Ui, cells_paint: &Cells<'_>, rect: Rect, present: bool, digits: String) {
    let painter = ui.painter();
    let tokens = cells_paint.tokens;
    let c = &tokens.colors;
    let cells_bottom = rect.top() + cells_paint.st.cell.y;
    if present {
        painter.hline(rect.x_range(), cells_bottom, Stroke::new(1.0, c.line));
    }
    painter.text(
        pos2(rect.center().x, (cells_bottom + rect.bottom()) * 0.5),
        Align2::CENTER_CENTER,
        digits,
        look::mono(tokens, cells_paint.st.scale),
        c.text_muted,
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
        let byte = Rect::from_min_size(Pos2::ZERO, Vec2::new(80.0, 10.0));
        let part = Grouping::Bytes
            .parts(byte, 10.0, 3.0)
            .next()
            .expect("a byte has a part");
        assert_eq!(cell_pos(part, pos2(1.0, 5.0)), 7);
        assert_eq!(cell_pos(part, pos2(79.0, 5.0)), 0);
    }

    #[test]
    fn parts_cover_the_byte_from_the_top_bit() {
        let byte = Rect::from_min_size(Pos2::ZERO, Vec2::new(86.0, 10.0));
        let octal: Vec<_> = Grouping::Octal.parts(byte, 10.0, 3.0).collect();
        let shape: Vec<_> = octal.iter().map(|p| (p.shift, p.width)).collect();
        assert_eq!(shape, [(6, 2), (3, 3), (0, 3)]);
        assert_eq!(octal[1].rect.left(), 23.0, "two cells and a gap");
        assert_eq!(
            octal[2].rect.right(),
            86.0,
            "the last part ends with the byte"
        );
        assert_eq!(cell_pos(octal[1], pos2(24.0, 5.0)), 5);
        assert_eq!(cell_pos(octal[2], pos2(85.0, 5.0)), 0);
    }

    #[test]
    fn digits_read_the_byte_in_each_grouping() {
        let v = 0xa5;
        let read = |g: Grouping| -> Vec<String> {
            let byte = Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0));
            g.parts(byte, 10.0, 3.0)
                .map(|p| g.digits(v, p.shift, p.width))
                .collect()
        };
        assert_eq!(read(Grouping::Bytes), ["A5"]);
        assert_eq!(read(Grouping::Nibbles), ["A", "5"]);
        assert_eq!(read(Grouping::Octal), ["2", "4", "5"], "0o245");
    }
}
