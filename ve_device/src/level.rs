//! A level as a bar with its peak, held mark and limit.

use std::ops::RangeInclusive;

use egui::{
    Align2, CornerRadius, Rect, Response, Sense, Stroke, TextStyle, Ui, Widget, WidgetInfo,
    WidgetType, pos2, vec2,
};
use ve_i18n::t;
use ve_theme::Tokens;

/// Height of a [`LevelBar`] without its scale, points.
pub const LEVEL_HEIGHT: f32 = 14.0;
/// How strong the peak's fill is beside the level's.
const PEAK_ALPHA: f32 = 0.4;

/// A level at one moment, in the bar's unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The level itself, such as the RMS.
    pub value: f32,
    /// The short peak above it, drawn lighter.
    pub peak: Option<f32>,
    /// The highest peak so far, drawn as a line.
    pub held: Option<f32>,
}

/// A level on a scale: the level filled, its peak lighter behind it, a line at the highest peak and one at the limit.
/// Put the numbers beside it as [`Reading`](crate::Reading)s: the bar alone is for the eye.
pub struct LevelBar<'a> {
    name: &'a str,
    level: Option<Level>,
    range: RangeInclusive<f32>,
    unit: &'a str,
    limit: Option<f32>,
    marks: &'a [f32],
    width: Option<f32>,
}

impl<'a> LevelBar<'a> {
    /// The bar of `level` (`None`: nothing measured, an empty track) called `name`, over `range` in `unit`.
    pub fn new(
        name: &'a str,
        level: Option<Level>,
        range: RangeInclusive<f32>,
        unit: &'a str,
    ) -> Self {
        Self {
            name,
            level,
            range,
            unit,
            limit: None,
            marks: &[],
            width: None,
        }
    }

    /// A red line where the signal is too high, such as full scale.
    pub fn limit(mut self, limit: f32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// The numbers written under the bar; none leaves the scale out.
    pub fn marks(mut self, marks: &'a [f32]) -> Self {
        self.marks = marks;
        self
    }

    /// The bar's width, points; all there is without it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Where `value` lies on the bar, 0..=1; not a number and an empty range lie at the start.
    fn share(&self, value: f32) -> f32 {
        let share = (value - self.range.start()) / (self.range.end() - self.range.start());
        if share.is_nan() {
            0.0
        } else {
            share.clamp(0.0, 1.0)
        }
    }

    /// The numbers under `bar`, the outer ones kept inside its ends.
    fn paint_marks(&self, ui: &Ui, bar: Rect) {
        let color = Tokens::of_ui(ui).colors.text_muted;
        let font = TextStyle::Small.resolve(ui.style());
        for mark in self.marks {
            let text = format!("{mark}").replacen('-', "−", 1);
            let galley = ui.painter().layout_no_wrap(text, font.clone(), color);
            let half = galley.size().x / 2.0;
            let x = (bar.left() + bar.width() * self.share(*mark))
                .min(bar.right() - half)
                .max(bar.left() + half);
            let at = Align2::CENTER_TOP.anchor_size(pos2(x, bar.bottom()), galley.size());
            ui.painter().galley(at.min, galley, color);
        }
    }
}

impl Widget for LevelBar<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let scale = if self.marks.is_empty() {
            0.0
        } else {
            ui.text_style_height(&TextStyle::Small)
        };
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, response) =
            ui.allocate_exact_size(vec2(width, LEVEL_HEIGHT + scale), Sense::hover());
        response.widget_info(|| {
            let value = self
                .level
                .map_or_else(|| t!("no-value"), |l| format!("{:.1}", l.value));
            let label = t!("level", name = self.name, value = value, unit = self.unit);
            WidgetInfo::labeled(WidgetType::ProgressIndicator, true, label.trim_end())
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let bar = Rect::from_min_size(rect.min, vec2(width, LEVEL_HEIGHT));
        let radius = CornerRadius::same(t.radius.s);
        let accent = t.colors.accent;
        let x = |value: f32| bar.left() + bar.width() * self.share(value);
        let fill = |to: f32, color| {
            let part = Rect::from_min_max(bar.min, pos2(x(to), bar.bottom()));
            ui.painter()
                .with_clip_rect(part.intersect(ui.clip_rect()))
                .rect_filled(bar, radius, color);
        };
        let line = |at: f32, color| {
            let at = x(at).min(bar.right() - t.stroke.thick / 2.0);
            ui.painter()
                .vline(at, bar.y_range(), Stroke::new(t.stroke.thick, color));
        };
        ui.painter()
            .rect_filled(bar, radius, t.colors.surface_raised);
        if let Some(level) = self.level {
            if let Some(peak) = level.peak {
                fill(peak, accent.gamma_multiply(PEAK_ALPHA));
            }
            fill(level.value, accent);
        }
        if let Some(limit) = self.limit {
            line(limit, t.colors.crit);
        }
        if let Some(held) = self.level.and_then(|l| l.held) {
            line(held, accent);
        }
        self.paint_marks(ui, bar);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_off_the_scale_stays_on_the_bar() {
        let bar = LevelBar::new("L", None, -90.0..=0.0, "dBFS");
        assert_eq!(bar.share(-45.0), 0.5);
        assert_eq!(bar.share(6.0), 1.0);
        assert_eq!(bar.share(f32::NEG_INFINITY), 0.0, "digital silence");
        assert_eq!(bar.share(f32::NAN), 0.0);
        assert_eq!(LevelBar::new("L", None, 0.0..=0.0, "").share(0.0), 0.0);
    }
}
