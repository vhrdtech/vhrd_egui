//! [`StopSlider`]: a value out of a list in order, on a rail with a tick per stop.

use egui::{
    Align2, Button, Id, PopupCloseBehavior, Rect, Response, RichText, Sense, Ui, Vec2, Widget,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::drop_down::drop_down;
use super::look::Look;
use super::say::{Say, says};
use super::steps::{arrow_steps, drag_handle, step_index};
use crate::segments::picture;

const HEIGHT: f32 = 20.0;
const RAIL: f32 = 2.0;
const TICK: egui::Vec2 = vec2(2.0, 6.0);
const HANDLE_RADIUS: f32 = 6.0;
/// Room for the value at the right, points: "500 ms".
const VALUE_WIDTH: f32 = 52.0;
/// Between the rail and the value, points.
const VALUE_GAP: f32 = 6.0;
/// Inside the value's button, at its ends, points.
const VALUE_PAD: f32 = 4.0;
/// Room for the caret after the value, points.
const CARET_ROOM: f32 = 14.0;

/// A slider that rests on named stops only: "256", "512", "1024".
///
/// Its handle is dragged from stop to stop, the arrow keys go to the next; a press beside the handle moves nothing. The
/// stop's name at the right, in the number font, opens the list of the stops.
#[must_use = "pass it to ui.add()"]
pub struct StopSlider<'a> {
    name: String,
    stop: &'a mut usize,
    stops: Vec<String>,
    value: Option<String>,
    value_width: f32,
    off: Vec<Option<String>>,
    say: Say,
}

impl<'a> StopSlider<'a> {
    /// A slider on `stop`, an index into `stops`, called `name` by assistive tools.
    pub fn new(
        name: impl Into<String>,
        stop: &'a mut usize,
        stops: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            stop,
            stops: stops.into_iter().map(Into::into).collect(),
            value: None,
            value_width: VALUE_WIDTH,
            off: Vec::new(),
            say: Say::default(),
        }
    }

    /// Shows `text` at the right in place of the stop's name: "4096 · 85.3 ms".
    pub fn value_text(mut self, text: impl Into<String>) -> Self {
        self.value = Some(text.into());
        self
    }

    /// The room for the text at the right in points, wide enough for every stop, so the rail keeps its length.
    pub fn value_width(mut self, width: f32) -> Self {
        self.value_width = width;
        self
    }

    /// Why a stop can't be picked now, one for each stop in order: the list shows it off with the reason.
    pub fn stops_off(mut self, why: impl IntoIterator<Item = Option<String>>) -> Self {
        self.off = why.into_iter().collect();
        self
    }

    says!();

    /// The value at the right as a button, `on` when it can be pressed, and its list; the stop picked there.
    fn value_button(
        &self,
        ui: &Ui,
        painter: &egui::Painter,
        (rect, id): (Rect, Id),
        (stop, on): (usize, bool),
    ) -> Option<usize> {
        let look = Look::of(ui);
        let sense = if on { Sense::click() } else { Sense::hover() };
        let r = ui.interact(rect, id, sense);
        let radius = look.tokens.radius.s;
        if on && r.hovered() {
            painter.rect_filled(rect, radius, look.raised);
        }
        let caret = pos2(
            rect.right() - VALUE_PAD - picture::CARET_SIDE * 0.5,
            rect.center().y,
        );
        picture::caret(painter, caret, look.muted);
        let name = self.stops.get(stop).map_or("", String::as_str);
        let shown = self.value.as_deref().unwrap_or(name);
        let font = look.mono_font(look.caption_font().size);
        painter.text(
            rect.right_center() - vec2(CARET_ROOM, 0.0),
            Align2::RIGHT_CENTER,
            shown,
            font.clone(),
            look.ink,
        );
        look.focus_ring(painter, rect, radius, &r);
        r.widget_info(|| {
            WidgetInfo::labeled(WidgetType::ComboBox, on, format!("{}: {shown}", self.name))
        });
        drop_down(ui, &r, PopupCloseBehavior::CloseOnClick, |ui| {
            let mut picked = None;
            for (i, name) in self.stops.iter().enumerate() {
                let why = self.off.get(i).and_then(Option::as_deref);
                let item = Button::selectable(i == stop, RichText::new(name).font(font.clone()));
                let item = ui.add_enabled(why.is_none(), item);
                if item.clicked() {
                    picked = Some(i);
                }
                if let Some(why) = why {
                    item.on_disabled_hover_text(why);
                }
            }
            picked
        })
        .flatten()
    }
}

impl Widget for StopSlider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
        let value_width = self.value_width + VALUE_PAD + CARET_ROOM;
        let (rail, value) = rect.split_left_right_at_x(rect.right() - value_width);
        let rail = rail.with_max_x(rail.right() - VALUE_GAP);
        let sense = Sense::focusable_noninteractive();
        // Off, the whole line is one part that says why.
        let own = if self.say.off.is_some() { rect } else { rail };
        let mut part = self.say.place(ui, own, id, sense);
        let (left, right) = (rail.left() + HANDLE_RADIUS, rail.right() - HANDLE_RADIUS);
        let last = self.stops.len().saturating_sub(1);
        let y = rail.center().y;
        let at = |stop: usize| pos2(left + (right - left) * stop as f32 / last.max(1) as f32, y);
        let before = *self.stop;
        let mut stop = before.min(last);
        if part.on {
            let handle = Rect::from_center_size(at(stop), Vec2::splat(HANDLE_RADIUS * 2.0));
            if let Some(x) = drag_handle(ui, &mut part.r, handle) {
                let along = ((x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
                stop = (along * last as f32).round() as usize;
            }
            stop = step_index(stop, arrow_steps(ui, &part.r), self.stops.len());
        }
        let button = (value, id.with("value"));
        let picked = self.value_button(ui, &part.painter, button, (stop, part.on));
        stop = picked.unwrap_or(stop);
        if stop != before {
            *self.stop = stop;
            part.r.mark_changed();
        }
        let bar = |from: f32, to: f32| {
            Rect::from_min_max(pos2(from, y - RAIL * 0.5), pos2(to, y + RAIL * 0.5))
        };
        let p = &part.painter;
        p.rect_filled(bar(left, right), 0.0, look.line);
        for i in 0..self.stops.len() {
            p.rect_filled(Rect::from_center_size(at(i), TICK), 0.0, look.faint);
        }
        let mark = if ui.is_enabled() {
            look.primary
        } else {
            look.muted
        };
        p.rect_filled(bar(left, at(stop).x), 0.0, mark);
        p.circle_filled(at(stop), HANDLE_RADIUS, mark);
        look.focus_ring(p, rail, look.tokens.radius.s, &part.r);
        part.r.widget_info(|| {
            let mut info = WidgetInfo::slider(part.on, stop as f64, &self.name);
            info.current_text_value = self.stops.get(stop).cloned();
            info
        });
        self.say.on(part.r, &self.name)
    }
}
