//! The one disabled look (THM-41): diagonal hatch lines over a surface that is off, so it reads as unavailable
//! at a glance and not only by a greyer label.
//!
//! [`paint_disabled_hatch`] draws the hatch over a rounded rectangle in the tokens' muted line colour; the
//! segment of a [`Segmented`](crate::props::Segmented), a card of a
//! [`CardPicker`](crate::props::CardPicker) and a [`ToggleChip`](crate::props::ToggleChip) that are off all
//! wear it. [`hatch_segments`] is the geometry: lines clipped to the rounded rectangle exactly, so they never
//! cross a corner.

use egui::{CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use crate::Tokens;

/// Distance between two hatch lines, measured across them, points.
pub const HATCH_PITCH: f32 = 6.0;

/// Bisection and ternary steps when clipping a line to the rounded rectangle: well under a hundredth of a
/// point on any surface a screen holds.
const CLIP_STEPS: usize = 32;

/// Room around a label in which the hatch lines fade, points.
pub const HATCH_CLEAR_PAD: f32 = 1.0;

/// How strong a hatch line is where it runs under a label, as a fraction of its colour: present, so the
/// surface reads as one hatched piece, and faint, so the label stays legible.
pub const HATCH_UNDER_LABEL: f32 = 0.3;

/// Paint the disabled hatch over `rect`, rounded by `radius`, in the muted line colour of `t`. Under each
/// rectangle of `labels` (text, an icon, a mark), grown by [`HATCH_CLEAR_PAD`], the lines fade to
/// [`HATCH_UNDER_LABEL`], so the hatch never runs through text at full strength.
pub fn paint_disabled_hatch(
    painter: &Painter,
    t: &Tokens,
    rect: Rect,
    radius: impl Into<CornerRadius>,
    labels: &[Rect],
) {
    painter.extend(disabled_hatch(t, rect, radius.into(), labels));
}

/// The shapes [`paint_disabled_hatch`] paints, for a caller that places them under something drawn later.
pub(crate) fn disabled_hatch(
    t: &Tokens,
    rect: Rect,
    radius: CornerRadius,
    labels: &[Rect],
) -> Vec<Shape> {
    let color = hatch_color(t);
    let width = t.stroke.thin;
    let labels: Vec<Rect> = labels.iter().map(|r| r.expand(HATCH_CLEAR_PAD)).collect();
    let lines = hatch_segments(rect, radius, HATCH_PITCH, width * 0.5, &labels);
    lines
        .into_iter()
        .map(|l| {
            let c = if l.under_label {
                color.gamma_multiply(HATCH_UNDER_LABEL)
            } else {
                color
            };
            Shape::line_segment(l.points, Stroke::new(width, c))
        })
        .collect()
}

/// How strong the hatch lines are, as a fraction of the strong line colour: a muted label beside them stays legible.
const HATCH_STRENGTH: f32 = 0.6;

/// The colour of the hatch lines: the strong line colour, quiet enough to sit beside a muted label.
pub fn hatch_color(t: &Tokens) -> egui::Color32 {
    t.colors.line_strong.gamma_multiply(HATCH_STRENGTH)
}

/// One straight piece of a hatch line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HatchLine {
    /// Its two ends.
    pub points: [Pos2; 2],
    /// Whether it runs under a label rectangle (drawn faint).
    pub under_label: bool,
}

/// The hatch over `rect` rounded by `radius`: lines rising to the right (`/`), `pitch` apart across them,
/// each clipped to the rounded rectangle shrunk by `inset` (half the stroke keeps the line's ends inside) and
/// split where it crosses a rectangle of `labels`. The pattern starts at the rectangle's corner, so it moves
/// with the surface.
pub fn hatch_segments(
    rect: Rect,
    radius: CornerRadius,
    pitch: f32,
    inset: f32,
    labels: &[Rect],
) -> Vec<HatchLine> {
    let mut out = Vec::new();
    if !(rect.is_positive() && pitch > 0.0) {
        return out;
    }
    // Lines x + y = c: the step in c that puts them `pitch` apart.
    let step = pitch * std::f32::consts::SQRT_2;
    let c_min = rect.left() + rect.top();
    let c_max = rect.right() + rect.bottom();
    let mut c = c_min + step * 0.5;
    while c < c_max {
        if let Some(span) = clip_line(rect, radius, inset, c) {
            let mut open = vec![span];
            let mut under = Vec::new();
            for r in labels {
                let hole = line_span(*r, c);
                open = open
                    .into_iter()
                    .flat_map(|p| {
                        let (outside, inside) = cut(p, hole);
                        under.extend(inside);
                        outside
                    })
                    .collect();
            }
            let at = |x: f32| pos2(x, c - x);
            let pieces = open
                .into_iter()
                .map(|p| (p, false))
                .chain(under.into_iter().map(|p| (p, true)));
            out.extend(pieces.filter(|((a, b), _)| b - a > SEGMENT_MIN).map(
                |((a, b), under_label)| HatchLine {
                    points: [at(a), at(b)],
                    under_label,
                },
            ));
        }
        c += step;
    }
    out
}

/// The shortest hatch line drawn, along x, points: a shorter one is a dot.
const SEGMENT_MIN: f32 = 0.5;

/// Where, along x, the line x + y = `c` crosses `rect`; empty (`a >= b`) when it misses it.
fn line_span(rect: Rect, c: f32) -> (f32, f32) {
    (
        rect.left().max(c - rect.bottom()),
        rect.right().min(c - rect.top()),
    )
}

/// A stretch of a hatch line, from x to x.
type Span = (f32, f32);

/// `span` split by `hole`: the pieces outside it (none, one or two) and the piece inside it.
fn cut(span: Span, hole: Span) -> (Vec<Span>, Option<Span>) {
    let (a, b) = span;
    let (h0, h1) = (hole.0.max(a), hole.1.min(b));
    if h1 <= h0 {
        return (vec![span], None);
    }
    let outside = [(a, h0), (h1, b)]
        .into_iter()
        .filter(|(x0, x1)| x1 > x0)
        .collect();
    (outside, Some((h0, h1)))
}

/// The span along x of the line x + y = `c` inside the rounded rectangle shrunk by `inset`.
fn clip_line(rect: Rect, radius: CornerRadius, inset: f32, c: f32) -> Option<(f32, f32)> {
    let (x0, x1) = line_span(rect, c);
    if x1 <= x0 {
        return None;
    }
    let at = |x: f32| pos2(x, c - x);
    let f = |x: f32| rounded_rect_sdf(rect, radius, at(x)) + inset;
    // The signed distance to a convex shape is convex along a line: find its least value, then the two
    // crossings on either side of it.
    let (mut lo, mut hi) = (x0, x1);
    for _ in 0..CLIP_STEPS {
        let m1 = lo + (hi - lo) / 3.0;
        let m2 = hi - (hi - lo) / 3.0;
        if f(m1) < f(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    let x_min = (lo + hi) * 0.5;
    if f(x_min) >= 0.0 {
        return None;
    }
    let cross = |mut outside: f32, mut inside: f32| {
        if f(outside) <= 0.0 {
            return outside;
        }
        for _ in 0..CLIP_STEPS {
            let m = (outside + inside) * 0.5;
            if f(m) > 0.0 {
                outside = m;
            } else {
                inside = m;
            }
        }
        inside
    };
    Some((cross(x0, x_min), cross(x1, x_min)))
}

/// Signed distance from `p` to `rect` rounded by `radius` (negative inside); each corner its own radius,
/// capped at half the shorter side as egui draws it.
fn rounded_rect_sdf(rect: Rect, radius: CornerRadius, p: Pos2) -> f32 {
    let half = rect.size() * 0.5;
    let d: Vec2 = p - rect.center();
    let r = match (d.x < 0.0, d.y < 0.0) {
        (true, true) => radius.nw,
        (false, true) => radius.ne,
        (true, false) => radius.sw,
        (false, false) => radius.se,
    };
    let r = f32::from(r).min(half.x.min(half.y));
    let q = vec2(d.x.abs(), d.y.abs()) - half + Vec2::splat(r);
    vec2(q.x.max(0.0), q.y.max(0.0)).length() + q.x.max(q.y).min(0.0) - r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), vec2(80.0, 24.0))
    }

    #[test]
    fn every_line_stays_inside_the_rounded_rectangle() {
        for r in [0_u8, 4, 12] {
            let radius = CornerRadius::same(r);
            let segs = hatch_segments(rect(), radius, HATCH_PITCH, 0.5, &[]);
            assert!(!segs.is_empty(), "radius {r}: no lines");
            for HatchLine { points: [a, b], .. } in segs {
                for p in [a, b, a.lerp(b, 0.5)] {
                    let d = rounded_rect_sdf(rect(), radius, p);
                    assert!(d <= -0.5 + 0.01, "radius {r}: {p:?} at {d}");
                }
                assert!(
                    (a.x + a.y - b.x - b.y).abs() < 1e-3,
                    "not one line: {a:?} {b:?}"
                );
            }
        }
    }

    #[test]
    fn the_lines_reach_the_edges_and_keep_their_pitch() {
        let segs = hatch_segments(rect(), CornerRadius::ZERO, HATCH_PITCH, 0.0, &[]);
        // (w + h) / (pitch * sqrt 2) lines cross the rectangle.
        let expected = ((80.0 + 24.0) / (HATCH_PITCH * std::f32::consts::SQRT_2)) as usize;
        assert!(segs.len().abs_diff(expected) <= 1, "{} lines", segs.len());
        let [a, b] = segs[segs.len() / 2].points;
        let on_edge = |p: Pos2| {
            (p.x - rect().left()).abs() < 0.01
                || (p.x - rect().right()).abs() < 0.01
                || (p.y - rect().top()).abs() < 0.01
                || (p.y - rect().bottom()).abs() < 0.01
        };
        assert!(on_edge(a) && on_edge(b), "{a:?} {b:?}");
    }

    #[test]
    fn nothing_on_an_empty_rectangle() {
        let empty = Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 10.0));
        assert!(hatch_segments(empty, CornerRadius::ZERO, HATCH_PITCH, 0.0, &[]).is_empty());
        assert!(hatch_segments(rect(), CornerRadius::ZERO, 0.0, 0.0, &[]).is_empty());
    }

    #[test]
    fn the_lines_fade_under_a_label() {
        let label = Rect::from_center_size(rect().center(), vec2(30.0, 10.0));
        let all = hatch_segments(rect(), CornerRadius::ZERO, HATCH_PITCH, 0.0, &[]);
        let split = hatch_segments(rect(), CornerRadius::ZERO, HATCH_PITCH, 0.0, &[label]);
        assert!(split.len() > all.len(), "a line through the label splits");
        assert!(split.iter().any(|l| l.under_label));
        for l in split {
            let [a, b] = l.points;
            let mid = a.lerp(b, 0.5);
            assert_eq!(label.expand(0.01).contains(mid), l.under_label, "{l:?}");
        }
    }
}
