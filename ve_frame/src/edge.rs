//! The frame's edge (FRM-20): the plain border, or a glow that lights it from a centre that follows the pointer,
//! turns or stays.
//!
//! The glow is a band [`GLOW_W`] wide just inside the outline, so it lies over the border and the body keeps its
//! size, and a faint wash inside it that fades out across the pad. Both are `ve_theme::paint` rings along the
//! outline (a rounded rectangle or the hexagon), coloured `primary` turning `primary_2` as they fade, by their
//! distance from the glow's centre (`Follow`, `Still`) or by their angle around the frame's middle (`Spin`).
//! Times come from `ve_theme::motion`.

use std::f32::consts::{PI, TAU};

use egui::{Color32, Id, Pos2, Rect, Ui, vec2};
use serde::{Deserialize, Serialize};
use ve_theme::Tokens;
use ve_theme::motion::{self, Glide, Motion};
use ve_theme::paint;

use crate::frame::{PAD, Shape};
use crate::hex;

/// Width of the lit band along the outline, in points.
pub const GLOW_W: f32 = 1.5;
/// Corner radius of a rectangular frame's outline, in points.
const FRAME_RADIUS: f32 = 6.0;
/// How far the glow reaches, as a part of the frame's longer side: at rest and with the pointer on the frame.
const REACH: f32 = 0.6;
const REACH_HOVERED: f32 = 0.65;
/// Opacity of the wash inside the edge at the glow's centre: at rest and with the pointer on the frame.
const WASH: f32 = 0.06;
const WASH_HOVERED: f32 = 0.10;
/// A `Spin` glow turns once in this many of the theme's loop times.
const SPIN_LOOPS: f32 = 4.0;

/// How a frame's edge looks ([`crate::WidgetFrame::edge`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Edge {
    /// The 1 px border alone.
    #[default]
    Plain,
    /// The border lit by a glow in the theme's `primary` fading through `primary_2`, with a faint wash inside it.
    Glow(GlowMode),
}

/// Where a glowing edge's light comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GlowMode {
    /// The light glides to the pointer while it is on the frame, back to the top left corner when it leaves:
    /// marks the frame under the pointer.
    #[default]
    Follow,
    /// The light runs round the edge, once every four of the theme's loop times: a picked or busy frame. Under
    /// reduced motion it stands at the top left.
    Spin,
    /// The light stays at the top left corner.
    Still,
}

impl Edge {
    /// Every edge, plain first.
    pub const ALL: [Self; 4] = [
        Self::Plain,
        Self::Glow(GlowMode::Follow),
        Self::Glow(GlowMode::Spin),
        Self::Glow(GlowMode::Still),
    ];

    /// Its name in a menu: `plain`, `glow: follow`, ...
    pub fn label(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Glow(GlowMode::Follow) => "glow: follow",
            Self::Glow(GlowMode::Spin) => "glow: spin",
            Self::Glow(GlowMode::Still) => "glow: still",
        }
    }

    /// What it shows, for a tooltip.
    pub fn about(self) -> &'static str {
        match self {
            Self::Plain => "The 1 px border alone",
            Self::Glow(GlowMode::Follow) => {
                "The edge lights up where the pointer is and the light glides after it; it rests at the top \
                 left corner when the pointer leaves"
            }
            Self::Glow(GlowMode::Spin) => {
                "A light runs round the edge, for a picked or busy frame; it stands still under reduced motion"
            }
            Self::Glow(GlowMode::Still) => "The edge is lit from its top left corner",
        }
    }
}

/// The outline of a frame drawn in `rect`, moved `inset` points inward with its faces parallel to the outer
/// ones, clockwise on screen.
pub(crate) fn inset_outline(rect: Rect, shape: Shape, inset: f32) -> Vec<Pos2> {
    match shape {
        Shape::Rect => {
            paint::rounded_rect_outline(rect.shrink(inset), (FRAME_RADIUS - inset).max(0.0))
        }
        // the slanted faces lean 30° off the vertical: moving them by `inset` moves them sideways by
        // inset / cos 30°
        Shape::Hex => hex::points(rect.shrink2(vec2(inset * 2.0 / 3f32.sqrt(), inset))).to_vec(),
    }
}

/// How bright the light is at `t` of its reach: 1 at its centre, falling smoothly to 0 at its reach.
pub(crate) fn falloff(t: f32) -> f32 {
    let left = (1.0 - t).clamp(0.0, 1.0);
    left * left
}

/// How bright a spinning light is at `t` of a turn from its tail: 0 at the tail, 1 halfway round, 0 again.
pub(crate) fn lobe(t: f32) -> f32 {
    let wave = 0.5 * (1.0 + (TAU * (t - 0.5)).cos());
    wave * wave
}

/// Where a `Spin` glow's tail starts at `time` seconds for a turn of `period` seconds (radians, 0 pointing
/// right, clockwise on screen). Its brightest point is half a turn on, so at time 0 it stands in the direction
/// `rest` points from the frame's middle.
pub(crate) fn spin_start(rest: f32, time: f64, period: f32) -> f32 {
    let turned = if period > 0.0 {
        (time / f64::from(period)).fract() as f32
    } else {
        0.0
    };
    rest - PI + TAU * turned
}

/// Paints the glow of an edge in `mode` over the frame drawn in `rect`; the glide behind `Follow` is kept under
/// `id`. Asks for repaints only while the light moves.
pub(crate) fn paint_glow(ui: &Ui, id: Id, (rect, shape): (Rect, Shape), mode: GlowMode) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let colors = Tokens::of_ui(ui).colors;
    let (primary, primary_2) = (colors.primary, colors.primary_2);
    let hovered = ui.rect_contains_pointer(rect);
    let lift = motion::fade(ui, id.with("hover"), hovered);
    let reach = rect.width().max(rect.height()) * egui::lerp(REACH..=REACH_HOVERED, lift);
    let wash = egui::lerp(WASH..=WASH_HOVERED, lift);
    let corner = rect.left_top();
    // `primary` where the light is strongest, through `primary_2` as it falls off, as the playground's edge
    let light = move |a: f32| {
        let a = a.clamp(0.0, 1.0);
        primary_2.lerp_to_gamma(primary, a).gamma_multiply(a)
    };
    let color: Box<dyn Fn(Pos2) -> Color32> = match mode {
        GlowMode::Follow | GlowMode::Still => {
            let target = match ui.ctx().pointer_hover_pos() {
                Some(p) if hovered && mode == GlowMode::Follow => p,
                _ => corner,
            };
            let centre = Glide::new(id.with("centre")).within(corner).pos(ui, target);
            Box::new(paint::radial(move |t| light(falloff(t)), centre, reach))
        }
        GlowMode::Spin => {
            let middle = rect.center();
            let rest = (corner - middle).angle();
            let start = if motion::reduced(ui) {
                spin_start(rest, 0.0, 0.0)
            } else {
                ui.ctx().request_repaint();
                let period = Motion::of_ui(ui).loop_secs * SPIN_LOOPS;
                spin_start(rest, ui.input(|i| i.time), period)
            };
            Box::new(paint::conic(move |t| light(lobe(t)), middle, start))
        }
    };
    let painter = ui.painter();
    // the wash fades from the edge's inner side to nothing at the body; `across` 1 is the outer side
    let band = PAD - GLOW_W;
    let wash_line = inset_outline(rect, shape, GLOW_W + 0.5 * band);
    paint::ring(painter, &wash_line, band, |s| {
        if s.across > 0.0 {
            color(s.pos).gamma_multiply(wash)
        } else {
            Color32::TRANSPARENT
        }
    });
    let edge_line = inset_outline(rect, shape, 0.5 * GLOW_W);
    paint::ring(painter, &edge_line, GLOW_W, |s| color(s.pos));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn rect() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 120.0))
    }

    /// Distance from `p` to the line through `a` and `b`.
    fn to_line(p: Pos2, a: Pos2, b: Pos2) -> f32 {
        let d = (b - a).normalized();
        let v = p - a;
        (v.x * d.y - v.y * d.x).abs()
    }

    #[test]
    fn a_hexagon_moves_inward_by_the_same_on_every_face() {
        let outer = hex::points(rect());
        let inner = inset_outline(rect(), Shape::Hex, 3.0);
        assert_eq!(inner.len(), 6);
        for k in 0..6 {
            let (a, b) = (outer[k], outer[(k + 1) % 6]);
            let (c, d) = (inner[k], inner[(k + 1) % 6]);
            assert!(
                (to_line(c, a, b) - 3.0).abs() < 1e-3,
                "face {k}: {}",
                to_line(c, a, b)
            );
            assert!((to_line(d, a, b) - 3.0).abs() < 1e-3, "face {k}, far end");
        }
    }

    #[test]
    fn a_rectangle_moves_inward_with_a_smaller_corner() {
        let line = inset_outline(rect(), Shape::Rect, GLOW_W);
        let bounds = Rect::from_points(&line);
        assert!(
            (bounds.left() - (rect().left() + GLOW_W)).abs() < 1e-3,
            "left side"
        );
        assert!(
            (bounds.bottom() - (rect().bottom() - GLOW_W)).abs() < 1e-3,
            "bottom side"
        );
        // the corner's middle point lies on the smaller radius, around the same centre
        let centre = rect().left_top() + vec2(FRAME_RADIUS, FRAME_RADIUS);
        let nearest = line
            .iter()
            .map(|p| (*p - centre).length())
            .fold(f32::MAX, f32::min);
        assert!(
            (nearest - (FRAME_RADIUS - GLOW_W)).abs() < 0.05,
            "inner radius {nearest}"
        );
    }

    #[test]
    fn the_light_is_full_at_its_centre_and_gone_at_its_reach() {
        assert_eq!(falloff(0.0), 1.0);
        assert_eq!(falloff(1.0), 0.0);
        assert_eq!(falloff(2.0), 0.0);
        assert!(falloff(0.3) > falloff(0.6), "falls with distance");
    }

    #[test]
    fn a_spinning_light_is_brightest_half_a_turn_after_its_tail() {
        assert!(lobe(0.0) < 1e-6, "dark at the tail");
        assert!(lobe(1.0) < 1e-6, "dark again a turn on");
        assert!((lobe(0.5) - 1.0).abs() < 1e-6, "full halfway");
    }

    #[test]
    fn a_spin_rests_toward_its_corner_and_turns_once_a_period() {
        let rest = -2.5;
        let at_rest = spin_start(rest, 0.0, 6.4);
        assert!(
            (at_rest + PI - rest).abs() < 1e-6,
            "brightest toward the corner"
        );
        let quarter = spin_start(rest, 1.6, 6.4);
        assert!(
            (quarter - at_rest - TAU / 4.0).abs() < 1e-4,
            "a quarter turn in a quarter period"
        );
        let round = spin_start(rest, 6.4, 6.4);
        let off = (round - at_rest + PI).rem_euclid(TAU) - PI;
        assert!(off.abs() < 1e-4, "back after one period: {off}");
        assert_eq!(spin_start(rest, 3.0, 0.0), at_rest, "no period: still");
    }

    #[test]
    fn every_edge_has_a_name_and_a_tooltip() {
        for edge in Edge::ALL {
            assert!(!edge.label().is_empty());
            assert!(edge.about().len() > 10, "{edge:?}");
        }
        assert_eq!(Edge::default(), Edge::Plain);
    }
}
