//! The field table and the legend (BITS-4): one row per field with its first bit, its bits, its name, its value
//! (typed in when the view edits) and its type; the kinds a layout uses with their colours.

use std::fmt::Debug;
use std::hash::Hash;

use egui::{
    Checkbox, ComboBox, Grid, Id, Key, Rect, Response, RichText, Sense, Stroke, StrokeKind,
    TextEdit, Ui, vec2,
};
use ve_theme::Tokens;

use crate::layout::{Interp, Layout, NUMBER_BITS_MAX, bits_text};
use crate::look::{self, BitStyle, BitsResponse, Buf, Edit, Hover};

/// Widest field whose bits the table spells out; a wider one shows its width.
pub const CHIP_BITS_MAX: usize = 64;

/// One row per field: first bit, bits, name (indented by depth), value, type and note.
///
/// With [`Self::editable`] a number is typed in (decimal, `0x`, `0b`; Enter sets it, Esc drops it), a flag is a
/// check box and an enum a drop-down; a read-only field's control is disabled and says why. Hovering a row lights
/// up the field in every view with the same [`Self::id_salt`].
#[must_use = "call .show(ui)"]
pub struct FieldTable<'a> {
    layout: &'a Layout,
    buf: Buf<'a>,
    salt: Id,
    style: BitStyle,
    highlight: Option<usize>,
}

impl<'a> FieldTable<'a> {
    /// A table of `bytes`, read-only.
    pub fn new(layout: &'a Layout, bytes: &'a [u8]) -> Self {
        Self::with(layout, Buf::Shown(bytes))
    }

    /// A table whose values can be typed in; [`BitsResponse::edit`] says what changed.
    pub fn editable(layout: &'a Layout, bytes: &'a mut [u8]) -> Self {
        Self::with(layout, Buf::Edited(bytes))
    }

    pub(crate) fn with(layout: &'a Layout, buf: Buf<'a>) -> Self {
        Self {
            layout,
            buf,
            salt: Id::new("ve_bits"),
            style: BitStyle::default(),
            highlight: None,
        }
    }

    /// Views with the same salt light up each other's hovered field.
    pub fn id_salt(mut self, salt: impl Hash + Debug) -> Self {
        self.salt = Id::new(salt);
        self
    }

    /// Sizes and tints; the table uses the tints.
    pub fn style(mut self, style: BitStyle) -> Self {
        self.style = style;
        self
    }

    /// Lights up field `field`, as a hover elsewhere in the app would.
    pub fn highlight(mut self, field: Option<usize>) -> Self {
        self.highlight = field;
        self
    }

    /// Draws the table.
    pub fn show(mut self, ui: &mut Ui) -> BitsResponse {
        let tokens = Tokens::of_ui(ui);
        self.style = self.style.resolved();
        let scale = self.style.scale;
        ui.scope(|ui| {
            look::scale_ui(ui, scale);
            self.grid(ui, &tokens)
        })
        .inner
    }

    fn grid(&mut self, ui: &mut Ui, tokens: &Tokens) -> BitsResponse {
        let scale = self.style.scale;
        let key = look::link_key(self.salt);
        let id = ui.id().with(("ve_bits::table", self.salt));
        let lit = self.highlight.or(look::hovered(ui.ctx(), key).field);
        let row_fill = tokens.colors.hover;
        let grid = Grid::new(id)
            .num_columns(5)
            .spacing([tokens.space.l * scale, tokens.space.xs * scale])
            .with_row_color(move |row, _| (lit.map(|f| f + 1) == Some(row)).then_some(row_fill))
            .show(ui, |ui| {
                let mut now = None;
                let mut edit = None;
                let muted = tokens.colors.text_muted;
                for h in ["bit", "bits", "field", "value", "type"] {
                    ui.label(RichText::new(h).strong().color(muted));
                }
                ui.end_row();
                for i in 0..self.layout.fields().len() {
                    let (hovered, e) = self.row(ui, tokens, id, i, lit == Some(i));
                    if hovered {
                        now = Some(Hover {
                            field: Some(i),
                            bit: None,
                        });
                    }
                    edit = edit.or(e);
                    ui.end_row();
                }
                (now, edit)
            });
        let (now, edit) = grid.inner;
        let response = grid.response;
        look::report(ui, key, id, now);
        BitsResponse {
            response,
            hovered: now.and_then(|h| h.field),
            edit,
        }
    }

    /// Row `i`; whether the pointer is on it, and the edit made.
    fn row(
        &mut self,
        ui: &mut Ui,
        tokens: &Tokens,
        id: Id,
        i: usize,
        lit: bool,
    ) -> (bool, Option<Edit>) {
        let layout = self.layout;
        let f = &layout.fields()[i];
        let muted = tokens.colors.text_muted;
        let spans: Vec<String> = f
            .spans
            .iter()
            .map(|s| format!("bits {} to {}", s.start, s.end() - 1))
            .collect();
        let at = ui
            .label(
                RichText::new(f.first_bit().to_string())
                    .monospace()
                    .color(muted),
            )
            .on_hover_text(format!("{} bits: {}", f.width(), spans.join(", then ")));
        let tint = if lit {
            self.style.tint_highlight
        } else {
            self.style.tint
        };
        let chip = chip(
            ui,
            tokens,
            layout,
            self.buf.bytes(),
            i,
            (tint, self.style.scale),
            lit,
        );
        let name = ui
            .horizontal(|ui| {
                ui.add_space(f.depth as f32 * tokens.space.l * self.style.scale);
                ui.label(&f.name)
            })
            .inner
            .on_hover_text(f.kind.about());
        let (value, edit) = self.value_cell(ui, tokens, id, i, name.id);
        let mut note = f.ty.clone();
        if let Some(n) = &f.note {
            if !note.is_empty() {
                note.push_str(" · ");
            }
            note.push_str(n);
        }
        let ty = ui.label(RichText::new(note).color(muted));
        let hovered = [at, chip, name, value, ty].iter().any(Response::hovered);
        (hovered, edit)
    }

    /// The value: a label, or the control that edits it.
    fn value_cell(
        &mut self,
        ui: &mut Ui,
        tokens: &Tokens,
        id: Id,
        i: usize,
        name: Id,
    ) -> (Response, Option<Edit>) {
        let layout = self.layout;
        let f = &layout.fields()[i];
        let bytes = self.buf.bytes();
        let shown = layout.display(i, bytes);
        let tip = value_tooltip(layout, bytes, i, self.buf.editable());
        if !self.buf.editable() || !f.interp.is_number() {
            let r = ui
                .label(RichText::new(shown).monospace())
                .on_hover_text(tip);
            return (r, None);
        }
        let raw = layout.raw(i, bytes);
        let why_not = match (&raw, f.read_only_reason()) {
            (Err(e), _) => Some(e.to_string()),
            (Ok(_), Some(why)) => Some(format!("read-only: {why}")),
            (Ok(_), None) => None,
        };
        let enabled = why_not.is_none();
        let why = why_not.as_deref().unwrap_or_default();
        let before = bytes.to_vec();
        let mut set = None;
        let r = match &f.interp {
            Interp::Bool => {
                let mut on = raw.as_ref().is_ok_and(|v| *v != 0);
                let r = ui
                    .add_enabled(enabled, Checkbox::new(&mut on, shown))
                    .on_disabled_hover_text(why);
                if r.changed() {
                    set = Some(u64::from(on));
                }
                r
            }
            Interp::Enum(names) => {
                let current = raw.as_ref().ok().copied();
                ui.add_enabled_ui(enabled, |ui| {
                    ComboBox::from_id_salt(id.with(("enum", i)))
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for (v, n) in names {
                                if ui.selectable_label(current == Some(*v), n).clicked() {
                                    set = Some(*v);
                                }
                            }
                        })
                        .response
                })
                .inner
                .on_disabled_hover_text(why)
            }
            _ => self
                .text_cell(ui, tokens, id, i, why_not.as_deref(), &mut set)
                .labelled_by(name),
        };
        let r = if enabled { r.on_hover_text(tip) } else { r };
        let edit = set.and_then(|v| {
            let bytes = self.buf.bytes_mut()?;
            layout.set_raw(i, bytes, v).ok()?;
            let shown = layout.display(i, bytes);
            (bytes != before.as_slice()).then(|| Edit {
                before,
                label: format!("Set {} to {shown}", f.name),
                field: Some(i),
            })
        });
        (r, edit)
    }

    /// A number typed in: kept as typed while focused, set on Enter or a click away, dropped on Esc; a wrong
    /// one stays with its message under it.
    fn text_cell(
        &self,
        ui: &mut Ui,
        tokens: &Tokens,
        id: Id,
        i: usize,
        why_not: Option<&str>,
        set: &mut Option<u64>,
    ) -> Response {
        let layout = self.layout;
        let text_id = id.with(("text", i));
        let err_id = id.with(("error", i));
        let current = layout
            .edit_text(i, self.buf.bytes())
            .unwrap_or_else(|_| "--".to_owned());
        let mut text: String = ui.data(|d| d.get_temp(text_id)).unwrap_or(current);
        let font = look::mono(tokens, self.style.scale);
        let char_w = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
        let chars = edit_chars(&layout.fields()[i].interp, layout.fields()[i].width());
        ui.vertical(|ui| {
            let r = ui
                .add_enabled(
                    why_not.is_none(),
                    TextEdit::singleline(&mut text)
                        .font(font)
                        .desired_width(chars as f32 * char_w),
                )
                .on_disabled_hover_text(why_not.unwrap_or_default());
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(text_id, text.clone()));
            }
            if r.lost_focus() {
                if ui.input(|inp| inp.key_pressed(Key::Escape)) {
                    ui.data_mut(|d| {
                        d.remove::<String>(text_id);
                        d.remove::<String>(err_id);
                    });
                } else {
                    match layout.parse(i, &text) {
                        Ok(v) => {
                            *set = Some(v);
                            ui.data_mut(|d| {
                                d.remove::<String>(text_id);
                                d.remove::<String>(err_id);
                            });
                        }
                        Err(e) => {
                            ui.data_mut(|d| {
                                d.insert_temp(text_id, text.clone());
                                d.insert_temp(err_id, e.to_string());
                            });
                        }
                    }
                }
            }
            if let Some(err) = ui.data(|d| d.get_temp::<String>(err_id)) {
                ui.label(RichText::new(err).color(tokens.colors.warn));
            }
            r
        })
        .inner
    }
}

/// Characters an edit box of a field needs.
fn edit_chars(interp: &Interp, width: usize) -> usize {
    let decimal = (width as f32 * std::f32::consts::LOG10_2).ceil() as usize;
    let n = match interp {
        Interp::Signed => decimal + 1,
        Interp::Bits => width.div_ceil(4) + 2,
        _ => decimal,
    };
    n.max(3) + 1
}

/// The value's tooltip: the number in hex and binary, the names of an enum, how to type one in.
fn value_tooltip(layout: &Layout, bytes: &[u8], i: usize, editable: bool) -> String {
    let f = &layout.fields()[i];
    let width = f.width();
    let mut lines = Vec::new();
    match layout.raw(i, bytes) {
        Ok(raw) if width <= NUMBER_BITS_MAX => lines.push(format!(
            "{raw} = {} = 0b{raw:0width$b}",
            bits_text(raw, width.max(9))
        )),
        Ok(_) => {}
        Err(e) => lines.push(e.to_string()),
    }
    if let Interp::Enum(names) = &f.interp {
        let list: Vec<String> = names.iter().map(|(v, n)| format!("{v} {n}")).collect();
        lines.push(format!("values: {}", list.join(", ")));
    }
    if editable && f.interp.is_number() && f.read_only_reason().is_none() {
        lines.push("type a number (decimal, 0x, 0b); Enter sets it, Esc drops it".to_owned());
    }
    lines.join("\n")
}

/// The field's bits on its kind's colour, grouped by span and by eight.
fn chip(
    ui: &mut Ui,
    tokens: &Tokens,
    layout: &Layout,
    bytes: &[u8],
    i: usize,
    (tint, scale): (f32, f32),
    lit: bool,
) -> Response {
    let f = &layout.fields()[i];
    let text = if f.width() > CHIP_BITS_MAX {
        format!("{} bits", f.width())
    } else {
        let groups: Vec<String> = f
            .spans
            .iter()
            .map(|s| {
                let mut g = String::new();
                for (n, bit) in (s.start..s.end()).enumerate() {
                    if n > 0 && n % 8 == 0 {
                        g.push(' ');
                    }
                    g.push(match layout.bit(bit, bytes) {
                        Some(true) => '1',
                        Some(false) => '0',
                        None => '·',
                    });
                }
                g
            })
            .collect();
        groups.join(" ")
    };
    let (ink, fill) = look::kind_colors(tokens, f.kind, tint);
    let galley = ui
        .painter()
        .layout_no_wrap(text, look::mono(tokens, scale), ink);
    let pad = vec2(tokens.space.s, tokens.space.xs * 0.5) * scale;
    let (rect, r) = ui.allocate_exact_size(galley.size() + 2.0 * pad, Sense::hover());
    let radius = f32::from(tokens.radius.s);
    ui.painter().rect_filled(rect, radius, fill);
    if lit {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.5, tokens.colors.focus),
            StrokeKind::Inside,
        );
    }
    ui.painter().galley(rect.min + pad, galley, ink);
    r.on_hover_text(format!("{} ({})", f.kind.name(), f.kind.about()))
}

/// The kinds a layout uses, each a swatch and its name; the tooltip says what it holds.
#[must_use = "call .show(ui)"]
pub struct Legend<'a> {
    layout: &'a Layout,
    style: BitStyle,
}

impl<'a> Legend<'a> {
    /// The legend of `layout`.
    pub fn new(layout: &'a Layout) -> Self {
        Self {
            layout,
            style: BitStyle::default(),
        }
    }

    /// Tints and scale.
    pub fn style(mut self, style: BitStyle) -> Self {
        self.style = style;
        self
    }

    /// Draws the legend.
    pub fn show(self, ui: &mut Ui) -> Response {
        let tokens = Tokens::of_ui(ui);
        let st = self.style.resolved();
        ui.horizontal_wrapped(|ui| {
            look::scale_ui(ui, st.scale);
            for kind in self.layout.kinds() {
                let (ink, fill) = look::kind_colors(&tokens, kind, st.tint_highlight);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens.space.s * st.scale;
                    let side = tokens.type_scale.body.size * 0.8 * st.scale;
                    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
                    swatch(ui, rect, fill, ink, f32::from(tokens.radius.s));
                    ui.label(kind.name())
                })
                .response
                .on_hover_text(kind.about());
                ui.add_space(tokens.space.m * st.scale);
            }
        })
        .response
    }
}

fn swatch(ui: &Ui, rect: Rect, fill: egui::Color32, ink: egui::Color32, radius: f32) {
    ui.painter().rect_filled(rect, radius, fill);
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.0, ink), StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_boxes_fit_the_widest_value() {
        assert_eq!(edit_chars(&Interp::Unsigned, 8), 4, "255 and a spare");
        assert_eq!(edit_chars(&Interp::Signed, 16), 7, "-32768 and a spare");
        assert_eq!(edit_chars(&Interp::Unsigned, 64), 21);
        assert_eq!(
            edit_chars(&Interp::Bits, 32),
            11,
            "0x and 8 digits and a spare"
        );
    }
}
