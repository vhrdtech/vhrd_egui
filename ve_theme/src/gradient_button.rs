//! [`GradientButton`] (THM-28): a plain button whose cover slides off along a slant on hover and reveals a
//! gradient from `primary` to `primary_2`.

use egui::{
    Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui,
    Widget, WidgetInfo, WidgetText, WidgetType, pos2,
};

use crate::Tokens;
use crate::motion::Glide;
use crate::paint::{self, Gradient, linear, rounded_rect_outline};

/// How far the cover's edge leans: its top and bottom end are this many points apart across the button.
pub const SLANT: f32 = 13.0;

/// The one main action of a view with a hover look: at rest a plain button (egui's button fill and edge); on
/// hover or focus its cover slides off to the right along a slanted edge ([`SLANT`], over the panel time) and
/// the gradient from `primary` to `primary_2` shows beneath it. Leaving slides the cover back. The label is
/// body text over the cover and `Tokens::on(primary)` over the gradient, split at the edge, AA on both.
#[must_use = "a widget does nothing until added to a Ui"]
pub struct GradientButton {
    text: String,
    tooltip: WidgetText,
    disabled_because: Option<String>,
}

impl GradientButton {
    /// A button with `text`; `tooltip` says what it does.
    pub fn new(text: impl Into<String>, tooltip: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            tooltip: tooltip.into(),
            disabled_because: None,
        }
    }

    /// Disables the button while `why` is `Some`; the tooltip then says why.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }
}

/// Where the slanted edge crosses height `y` when the cover has slid `progress` of its way; left of it the
/// gradient shows, right of it the cover.
pub fn cover_edge_x(rect: Rect, slant: f32, progress: f32, y: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    let base = rect.left() - slant + p * (rect.width() + slant);
    base + slant * (y - rect.top()) / rect.height().max(f32::EPSILON)
}

/// The part of the rounded `rect` right of the slanted edge when the cover has slid `progress` of its way
/// (0: all of it, 1: none): a convex polygon, empty when nothing is covered.
pub fn cover_polygon(rect: Rect, radius: f32, slant: f32, progress: f32) -> Vec<Pos2> {
    let p = progress.clamp(0.0, 1.0);
    let base = rect.left() - slant + p * (rect.width() + slant);
    let h = rect.height().max(f32::EPSILON);
    // Covered: x - base - slant * (y - top) / h >= 0.
    let side = |q: Pos2| q.x - base - slant * (q.y - rect.top()) / h;
    let outline = rounded_rect_outline(rect, radius);
    let mut out = Vec::with_capacity(outline.len());
    for (i, &a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            out.push(a + (b - a) * (sa / (sa - sb)));
        }
    }
    out
}

impl Widget for GradientButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let enabled = ui.is_enabled() && self.disabled_because.is_none();
        let galley = WidgetText::from(self.text.as_str()).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Button,
        );
        let spacing = ui.spacing();
        let size = (galley.size() + spacing.button_padding * 2.0).max(spacing.interact_size);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        response
            .widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, self.text.clone()));
        let on = enabled && (response.hovered() || response.has_focus());
        let p =
            Glide::new(response.id.with("gradient_button")).value(ui, if on { 1.0 } else { 0.0 });
        let (primary, primary_2) = (t.colors.primary, t.colors.primary_2);
        let radius = t.radius.s;
        let painter = ui.painter();
        let label_at = rect.center() - galley.size() / 2.0;
        let plain = ui.visuals().widgets.inactive;
        if enabled {
            if p <= 0.0 {
                painter.rect_filled(rect, radius, plain.weak_bg_fill);
            } else {
                let y = rect.center().y;
                paint::fill(
                    painter,
                    rect,
                    CornerRadius::same(radius),
                    linear(
                        Gradient::even(&[primary, primary_2]),
                        pos2(rect.left(), y),
                        pos2(rect.right(), y),
                    ),
                );
                let cover = cover_polygon(rect, f32::from(radius), SLANT, p);
                if cover.len() >= 3 {
                    painter.add(Shape::convex_polygon(
                        cover,
                        plain.weak_bg_fill,
                        Stroke::NONE,
                    ));
                }
            }
            // the plain button's edge fades as the cover leaves
            if p < 1.0 {
                painter.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(t.stroke.thin, plain.bg_stroke.color.gamma_multiply(1.0 - p)),
                    StrokeKind::Inside,
                );
            }
            if response.is_pointer_button_down_on() {
                painter.rect_filled(rect, radius, Color32::from_black_alpha(48));
            }
            if response.has_focus() {
                painter.rect_stroke(
                    rect.expand(t.stroke.thin),
                    radius,
                    Stroke::new(t.stroke.thick, t.colors.focus),
                    StrokeKind::Outside,
                );
            }
            // the label in two inks, split where the edge crosses its middle
            let split = cover_edge_x(rect, SLANT, p, rect.center().y);
            let lit = Rect::from_min_max(rect.min, pos2(split.min(rect.right()), rect.bottom()));
            let covered = Rect::from_min_max(pos2(split.max(rect.left()), rect.top()), rect.max);
            if lit.width() > 0.0 {
                painter
                    .with_clip_rect(lit.intersect(painter.clip_rect()))
                    .galley(label_at, galley.clone(), t.on(primary));
            }
            if covered.width() > 0.0 {
                painter
                    .with_clip_rect(covered.intersect(painter.clip_rect()))
                    .galley(label_at, galley, t.colors.text);
            }
        } else {
            painter.rect_filled(rect, radius, t.colors.surface_raised);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(t.stroke.thin, t.colors.line),
                StrokeKind::Inside,
            );
            painter.galley(label_at, galley, t.colors.text_muted);
        }
        match self.disabled_because {
            Some(why) => response.on_hover_text(why),
            None => response.on_hover_text(self.tooltip),
        }
    }
}

/// The gallery's samples: the button, and one that says why it is off.
pub(crate) fn gallery(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add(GradientButton::new(
            "Deploy",
            "Gradient button: hover it, the cover slides off along a slant (THM-28)",
        ));
        ui.add(
            GradientButton::new("Deploy", "Gradient button, off")
                .disabled_because(Some("nothing to deploy: the build is empty")),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{AA_TEXT, contrast};
    use egui::vec2;

    /// The label colour is one colour, AA on the gradient's two ends and everything between.
    #[test]
    fn label_is_aa_across_the_gradient() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let (a, b) = (t.colors.primary, t.colors.primary_2);
            let ink = t.on(a);
            for i in 0..=10 {
                let c = a.lerp_to_gamma(b, i as f32 / 10.0);
                let r = contrast(ink, c);
                assert!(r >= AA_TEXT, "{name}: step {i} is {r:.2}");
            }
            assert!(contrast(ink, b) >= AA_TEXT, "{name}: end");
        }
    }

    fn area(poly: &[Pos2]) -> f32 {
        let n = poly.len();
        (0..n)
            .map(|i| poly[i].x * poly[(i + 1) % n].y - poly[(i + 1) % n].x * poly[i].y)
            .sum::<f32>()
            .abs()
            / 2.0
    }

    #[test]
    fn cover_covers_all_then_nothing() {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(80.0, 24.0));
        let full = area(&cover_polygon(rect, 4.0, SLANT, 0.0));
        assert!(
            (full - area(&rounded_rect_outline(rect, 4.0))).abs() < 0.01,
            "all covered"
        );
        assert!(
            cover_polygon(rect, 4.0, SLANT, 1.0).len() < 3,
            "none covered"
        );
        let half = area(&cover_polygon(rect, 4.0, SLANT, 0.5));
        assert!(
            half > 0.3 * full && half < 0.7 * full,
            "half: {half} of {full}"
        );
    }

    #[test]
    fn the_label_split_runs_from_all_cover_to_all_gradient() {
        let rect = Rect::from_min_size(pos2(10.0, 0.0), vec2(80.0, 24.0));
        let y = rect.center().y;
        assert!(cover_edge_x(rect, SLANT, 0.0, y) <= rect.left());
        assert!(cover_edge_x(rect, SLANT, 1.0, y) >= rect.right());
    }

    /// At rest the label is body text on the plain button's fill
    #[test]
    fn the_rest_label_is_aa_on_the_plain_fill() {
        for (name, t) in [("dark", Tokens::dark()), ("light", Tokens::light())] {
            let mut style = egui::Style::default();
            let theme = if name == "dark" {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            };
            t.apply_to_style(&mut style, theme);
            let fill = style.visuals.widgets.inactive.weak_bg_fill;
            let r = contrast(t.colors.text, fill);
            assert!(r >= AA_TEXT, "{name}: {r:.2}");
        }
    }

    #[test]
    fn cover_edge_leans_by_the_slant() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 26.0));
        let poly = cover_polygon(rect, 0.0, SLANT, 0.5);
        let on_top: Vec<f32> = poly.iter().filter(|q| q.y == 0.0).map(|q| q.x).collect();
        let on_bottom: Vec<f32> = poly.iter().filter(|q| q.y == 26.0).map(|q| q.x).collect();
        let (top, bottom) = (
            on_top.into_iter().fold(f32::MAX, f32::min),
            on_bottom.into_iter().fold(f32::MAX, f32::min),
        );
        assert!((bottom - top - SLANT).abs() < 0.01, "{top} {bottom}");
    }
}
