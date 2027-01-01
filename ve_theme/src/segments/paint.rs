//! A laid out control on the screen: its ground, marks, lines and content, and the clicks it takes.

use egui::emath::GuiRounding as _;
use egui::{
    Button, Color32, CornerRadius, DragValue, Id, Painter, Popup, Pos2, Rect, Response, Role,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::layout::{CARET, Cell, GAP, LINE, Layout, Measures};
use super::{
    Item, Kind, Place, SegmentLook, SegmentValue, Segments, SegmentsResponse, picture, sense_of,
};
use crate::motion::{self, Glide};

/// The underline's height under what is on.
pub(crate) const UNDERLINE: f32 = 2.0;
/// How much of a segment's height stays free around the ground of what is on: several that are on beside each other do
/// not become one block.
const ON_INSET: f32 = 0.1;
/// The keyboard focus's ring.
const FOCUS: f32 = 1.5;
/// How far a picture shrinks while pressed.
const PRESSED: f32 = 0.88;
/// The corners of a control on its own.
const RADIUS: u8 = 3;

/// What the pointer and the keyboard do to a segment, each 0 to 1.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Touch {
    pub hover: f32,
    pub press: f32,
}

impl Touch {
    /// The touch of `r`, pressed too while `open`; none where it is off (`enabled` false).
    pub fn of(ui: &Ui, r: &Response, open: bool, enabled: bool) -> Self {
        let down = r.is_pointer_button_down_on() || open;
        Self {
            hover: motion::fade(ui, r.id.with("hover"), enabled && r.hovered()),
            press: motion::fade(ui, r.id.with("press"), enabled && down),
        }
    }

    /// The ground it gives: clear, the hover fill, the pressed fill.
    pub fn ground(self, look: &SegmentLook) -> Color32 {
        look.hover
            .gamma_multiply(self.hover)
            .lerp_to_gamma(look.press, self.press)
    }

    /// `rest` turning into the full ink under the pointer.
    pub fn ink(self, look: &SegmentLook, rest: Color32) -> Color32 {
        rest.lerp_to_gamma(look.ink, self.hover.max(self.press))
    }

    /// The scale of a picture under it.
    pub fn scale(self) -> f32 {
        1.0 + (PRESSED - 1.0) * self.press
    }
}

/// The tint and underline of a key that is lit in a colour of its own, over `rect`, at `strength` 0 to 1.
pub(crate) fn paint_mark(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    (tint, line): (Color32, Color32),
    strength: f32,
) {
    if strength <= 0.0 {
        return;
    }
    painter.rect_filled(rect, radius, tint.gamma_multiply(strength));
    let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - UNDERLINE), rect.max);
    painter.rect_filled(foot, 0.0, line.gamma_multiply(strength));
}

/// The ground of what is on, inside `rect`, at `strength` 0 to 1.
pub(crate) fn paint_on(painter: &Painter, rect: Rect, color: Color32, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let inside = rect.shrink((rect.height() * ON_INSET).round());
    painter.rect_filled(inside, RADIUS, color.gamma_multiply(strength));
}

/// A vertical line `LINE` wide with its left edge at `x`.
pub(crate) fn paint_line(painter: &Painter, x: f32, (top, bottom): (f32, f32), color: Color32) {
    let rect = Rect::from_min_max(pos2(x, top), pos2(x + LINE, bottom));
    painter.rect_filled(rect, 0.0, color);
}

/// The ring of the keyboard focus inside `rect`.
pub(crate) fn paint_focus(painter: &Painter, rect: Rect, radius: CornerRadius, color: Color32) {
    painter.rect_stroke(rect, radius, Stroke::new(FOCUS, color), StrokeKind::Inside);
}

/// What a control being shown draws with.
struct Pen<'a> {
    ui: &'a Ui,
    painter: &'a Painter,
    look: &'a SegmentLook,
    measures: Measures,
    id: Id,
    /// The control.
    rect: Rect,
    place: Place,
}

impl Pen<'_> {
    /// The corners of `cell`: the control's own where it touches them.
    fn corners(&self, cell: Rect) -> CornerRadius {
        if self.place != Place::Own {
            return CornerRadius::ZERO;
        }
        let inner = RADIUS - 1;
        let left = if cell.left() <= self.rect.left() + LINE {
            inner
        } else {
            0
        };
        let right = if cell.right() >= self.rect.right() - LINE {
            inner
        } else {
            0
        };
        CornerRadius {
            nw: left,
            sw: left,
            ne: right,
            se: right,
        }
    }
}

impl<K: Clone + PartialEq> Segments<K> {
    pub(super) fn show_laid_out(
        self,
        ui: &Ui,
        painter: &Painter,
        (min, auto_id): (Pos2, Id),
        (layout, look): (&Layout, &SegmentLook),
    ) -> SegmentsResponse<K> {
        let min = min.round_to_pixels(painter.pixels_per_point());
        let rect = Rect::from_min_size(min, layout.size);
        let pen = Pen {
            ui,
            painter,
            look,
            measures: layout.measures,
            id: self
                .id_salt
                .map_or(auto_id, |salt| ui.scope_id().with(salt)),
            rect,
            place: self.place,
        };
        let mut out = SegmentsResponse {
            picked: None,
            value: None,
            response: ui.interact(rect, pen.id, Sense::hover()),
            segments: Vec::with_capacity(layout.cells.len()),
        };
        let radius = CornerRadius::same(RADIUS);
        if self.place == Place::Own {
            painter.rect_filled(rect, radius, look.well);
        }
        self.paint_choice_marks(&pen, &layout.cells);
        for (n, cell) in layout.cells.iter().enumerate() {
            self.show_cell(&pen, n, cell, &mut out);
        }
        self.paint_lines(&pen, &layout.cells);
        if self.place == Place::Own {
            let edge = Stroke::new(LINE, look.edge);
            painter.rect_stroke(rect, radius, edge, StrokeKind::Inside);
        }
        for (_, r) in out.segments.iter().filter(|(_, r)| crate::shows_focus(r)) {
            paint_focus(painter, r.rect, pen.corners(r.rect), look.focus);
        }
        out
    }

    /// The mark of each choice, gliding to its pick.
    fn paint_choice_marks(&self, pen: &Pen<'_>, cells: &[Cell]) {
        for (i, section) in self.sections.iter().enumerate() {
            let picked = cells.iter().find(|c| {
                c.section == i
                    && section.kind == Kind::Choice
                    && !c.list
                    && section.items[c.item].on
            });
            let Some(cell) = picked else { continue };
            let target = cell.rect.translate(pen.rect.min.to_vec2());
            let mark = Glide::new(pen.id.with(("mark", i)))
                .within(pen.rect.min)
                .rect(pen.ui, target);
            let look = pen.look;
            let is_off = section.items[cell.item].segment.off.is_some();
            // What is off stays marked, but never as something to act on: its content is faint and hatched.
            let color = if pen.ui.is_enabled() && !is_off {
                look.on
            } else {
                look.press
            };
            paint_on(pen.painter, mark, color, 1.0);
        }
    }

    /// The lines between the segments, between the sections, and at a bar piece's ends.
    fn paint_lines(&self, pen: &Pen<'_>, cells: &[Cell]) {
        let (look, rect) = (pen.look, pen.rect);
        let own = self.place == Place::Own;
        let full = (rect.top(), rect.bottom());
        let inset = pen.measures.line_inset;
        let short = (rect.top() + inset, rect.bottom() - inset);
        for pair in cells.windows(2) {
            let [a, b] = pair else { continue };
            let x = rect.left() + b.rect.left();
            if a.section == b.section {
                paint_line(pen.painter, x, short, look.line);
            } else {
                let color = if own { look.edge } else { look.line };
                paint_line(pen.painter, x - LINE, full, color);
            }
        }
        if let Place::Bar { left_line, .. } = self.place {
            paint_line(pen.painter, rect.right() - LINE, full, look.line);
            if left_line {
                paint_line(pen.painter, rect.left(), full, look.line);
            }
        }
    }

    /// One segment: its ground, its content, its clicks.
    fn show_cell(&self, pen: &Pen<'_>, n: usize, cell: &Cell, out: &mut SegmentsResponse<K>) {
        let section = &self.sections[cell.section];
        let item = &section.items[cell.item];
        let seg = &item.segment;
        let rect = cell.rect.translate(pen.rect.min.to_vec2());
        // A choice that became a menu opens also where its pick is off.
        let enabled = pen.ui.is_enabled() && (seg.off.is_none() || cell.list);
        let kind = if cell.list { Kind::Menu } else { section.kind };
        let id = pen.id.with(n);
        if let (Some(value), true) = (&item.value, enabled) {
            let (r, changed) = show_value(pen, rect, id, (item, value));
            if let Some(v) = changed {
                out.value = Some((item.key.clone(), v));
            }
            out.segments.push((item.key.clone(), r));
            return;
        }
        let sense = if enabled {
            sense_of(kind)
        } else {
            Sense::hover()
        };
        let r = pen.ui.interact(rect, id, sense);
        r.widget_info(|| info_of(kind, enabled, item));
        let open = seg.open || Popup::is_id_open(pen.ui.ctx(), Popup::default_response_id(&r));
        let touch = if kind == Kind::Label {
            Touch::default()
        } else {
            Touch::of(pen.ui, &r, open, enabled)
        };
        let corners = pen.corners(rect);
        let look = pen.look;
        let holds = matches!(kind, Kind::Choice | Kind::Toggle);
        let on = motion::fade(pen.ui, id.with("on"), holds && item.on);
        let ground = touch.ground(look);
        // The mark of a choice lies under its segments: this ground would cover it, and the ink fits the mark.
        let ground = if kind == Kind::Choice {
            ground.gamma_multiply(1.0 - on)
        } else {
            ground
        };
        pen.painter.rect_filled(rect, corners, ground);
        if kind == Kind::Toggle {
            let color = if enabled { look.on } else { look.press };
            paint_on(pen.painter, rect, color, on);
        }
        let ink = match kind {
            _ if !enabled => look.ink_off.lerp_to_gamma(look.on_ink_off(), on),
            Kind::Label => look.ink,
            Kind::Choice | Kind::Toggle => {
                let rest = if seg.held_back {
                    look.ink_rest
                } else {
                    touch.ink(look, look.ink_rest)
                };
                rest.lerp_to_gamma(look.on_ink(seg.held_back), on)
            }
            _ if seg.held_back => look.ink_rest,
            Kind::Action | Kind::Menu | Kind::Value => touch.ink(look, look.ink_act),
        };
        paint_content(pen, rect, (cell, item), (ink, touch.scale()), enabled);
        let r = if seg.has_more(cell.text_dropped || cell.list) {
            seg.card().show(r)
        } else {
            r
        };
        if cell.list {
            if let Some(key) = choice_menu(&r, &section.items) {
                out.picked = Some(key);
            }
            return;
        }
        let clicked = enabled && kind != Kind::Label && r.clicked();
        if clicked && !(kind == Kind::Choice && item.on) {
            out.picked = Some(item.key.clone());
        }
        out.segments.push((item.key.clone(), r));
    }
}

/// How a segment of `kind` reads to assistive technology.
fn info_of<K>(kind: Kind, enabled: bool, item: &Item<K>) -> WidgetInfo {
    let name = item.segment.label();
    match kind {
        Kind::Choice => WidgetInfo::selected(Role::RadioButton, enabled, item.on, name),
        Kind::Toggle => WidgetInfo::selected(Role::CheckBox, enabled, item.on, name),
        Kind::Label => WidgetInfo::labeled(Role::Label, enabled, name),
        Kind::Action | Kind::Menu | Kind::Value => WidgetInfo::labeled(Role::Button, enabled, name),
    }
}

/// The picture, text and caret of a segment, centred in `rect`; hatched where it is off.
fn paint_content<K>(
    pen: &Pen<'_>,
    rect: Rect,
    (cell, item): (&Cell, &Item<K>),
    (ink, scale): (Color32, f32),
    enabled: bool,
) {
    let picture = item.segment.picture.as_ref();
    let side = pen.measures.picture;
    let tokens = crate::Tokens::of_ui(pen.ui);
    let widths = [
        picture.map(|p| p.width(side)),
        cell.text.as_ref().map(|g| g.size().x),
        cell.caret.then_some(CARET),
    ];
    let count = widths.iter().flatten().count() as f32;
    let total = widths.iter().flatten().sum::<f32>() + GAP * (count - 1.0).max(0.0);
    let mut x = rect.center().x - total * 0.5;
    let mid = rect.center().y;
    if !enabled {
        let label = Rect::from_center_size(rect.center(), vec2(total, pen.measures.font));
        crate::paint_disabled_hatch(pen.painter, &tokens, rect, pen.corners(rect), &[label]);
    }
    if let Some(p) = picture {
        let width = p.width(side);
        let at = pos2(x + width * 0.5, mid);
        p.paint(
            pen.painter,
            &tokens,
            Rect::from_center_size(at, Vec2::splat(side * scale)),
            ink,
        );
        x += width + GAP;
    }
    if let Some(g) = &cell.text {
        let at = pos2(x, mid - g.size().y * 0.5).round_to_pixels(pen.painter.pixels_per_point());
        pen.painter.galley(at, g.clone(), ink);
        x += g.size().x + GAP;
    }
    if cell.caret {
        let faint = ink.gamma_multiply(0.75);
        picture::caret(pen.painter, pos2(x + CARET * 0.5, mid), faint);
    }
}

/// The list of a choice that became a menu; the new pick.
fn choice_menu<K: Clone>(r: &Response, items: &[Item<K>]) -> Option<K> {
    Popup::menu(r)
        .show(|ui| {
            let mut picked = None;
            for item in items {
                let seg = &item.segment;
                let entry = Button::selectable(item.on, seg.label());
                let r = seg.card().show(ui.add_enabled(seg.off.is_none(), entry));
                if r.clicked() && !item.on {
                    picked = Some(item.key.clone());
                }
            }
            picked
        })
        .and_then(|r| r.inner)
}

/// A number dragged or typed in place; its response and its new number.
fn show_value<K>(
    pen: &Pen<'_>,
    rect: Rect,
    id: Id,
    (item, value): (&Item<K>, &SegmentValue),
) -> (Response, Option<f64>) {
    let look = pen.look;
    let builder = UiBuilder::new()
        .layer_id(pen.ui.layer_id())
        .style(pen.ui.style().clone())
        .max_rect(rect);
    let mut ui = Ui::new(pen.ui.ctx().clone(), id, builder);
    ui.set_clip_rect(pen.painter.clip_rect().intersect(rect));
    let style = ui.style_mut();
    let font = look.digit_font(pen.measures.font);
    style.drag_value_text_style = egui::TextStyle::Monospace;
    style.text_styles.insert(egui::TextStyle::Monospace, font);
    style.spacing.interact_size = rect.size();
    style.spacing.button_padding = Vec2::ZERO;
    let w = &mut style.visuals.widgets;
    for (state, fill, ink) in [
        (&mut w.inactive, Color32::TRANSPARENT, look.ink_act),
        (&mut w.hovered, look.hover, look.ink),
        (&mut w.active, look.press, look.ink),
    ] {
        state.weak_bg_fill = fill;
        state.bg_fill = fill;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke.color = ink;
        state.expansion = 0.0;
        state.corner_radius = pen.corners(rect);
    }
    let mut v = value.value;
    let drag = DragValue::new(&mut v)
        .range(value.range.clone())
        .speed(value.per_point)
        .fixed_decimals(value.decimals)
        .suffix(&value.suffix);
    let r = item.segment.card().show(ui.put(rect, drag));
    ui.ctx().accesskit_node_builder(r.id, |node| {
        node.set_label(item.segment.label().to_owned());
    });
    let changed = r.changed().then_some(v);
    (r, changed)
}
