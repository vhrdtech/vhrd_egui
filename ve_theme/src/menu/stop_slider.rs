//! [`StopSlider`]: a value out of a list in order, on a rail with a tick per stop.

use egui::{Align2, Rect, Response, Sense, Ui, Widget, WidgetInfo, pos2, vec2};

use super::look::Look;
use super::say::{Say, says};
use super::steps::{arrow_steps, step_index};

const HEIGHT: f32 = 20.0;
const RAIL: f32 = 2.0;
const TICK: egui::Vec2 = vec2(2.0, 6.0);
const HANDLE_RADIUS: f32 = 6.0;
/// Room for the value at the right, points: "500 ms".
const VALUE_WIDTH: f32 = 52.0;
/// Between the rail and the value, points.
const VALUE_GAP: f32 = 6.0;

/// A slider that rests on named stops only: "256", "512", "1024". A click or a drag goes to the nearest stop, the
/// arrow keys to the next. The stop's name stands at the right in the number font.
#[must_use = "pass it to ui.add()"]
pub struct StopSlider<'a> {
    name: String,
    stop: &'a mut usize,
    stops: Vec<String>,
    value: Option<String>,
    value_width: f32,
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

    says!();
}

impl Widget for StopSlider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
        let mut part = self.say.place(ui, rect, id, Sense::click_and_drag());
        let left = rect.left() + HANDLE_RADIUS;
        let right = rect.right() - self.value_width - VALUE_GAP - HANDLE_RADIUS;
        let last = self.stops.len().saturating_sub(1);
        let x_of = |stop: usize| left + (right - left) * stop as f32 / last.max(1) as f32;
        let before = *self.stop;
        let mut stop = before.min(last);
        if part.on {
            if let Some(pos) = part.r.interact_pointer_pos() {
                part.r.request_focus();
                let along = ((pos.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0);
                stop = (along * last as f32).round() as usize;
            }
            stop = step_index(stop, arrow_steps(ui, &part.r), self.stops.len());
        }
        if stop != before {
            *self.stop = stop;
            part.r.mark_changed();
        }
        let y = rect.center().y;
        let bar = |from: f32, to: f32| {
            Rect::from_min_max(pos2(from, y - RAIL * 0.5), pos2(to, y + RAIL * 0.5))
        };
        let p = &part.painter;
        p.rect_filled(bar(left, right), 0.0, look.line);
        for i in 0..self.stops.len() {
            let tick = Rect::from_center_size(pos2(x_of(i), y), TICK);
            p.rect_filled(tick, 0.0, look.faint);
        }
        let mark = if ui.is_enabled() {
            look.primary
        } else {
            look.muted
        };
        p.rect_filled(bar(left, x_of(stop)), 0.0, mark);
        p.circle_filled(pos2(x_of(stop), y), HANDLE_RADIUS, mark);
        let name = self.stops.get(stop).cloned().unwrap_or_default();
        p.text(
            rect.right_center(),
            Align2::RIGHT_CENTER,
            self.value.as_ref().unwrap_or(&name),
            look.mono_font(look.caption_font().size),
            look.ink,
        );
        look.focus_ring(p, rect, look.tokens.radius.s, &part.r);
        part.r.widget_info(|| {
            let mut info = WidgetInfo::slider(part.on, stop as f64, &self.name);
            info.current_text_value = Some(name.clone());
            info
        });
        self.say.on(part.r, &self.name)
    }
}
