//! The register view (BITS-3): a buffer as words, most significant bit on the left, bit numbers above the cells
//! and field names under them, as a datasheet draws a register.

use std::fmt::Debug;
use std::hash::Hash;

use egui::{Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use ve_theme::Tokens;

use crate::layout::{BitOrder, Kind, Layout};
use crate::look::{self, BitStyle, BitsResponse, Buf, Edit, Hover};

/// The width of a register.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Word {
    W8,
    W16,
    #[default]
    W32,
    W64,
}

impl Word {
    /// Its bits.
    pub fn bits(self) -> usize {
        match self {
            Self::W8 => 8,
            Self::W16 => 16,
            Self::W32 => 32,
            Self::W64 => 64,
        }
    }
}

/// A buffer as registers of [`Word`] bits: bit numbers above, coloured cells, field names below, the word's hex
/// at the right.
///
/// With [`BitOrder::LsbFirst`] a word is little endian and its bit `n` is bit `n` of the layout from the word's
/// start, as an MCU's reference manual numbers it; with [`BitOrder::MsbFirst`] a word is big endian. A word wider
/// than the room splits into rows of 32, 16 or 8 bits. Hover and editing work as in [`crate::BitStrip`].
///
/// ```ignore
/// BitRegister::editable(&cr1, &mut bytes).word(Word::W32).id_salt("cr1").show(ui);
/// ```
#[must_use = "call .show(ui)"]
pub struct BitRegister<'a> {
    layout: &'a Layout,
    buf: Buf<'a>,
    salt: Id,
    style: BitStyle,
    word: Word,
    highlight: Option<usize>,
}

/// One row of a word: bits `high` down to `high + 1 - bits`.
#[derive(Clone, Copy)]
struct Row {
    word: usize,
    high: usize,
    bits: usize,
}

impl<'a> BitRegister<'a> {
    /// Registers of `bytes`, read-only.
    pub fn new(layout: &'a Layout, bytes: &'a [u8]) -> Self {
        Self::with(layout, Buf::Shown(bytes))
    }

    /// Registers whose bits flip on a click; [`BitsResponse::edit`] says what changed.
    pub fn editable(layout: &'a Layout, bytes: &'a mut [u8]) -> Self {
        Self::with(layout, Buf::Edited(bytes))
    }

    pub(crate) fn with(layout: &'a Layout, buf: Buf<'a>) -> Self {
        Self {
            layout,
            buf,
            salt: Id::new("ve_bits"),
            style: BitStyle::default(),
            word: Word::default(),
            highlight: None,
        }
    }

    /// The width of a register, 32 bits by default.
    pub fn word(mut self, word: Word) -> Self {
        self.word = word;
        self
    }

    /// Views with the same salt light up each other's hovered field.
    pub fn id_salt(mut self, salt: impl Hash + Debug) -> Self {
        self.salt = Id::new(salt);
        self
    }

    /// Sizes.
    pub fn style(mut self, style: BitStyle) -> Self {
        self.style = style;
        self
    }

    /// Lights up field `field`, as a hover elsewhere in the app would.
    pub fn highlight(mut self, field: Option<usize>) -> Self {
        self.highlight = field;
        self
    }

    /// The layout bit at bit `s` (0 the least significant) of word `w`.
    fn bit_of(&self, w: usize, s: usize) -> usize {
        let width = self.word.bits();
        match self.layout.order() {
            BitOrder::LsbFirst => w * width + s,
            BitOrder::MsbFirst => w * width + (width - 1 - s),
        }
    }

    /// The x of the cell `i` places from the left of a row.
    fn cell_x(&self, i: usize) -> f32 {
        i as f32 * self.style.cell.x + (i / 8) as f32 * self.style.byte_gap
    }

    /// Draws the registers.
    pub fn show(mut self, ui: &mut Ui) -> BitsResponse {
        let tokens = Tokens::of_ui(ui);
        self.style = self.style.resolved();
        let st = self.style;
        let key = look::link_key(self.salt);
        let id = ui.id().with(("ve_bits::register", self.salt));
        let width = self.word.bits();
        let n_bits = 8 * self.layout.len_bytes().max(self.buf.bytes().len()).max(1);
        let words = n_bits.div_ceil(width);
        let small = look::mono_small(&tokens, st.scale);
        let value_w = ui
            .painter()
            .layout_no_wrap(word_text(0, width), small.clone(), tokens.colors.text)
            .size()
            .x
            + 2.0 * st.byte_gap;
        let avail = ui.available_width() - value_w;
        let mut bits = width;
        while bits > 8 && self.cell_x(bits) - st.byte_gap > avail {
            bits /= 2;
        }
        let rows: Vec<Row> = (0..words)
            .flat_map(|w| {
                (0..width / bits).map(move |p| Row {
                    word: w,
                    high: width - 1 - p * bits,
                    bits,
                })
            })
            .collect();
        let heights: Vec<f32> = rows
            .iter()
            .map(|r| st.number_height + st.cell.y + self.names_height(ui, &tokens, *r))
            .collect();
        let size = vec2(
            self.cell_x(bits) - st.byte_gap + value_w,
            heights.iter().map(|h| h + st.row_gap).sum::<f32>() - st.row_gap,
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let shared = look::hovered(ui.ctx(), key);
        let lit = self.highlight.or(shared.field);
        let mut now = None;
        let mut edit = None;
        let mut top = rect.top();
        for (n, (row, h)) in rows.iter().zip(&heights).enumerate() {
            let row_rect = Rect::from_min_size(pos2(rect.left(), top), vec2(size.x, *h));
            top += h + st.row_gap;
            if !ui.is_rect_visible(row_rect) {
                continue;
            }
            let (hover, e) = self.row(ui, &tokens, id.with(n), row_rect, *row, lit, shared);
            now = now.or(hover);
            edit = edit.or(e);
        }
        look::report(ui, key, id, now);
        BitsResponse {
            response,
            hovered: now.and_then(|h| h.field),
            edit,
        }
    }

    /// One row: numbers, cells, names, the word's value; its hover and click.
    #[expect(
        clippy::too_many_arguments,
        reason = "the row's place and the frame's shared state, used once per row"
    )]
    fn row(
        &mut self,
        ui: &mut Ui,
        tokens: &Tokens,
        id: Id,
        rect: Rect,
        row: Row,
        lit: Option<usize>,
        shared: Hover,
    ) -> (Option<Hover>, Option<Edit>) {
        let st = self.style;
        let editable = self.buf.editable();
        let cells_top = rect.top() + st.number_height;
        let span = Rect::from_min_max(
            pos2(rect.left(), cells_top),
            pos2(
                rect.left() + self.cell_x(row.bits) - st.byte_gap,
                rect.bottom(),
            ),
        );
        let sense = if editable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let r = ui.interact(span, id, sense);
        let low = row.high + 1 - row.bits;
        let value = self.word_value(row.word);
        let label = match value {
            Some(v) => format!(
                "word {} bits {}-{low}: {}",
                row.word,
                row.high,
                word_text(v, self.word.bits())
            ),
            None => format!("word {} bits {}-{low}: missing", row.word, row.high),
        };
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, label.clone()));
        self.paint_row(ui, tokens, rect, row, lit, shared.bit);

        let mut now = None;
        let mut edit = None;
        if let Some(p) = r.hover_pos() {
            let x = p.x - rect.left();
            let i = (0..row.bits).find(|&i| x < self.cell_x(i) + st.cell.x);
            if let Some(i) = i {
                let bit = self.bit_of(row.word, row.high - i);
                now = Some(Hover {
                    field: self.layout.owner(bit),
                    bit: Some(bit),
                });
                let on_cell = p.y < cells_top + st.cell.y;
                if on_cell && r.clicked() && self.layout.bit(bit, self.buf.bytes()).is_some() {
                    edit = look::flip(self.layout, &mut self.buf, bit);
                }
                let mut tip = look::bit_tooltip(self.layout, self.buf.bytes(), bit, editable);
                if !on_cell && editable {
                    tip.push_str("\n(on the cell above)");
                }
                r.on_hover_text_at_pointer(tip);
            } else {
                now = Some(Hover::default());
            }
        }
        (now, edit)
    }

    /// Word `w` as a number, bit `n` its bit `n`; `None` when the buffer lacks a byte of it.
    fn word_value(&self, w: usize) -> Option<u64> {
        let mut v = 0_u64;
        for s in 0..self.word.bits() {
            if self.layout.bit(self.bit_of(w, s), self.buf.bytes())? {
                v |= 1 << s;
            }
        }
        Some(v)
    }

    fn paint_row(
        &self,
        ui: &Ui,
        tokens: &Tokens,
        rect: Rect,
        row: Row,
        lit: Option<usize>,
        hovered_bit: Option<usize>,
    ) {
        let st = self.style;
        let painter = ui.painter();
        let c = &tokens.colors;
        let font = look::mono(tokens, st.scale);
        let small = look::mono_small(tokens, st.scale);
        let numbers = egui::FontId::monospace(st.number_font_pt);
        let bytes = self.buf.bytes();
        let cells_top = rect.top() + st.number_height;
        let bits: Vec<usize> = (0..row.bits)
            .map(|i| self.bit_of(row.word, row.high - i))
            .collect();
        let owners: Vec<Option<usize>> = bits.iter().map(|&b| self.layout.owner(b)).collect();
        for (i, &bit) in bits.iter().enumerate() {
            let x = rect.left() + self.cell_x(i);
            let cell = Rect::from_min_size(pos2(x, cells_top), st.cell);
            painter.text(
                pos2(cell.center().x, rect.top() + st.number_height * 0.5),
                Align2::CENTER_CENTER,
                (row.high - i).to_string(),
                numbers.clone(),
                c.text_muted,
            );
            let (ink, text) = match owners[i] {
                Some(f) => {
                    let kind = self.layout.fields()[f].kind;
                    let tint = if lit == Some(f) {
                        st.tint_highlight
                    } else {
                        st.tint
                    };
                    let (ink, fill) = look::kind_colors(tokens, kind, tint);
                    painter.rect_filled(cell, CornerRadius::ZERO, fill);
                    if kind == Kind::Skipped {
                        crate::strip::hatch(ui, cell, c.line);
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
                None => (c.line_strong, c.text_muted.gamma_multiply(0.6)),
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
            let glyph = match self.layout.bit(bit, bytes) {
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
        // Byte outlines.
        for byte in 0..row.bits / 8 {
            let left = rect.left() + self.cell_x(byte * 8);
            let r = Rect::from_min_size(pos2(left, cells_top), vec2(8.0 * st.cell.x, st.cell.y));
            painter.rect_stroke(
                r,
                f32::from(tokens.radius.s),
                Stroke::new(1.0, c.line_strong),
                StrokeKind::Inside,
            );
        }
        self.paint_names(ui, tokens, rect, row, lit);
        let value = match self.word_value(row.word) {
            Some(v) if row.high == self.word.bits() - 1 => word_text(v, self.word.bits()),
            Some(_) => String::new(),
            None => "missing".to_owned(),
        };
        painter.text(
            pos2(rect.right(), cells_top + st.cell.y * 0.5),
            Align2::RIGHT_CENTER,
            value,
            small,
            c.text_muted,
        );
    }

    /// The bits of a row as runs of one field: first cell, the cell after the last, the field.
    fn runs(&self, row: Row) -> Vec<(usize, usize, usize)> {
        let owners: Vec<Option<usize>> = (0..row.bits)
            .map(|i| self.layout.owner(self.bit_of(row.word, row.high - i)))
            .collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < owners.len() {
            let Some(f) = owners[i] else {
                i += 1;
                continue;
            };
            let start = i;
            while i < owners.len() && owners[i] == Some(f) {
                i += 1;
            }
            out.push((start, i, f));
        }
        out
    }

    /// The width of run `start..end`'s name band.
    fn run_width(&self, start: usize, end: usize) -> f32 {
        self.cell_x(end - 1) + self.style.cell.x - self.cell_x(start) - 2.0
    }

    /// The height a row's names take: across where they fit, upwards where a field is too narrow.
    fn names_height(&self, ui: &Ui, tokens: &Tokens, row: Row) -> f32 {
        let st = self.style;
        let font = look::mono_small(tokens, st.scale);
        let mut h = st.name_height;
        for (start, end, f) in self.runs(row) {
            let name = &self.layout.fields()[f].name;
            let w = ui
                .painter()
                .layout_no_wrap(name.clone(), font.clone(), tokens.colors.text)
                .size()
                .x;
            if w + 4.0 > self.run_width(start, end) {
                h = h.max((w + 8.0).min(st.name_height_max));
            }
        }
        h
    }

    /// A box under each run of a field's cells with the field's name: across where it fits, else upwards, cut
    /// to the band.
    fn paint_names(&self, ui: &Ui, tokens: &Tokens, rect: Rect, row: Row, lit: Option<usize>) {
        let st = self.style;
        let painter = ui.painter();
        let top = rect.top() + st.number_height + st.cell.y + 2.0;
        for (start, end, f) in self.runs(row) {
            let left = rect.left() + self.cell_x(start) + 1.0;
            let band = Rect::from_min_size(
                pos2(left, top),
                vec2(self.run_width(start, end), rect.bottom() - top - 2.0),
            );
            let field = &self.layout.fields()[f];
            let tint = if lit == Some(f) {
                st.tint_highlight
            } else {
                st.tint
            };
            let (ink, fill) = look::kind_colors(tokens, field.kind, tint);
            let radius = f32::from(tokens.radius.s);
            painter.rect_filled(band, radius, fill);
            if lit == Some(f) {
                painter.rect_stroke(
                    band,
                    radius,
                    Stroke::new(1.5, tokens.colors.focus),
                    StrokeKind::Inside,
                );
            }
            let whole =
                painter.layout_no_wrap(field.name.clone(), look::mono_small(tokens, st.scale), ink);
            if whole.size().x + 4.0 <= band.width() {
                let at = pos2(band.center().x - whole.size().x * 0.5, top + 1.0);
                painter.galley(at, whole, ink);
                continue;
            }
            let mut job = egui::text::LayoutJob::simple_singleline(
                field.name.clone(),
                look::mono_small(tokens, st.scale),
                ink,
            );
            job.wrap.max_width = band.height() - 4.0;
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let galley = painter.layout_job(job);
            // Turned a quarter left about its top-left corner, it reads upwards from the band's bottom.
            let at = pos2(band.center().x - galley.size().y * 0.5, band.bottom() - 2.0);
            painter.add(
                egui::epaint::TextShape::new(at, galley, ink)
                    .with_angle(-std::f32::consts::FRAC_PI_2),
            );
        }
    }
}

/// A word as `0x` hex digits, `_` every four.
fn word_text(v: u64, width: usize) -> String {
    let digits = format!("{v:0w$x}", w = width / 4);
    let mut out = String::from("0x");
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 4 == 0 {
            out.push('_');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Field, Span};

    #[test]
    fn words_read_as_numbers_in_both_orders() {
        let bytes = [0x0d, 0x2c, 0x00, 0x00];
        let lsb = Layout::new(
            BitOrder::LsbFirst,
            vec![Field::new("a", Kind::Value, Span::new(0, 32))],
        )
        .unwrap();
        let reg = BitRegister::new(&lsb, &bytes);
        assert_eq!(reg.word_value(0), Some(0x2c0d), "little endian");
        assert_eq!(reg.bit_of(0, 0), 0);
        let msb = Layout::new(
            BitOrder::MsbFirst,
            vec![Field::new("a", Kind::Value, Span::new(0, 32))],
        )
        .unwrap();
        let reg = BitRegister::new(&msb, &bytes);
        assert_eq!(reg.word_value(0), Some(0x0d2c_0000), "big endian");
        assert_eq!(reg.word_value(1), None, "no second word");
    }

    #[test]
    fn word_text_groups_by_four() {
        assert_eq!(word_text(0x2c0d, 32), "0x0000_2c0d");
        assert_eq!(word_text(0xab, 8), "0xab");
    }
}
