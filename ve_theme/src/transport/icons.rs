//! The transport's pictures: the record light, play turning into pause, play to an end, stop, the jumps, loop.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::RecordLight;
use super::motion::Moves;
use crate::motion::Easing;

/// The record light's core: a disc with the area of the stop square, so the two look the same size.
const LED_RADIUS: f32 = 5.6;
/// The hollow ring's radius and stroke; its outer edge is the core's.
const LED_HOLLOW: (f32, f32) = (4.9, 1.4);
/// The halves of the play triangle, and the bars of pause they turn into, on a 10 by 12 box.
const PLAY_HALVES: [[(f32, f32); 4]; 2] = [
    [(0.0, 0.0), (5.0, 3.0), (5.0, 9.0), (0.0, 12.0)],
    [(5.0, 3.0), (10.0, 6.0), (10.0, 6.0), (5.0, 9.0)],
];
const PAUSE_BARS: [[(f32, f32); 4]; 2] = [
    [(0.5, 0.5), (3.7, 0.5), (3.7, 11.5), (0.5, 11.5)],
    [(6.3, 0.5), (9.5, 0.5), (9.5, 11.5), (6.3, 11.5)],
];
/// The second tip of play to an end: an edge of this width, this far right of play's own.
const TIP: (f32, f32) = (2.0, 1.6);
/// How far a jump's triangle is pulled to its bar.
const PULL: f32 = 2.4;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The record light at `centre`: `red` while recording, `idle` while nothing does.
pub(super) fn led(
    painter: &Painter,
    centre: Pos2,
    (light, moves): (RecordLight, &Moves),
    (red, idle): (Color32, Color32),
    scale: f32,
) {
    match light {
        RecordLight::Idle => {
            painter.circle_filled(centre, LED_RADIUS * scale, idle);
        }
        RecordLight::Elsewhere => {
            let stroke = Stroke::new(LED_HOLLOW.1, red);
            painter.circle_stroke(centre, LED_HOLLOW.0 * scale, stroke);
        }
        RecordLight::Recording => {
            let b = moves.breath;
            let wide = red.gamma_multiply(mix(0.07, 0.22, b));
            painter.circle_filled(centre, LED_RADIUS + mix(2.6, 4.6, b), wide);
            let near = red.gamma_multiply(mix(0.2, 0.42, b));
            painter.circle_filled(centre, LED_RADIUS + mix(1.4, 2.2, b), near);
            painter.circle_filled(centre, LED_RADIUS * scale, red);
        }
    }
    if let Some(k) = moves.ring {
        let radius = mix(LED_RADIUS, 14.0, Easing::CubicOut.apply(k));
        let stroke = Stroke::new(1.0, red.gamma_multiply(0.9 * (1.0 - k)));
        painter.circle_stroke(centre, radius, stroke);
    }
}

/// Play at `morph` 0, pause at 1.
pub(super) fn play(painter: &Painter, centre: Pos2, morph: f32, ink: Color32, scale: f32) {
    for (half, bar) in PLAY_HALVES.iter().zip(PAUSE_BARS) {
        let mut points: Vec<Pos2> = half
            .iter()
            .zip(bar)
            .map(|(a, b)| {
                let p = vec2(mix(a.0, b.0, morph), mix(a.1, b.1, morph));
                centre + (p - vec2(5.0, 6.0)) * scale
            })
            .collect();
        points.dedup();
        painter.add(Shape::convex_polygon(points, ink, Stroke::NONE));
    }
}

/// Stop: a square.
pub(super) fn stop(painter: &Painter, centre: Pos2, ink: Color32, scale: f32) {
    let rect = Rect::from_center_size(centre, Vec2::splat(10.0 * scale));
    painter.rect(rect, 1.0, ink, Stroke::NONE, StrokeKind::Inside);
}

/// Play to the end of a recording: play's triangle with a second tip after it.
pub(super) fn stretch(painter: &Painter, centre: Pos2, ink: Color32, scale: f32) {
    let (wide, gap) = TIP;
    let half = (10.0 + gap + wide) * 0.5;
    let at = |x: f32, y: f32| centre + vec2(x - half, y - 6.0) * scale;
    let play = vec![at(0.0, 0.0), at(10.0, 6.0), at(0.0, 12.0)];
    painter.add(Shape::convex_polygon(play, ink, Stroke::NONE));
    // the tip's two arms run along the triangle's sides
    let (from, to) = (gap, 10.0 + gap);
    for arm in [
        [(from, 0.0), (from + wide, 0.0), (to + wide, 6.0), (to, 6.0)],
        [
            (to, 6.0),
            (to + wide, 6.0),
            (from + wide, 12.0),
            (from, 12.0),
        ],
    ] {
        let arm = arm.map(|(x, y)| at(x, y)).to_vec();
        painter.add(Shape::convex_polygon(arm, ink, Stroke::NONE));
    }
}

/// A jump: a bar and a triangle pointing at it, pulled toward it by `pull` 0 to 1; back, or on when `next`.
pub(super) fn jump(
    painter: &Painter,
    centre: Pos2,
    (next, pull): (bool, f32),
    ink: Color32,
    scale: f32,
) {
    let turn = if next { -1.0 } else { 1.0 };
    let at = |x: f32, y: f32| centre + vec2((x - 5.0) * turn, y - 6.0) * scale;
    let bar = Rect::from_two_pos(at(0.0, 1.0), at(1.7, 11.0));
    painter.rect_filled(bar, 0.0, ink);
    let d = -PULL * pull;
    let mut triangle = vec![at(10.0 + d, 1.0), at(10.0 + d, 11.0), at(2.8 + d, 6.0)];
    if next {
        // mirrored, its corners go round the other way
        triangle.reverse();
    }
    painter.add(Shape::convex_polygon(triangle, ink, Stroke::NONE));
}

/// Loop: two arrows after each other.
pub(super) fn looped(painter: &Painter, centre: Pos2, ink: Color32, scale: f32) {
    let stroke = Stroke::new(1.3, ink);
    // One arrow on a 14 by 14 box; the other is the same turned half a turn.
    let arrow: [&[(f32, f32)]; 2] = [
        &[
            (2.0, 7.0),
            (2.0, 5.5),
            (2.2, 4.4),
            (2.9, 3.6),
            (3.6, 3.15),
            (4.5, 3.0),
            (11.0, 3.0),
        ],
        &[(9.0, 1.0), (11.2, 3.0), (9.0, 5.0)],
    ];
    for turn in [1.0, -1.0] {
        for line in arrow {
            let points = line
                .iter()
                .map(|&(x, y)| centre + vec2(x - 7.0, y - 7.0) * scale * turn)
                .collect();
            painter.add(Shape::line(points, stroke));
        }
    }
}

/// The parts of a horizontal line from `rect`'s left, as fractions of its width.
pub(super) fn span(rect: Rect, from: f32, to: f32) -> Rect {
    let x = |k: f32| rect.left() + rect.width() * k.clamp(0.0, 1.0);
    Rect::from_min_max(pos2(x(from), rect.top()), pos2(x(to), rect.bottom()))
}
