//! The gradient painter's row in the gallery: one sample of each mesh, colours from the tokens.

use std::f32::consts::{FRAC_PI_2, PI};

use egui::{Color32, Rect, RichText, Sense, Ui, vec2};

use super::{
    Gradient, HueRamp, Stop, additive, arc, fill, linear, radial, ring, rounded_rect_outline,
};
use crate::{Tokens, UiExt};

/// Width of the bar samples, points.
const BAR_W: f32 = 120.0;
/// Height of the bar samples: a control row, points.
const BAR_H: f32 = 24.0;
/// Side of the arc sample: the 32 pt progress ring of THM-30.
const RING_SIDE: f32 = 32.0;
/// Size of the ring-along-an-outline sample, points.
const EDGE_SIZE: egui::Vec2 = vec2(120.0, 40.0);
/// Width of the additive sample, points.
const LIGHT_W: f32 = 72.0;

/// One sample of each painter (linear, hue ramp, conic arc, ring with a falloff, additive light), each with its
/// caption and a tooltip saying what it is for.
pub fn demo(ui: &mut Ui) {
    let t = ui.tokens();
    let c = t.colors;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(t.space.l, t.space.s);

        sample(
            ui,
            vec2(BAR_W, BAR_H),
            "Linear, 3 stops",
            "Linear gradient with n stops over a rounded rectangle: primary, accent, accent_alt",
            |ui, rect| {
                let ramp = Gradient::even(&[c.primary, c.accent, c.accent_alt]);
                let color = linear(ramp, rect.left_center(), rect.right_center());
                fill(ui.painter(), rect, f32::from(t.radius.m), color);
            },
        );

        sample(
            ui,
            vec2(BAR_W, BAR_H),
            "OKLCH hue ramp",
            "Every hue at the lightness and chroma of primary; out-of-gamut colours lose chroma, never hue",
            |ui, rect| {
                let ramp = HueRamp::turn_like(c.primary, 0.0);
                let color = linear(ramp, rect.left_center(), rect.right_center());
                fill(ui.painter(), rect, f32::from(t.radius.m), color);
            },
        );

        sample(
            ui,
            vec2(RING_SIDE, RING_SIDE),
            "Conic arc",
            "Arc strip coloured by angle: a spinner's tail fading from primary to clear",
            |ui, rect| {
                let tail = Gradient::new([
                    Stop {
                        at: 0.0,
                        color: Color32::TRANSPARENT,
                    },
                    Stop {
                        at: 1.0,
                        color: c.primary,
                    },
                ]);
                let start = -FRAC_PI_2;
                let width = 3.0;
                let radius = 0.5 * (RING_SIDE - width) - 1.0;
                arc(
                    ui.painter(),
                    rect.center(),
                    radius,
                    (start, start + 1.5 * PI),
                    width,
                    |s| super::ColorRamp::at(&tail, s.along),
                );
            },
        );

        sample(
            ui,
            EDGE_SIZE,
            "Ring with falloff",
            "Ring along an outline, its light falling off with the distance from the top left corner",
            |ui, rect| {
                let r = f32::from(t.radius.l);
                ui.painter().rect_filled(rect, r, c.surface_raised);
                let outline = rounded_rect_outline(rect.shrink(0.75), r - 0.75);
                let glow = Gradient::new([
                    Stop {
                        at: 0.0,
                        color: c.primary,
                    },
                    Stop {
                        at: 1.0,
                        color: Color32::TRANSPARENT,
                    },
                ]);
                let color = radial(glow, rect.left_top(), 0.6 * EDGE_SIZE.x);
                ring(ui.painter(), &outline, 1.5, |s| color(s.pos));
            },
        );

        sample(
            ui,
            vec2(LIGHT_W, BAR_H),
            "Additive light",
            "Additive colour (alpha 0) adds to what is below: overlaps grow brighter. Drawn on the dark ground, \
             where light shows in both themes",
            |ui, rect| additive_sample(ui, rect, &t),
        );
    });
}

/// Three discs of light over the dark theme's ground.
fn additive_sample(ui: &Ui, rect: Rect, t: &Tokens) {
    let ground = Tokens::dark().colors.bg;
    ui.painter()
        .rect_filled(rect, f32::from(t.radius.m), ground);
    let d = rect.height() - 2.0 * t.space.xs;
    let c = t.colors;
    for (i, color) in [c.primary, c.accent, c.accent_alt].into_iter().enumerate() {
        let left = rect.left() + t.space.s + i as f32 * 0.6 * d;
        let disc = Rect::from_min_size(egui::pos2(left, rect.top() + t.space.xs), vec2(d, d));
        fill(ui.painter(), disc, 0.5 * d, |_| additive(color, 0.8));
    }
}

/// A shape of `size` drawn by `paint`, with `caption` below it and `tip` on hover. The whole sample is sized
/// before it is placed, so a wrapping row moves it to the next line instead of past the edge.
fn sample(
    ui: &mut Ui,
    size: egui::Vec2,
    caption: &str,
    tip: &str,
    paint: impl FnOnce(&mut Ui, Rect),
) {
    let t = ui.tokens();
    let text = RichText::new(caption)
        .font(t.type_scale.caption.font_id())
        .color(t.colors.text_muted);
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let whole = vec2(
        size.x.max(galley.size().x),
        size.y + t.space.xs + galley.size().y,
    );
    ui.allocate_ui_with_layout(whole, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = t.space.xs;
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        paint(ui, rect);
        response.on_hover_text(tip);
        ui.add(egui::Label::new(galley)).on_hover_text(tip);
    });
}
