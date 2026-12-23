//! [`SplitBar`]: two sizes that share one length, as a bar with the line between them.

use std::ops::RangeInclusive;

use egui::{
    Align2, CornerRadius, CursorIcon, Rect, Response, Sense, StrokeKind, Ui, Widget, WidgetInfo,
    pos2, vec2,
};

use super::look::Look;
use super::say::{Say, says};
use super::steps::arrow_steps;

const HEIGHT: f32 = 22.0;

/// A length shared by two parts, drawn as they lie: drag the line between them, or step it with the arrow keys, one
/// unit at a time. Each part says its size.
#[must_use = "pass it to ui.add()"]
pub struct SplitBar<'a> {
    name: String,
    left: &'a mut f32,
    total: f32,
    range: RangeInclusive<f32>,
    text: [String; 2],
    say: Say,
}

impl<'a> SplitBar<'a> {
    /// `left` of `total`, kept to whole units within `range`, called `name` by assistive tools.
    pub fn new(
        name: impl Into<String>,
        left: &'a mut f32,
        total: f32,
        range: RangeInclusive<f32>,
    ) -> Self {
        Self {
            name: name.into(),
            left,
            total,
            range,
            text: Default::default(),
            say: Say::default(),
        }
    }

    /// What the two parts say: "32" and "data 117 pt".
    pub fn text(mut self, left: impl Into<String>, right: impl Into<String>) -> Self {
        self.text = [left.into(), right.into()];
        self
    }

    says!();
}

impl Widget for SplitBar<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
        let mut part = self.say.place(ui, rect, id, Sense::click_and_drag());
        let total = self.total.max(1.0);
        let before = *self.left;
        let mut left = before;
        if part.on {
            if let Some(pos) = part.r.interact_pointer_pos() {
                part.r.request_focus();
                left = ((pos.x - rect.left()) / rect.width().max(1.0) * total).round();
            }
            left += arrow_steps(ui, &part.r) as f32;
            // `max` then `min`: a range that holds nothing must not panic.
            left = left.max(*self.range.start()).min(*self.range.end());
        }
        if left != before {
            *self.left = left;
            part.r.mark_changed();
        }
        let x = rect.left() + rect.width() * (left / total).clamp(0.0, 1.0);
        let radius = look.tokens.radius.m;
        let [near, far] = [
            Rect::from_min_max(rect.min, pos2(x, rect.bottom())),
            Rect::from_min_max(pos2(x, rect.top()), rect.max),
        ];
        let p = &part.painter;
        let near_radius = CornerRadius {
            nw: radius,
            sw: radius,
            ..CornerRadius::ZERO
        };
        p.rect_filled(near, near_radius, look.wash);
        p.rect_stroke(rect, radius, look.thin(look.line), StrokeKind::Inside);
        let divider = Rect::from_center_size(
            pos2(x, rect.center().y),
            vec2(look.edge_width(), rect.height()),
        );
        p.rect_filled(divider, 0.0, look.primary);
        for (at, text) in [near, far].into_iter().zip(&self.text) {
            p.with_clip_rect(p.clip_rect().intersect(at)).text(
                at.center(),
                Align2::CENTER_CENTER,
                text,
                look.caption_font(),
                look.label,
            );
        }
        look.focus_ring(p, rect, radius, &part.r);
        part.r
            .widget_info(|| WidgetInfo::slider(part.on, f64::from(left), &self.name));
        let r = if part.on {
            part.r.on_hover_cursor(CursorIcon::ResizeHorizontal)
        } else {
            part.r
        };
        self.say.on(r, &self.name)
    }
}
