//! The grids of a Smith chart, a polar plane and a triangle.

use std::f64::consts::PI;

use super::Sheet;
use crate::chart::{Dash, Polar, Smith, Triangle};
use crate::math::{cos, decimal, hypot, sin};
use crate::place::{Place, Rect, direction};
use crate::scale::Placed;
use crate::scene::{Edge, Form, Ink, Part, Stroke};
use crate::ticks::{Along, Line, Room, Ticks, Weight};
use crate::unit::{Unit, write_alone};

/// The parts of the reference that a Smith chart has lines for, by how much room there is.
const SMITH: [&[f64]; 3] = [&[1.0], &[0.5, 1.0, 2.0], &[0.2, 0.5, 1.0, 2.0, 5.0]];
/// The ones between.
const SMITH_FINE: [f64; 10] = [0.1, 0.3, 0.4, 0.6, 0.8, 1.2, 1.5, 3.0, 4.0, 10.0];
/// Fine lines of reactance end at a resistance of 5, as a part of the way to infinity: beyond it they run into each other.
const SMITH_CUT: f64 = 5.0 / 6.0;

impl Sheet<'_> {
    /// The unit circle in `area`, with room for the numbers at its rim.
    pub(super) fn smith_place(&mut self, smith: &Smith, area: &Rect) -> Option<Place> {
        let most = 5.0 * smith.reference.unwrap_or(1.0);
        self.text.clear();
        reactance(self.text, -most);
        let wide = self.canvas.measure.width(self.text, self.small()) + 6.0;
        self.circle(area, wide)
            .map(|(center, radius)| Place::Smith { center, radius })
    }

    pub(super) fn polar_place(
        &self,
        polar: &Polar,
        span: crate::scale::Span,
        area: &Rect,
    ) -> Option<Place> {
        let wide = self.canvas.measure.width("−180°", self.small()) + 6.0;
        let (center, radius) = self.circle(area, wide)?;
        let out = Placed::new(polar.radius.scale, span, [0.0, radius])?;
        Some(Place::Polar {
            center,
            out,
            angle: polar.angle,
            zero: polar.zero,
        })
    }

    fn circle(&self, area: &Rect, wide: f32) -> Option<([f64; 2], f64)> {
        let [w, h] = area.size();
        let radius = (w / 2.0 - wide).min(h / 2.0 - self.row());
        (radius >= super::PANE_MIN / 2.0).then(|| (area.middle().map(f64::from), f64::from(radius)))
    }

    pub(super) fn triangle_place(&self, triangle: &Triangle, area: &Rect) -> Option<Place> {
        const HEIGHT: f64 = 0.866_025_403_784_438_6;
        let wide = f64::from(self.canvas.measure.width("100", self.small())) + 8.0;
        let row = f64::from(self.row());
        let [w, h] = area.size().map(f64::from);
        // over the top its name, under the base numbers and names
        let side = (w - 2.0 * wide).min((h - 3.0 * row) / HEIGHT);
        let x = f64::from(area.middle()[0]);
        let top = f64::from(area.min[1]) + row + (h - 3.0 * row - side * HEIGHT) / 2.0;
        let base = top + side * HEIGHT;
        (side >= f64::from(super::PANE_MIN)).then_some(Place::Triangle {
            corners: [[x + side / 2.0, base], [x, top], [x - side / 2.0, base]],
            whole: triangle.whole,
        })
    }

    /// Lines of one weight, each through the points it is given.
    fn grid_line(&mut self, weight: Weight, points: impl Iterator<Item = [f64; 2]>) {
        let points = self.scene.add_points(points.map(|p| p.map(|v| v as f32)));
        let part = if weight == Weight::Zero {
            Part::Frame
        } else {
            Part::Grid(weight)
        };
        let ink = if weight == Weight::Zero {
            Ink::Frame
        } else {
            Ink::Grid(weight)
        };
        let stroke = Stroke {
            ink,
            width: 1.0,
            dash: Dash::Solid,
        };
        self.scene
            .add(self.pane, part, Form::Line { points, stroke });
    }

    fn ring(&mut self, weight: Weight, [x, y]: [f64; 2], radius: f64) {
        let parts = (radius / 3.0).clamp(24.0, 120.0) as u32;
        self.grid_line(
            weight,
            (0..=parts).map(move |k| {
                let a = f64::from(k % parts) / f64::from(parts) * 2.0 * PI;
                [x + radius * cos(a), y + radius * sin(a)]
            }),
        );
    }

    pub(super) fn smith_grid(&mut self, smith: &Smith, center: [f64; 2], radius: f64) {
        let set = SMITH[usize::from(radius >= 60.0) + usize::from(radius >= 120.0)];
        let at = move |[a, b]: [f64; 2]| [center[0] + a * radius, center[1] - b * radius];
        let circle = |r: f64| (at([r / (1.0 + r), 0.0]), radius / (1.0 + r));
        // from the rim to a part of the way to (1, 0), where the resistance is r = t / (1 − t)
        let arc = move |x: f64, share: f64| {
            (0..=48).map(move |k| {
                let t = f64::from(k) / 48.0 * share;
                at(if t >= 1.0 {
                    [1.0, 0.0]
                } else {
                    Smith::reflection([t / (1.0 - t), x])
                })
            })
        };
        if self.has_fine && radius >= 120.0 {
            for v in SMITH_FINE {
                let (middle, r) = circle(v);
                self.ring(Weight::Fine, middle, r);
                self.grid_line(Weight::Fine, arc(v, SMITH_CUT));
                self.grid_line(Weight::Fine, arc(-v, SMITH_CUT));
            }
        }
        for v in set {
            let (middle, r) = circle(*v);
            self.ring(Weight::Main, middle, r);
            self.grid_line(Weight::Main, arc(*v, 1.0));
            self.grid_line(Weight::Main, arc(-*v, 1.0));
        }
        self.grid_line(Weight::Main, [at([-1.0, 0.0]), at([1.0, 0.0])].into_iter());
        self.ring(Weight::Zero, center, radius);
        let reference = smith.reference.unwrap_or(1.0);
        for v in set {
            // on the real axis, to the right of its circle
            let p = at([(v - 1.0) / (v + 1.0), 0.0]);
            self.text.clear();
            write_alone(self.text, v * reference, &Unit::none(), false);
            self.number(Edge::Inside, |w, h| {
                [p[0] as f32 + w / 2.0 + 2.0, p[1] as f32 - h / 2.0 - 1.0]
            });
            for x in [*v, -*v] {
                self.text.clear();
                reactance(self.text, x * reference);
                let [a, b] = Smith::reflection([0.0, x]);
                self.rim(center, radius, [a, -b]);
            }
        }
        for (text, side) in [("0", -1.0), ("∞", 1.0)] {
            self.text.clear();
            self.text.push_str(text);
            self.rim(center, radius, [side, 0.0]);
        }
    }

    /// Writes the number beyond the rim in `toward`, a direction on screen.
    fn rim(&mut self, center: [f64; 2], radius: f64, toward: [f64; 2]) {
        self.number(Edge::Rim, |w, h| {
            // the box of the text just touches the circle about its rim
            let [dx, dy] = toward.map(|v| v as f32);
            let out = radius as f32 + 4.0 + (dx.abs() * w + dy.abs() * h) / 2.0;
            [center[0] as f32 + dx * out, center[1] as f32 + dy * out]
        });
    }

    pub(super) fn polar_grid(
        &mut self,
        polar: &Polar,
        center: [f64; 2],
        out: &Placed,
        ticks: &mut Ticks,
    ) {
        let radius = out.len();
        let spokes: u32 = if radius >= 70.0 { 12 } else { 8 };
        let fine = if radius >= 150.0 { 3 } else { 1 };
        let ray = |degrees: f64, r: f64| {
            let [a, b] = direction(degrees, polar.zero);
            [center[0] + a * r, center[1] + b * r]
        };
        let room = Room {
            along: Along::Up,
            size: self.small(),
            within: [0.0, radius as f32 - self.small()],
            fine: self.has_fine,
            measure: self.canvas.measure,
            words: self.canvas.words,
        };
        ticks.update(&Line::named(out, &polar.radius), &polar.radius.unit, &room);
        for tick in ticks.list().iter().filter(|t| t.at > 1.0) {
            let weight = if tick.weight == Weight::Fine {
                Weight::Fine
            } else {
                Weight::Main
            };
            self.ring(weight, center, f64::from(tick.at));
        }
        for k in 0..spokes * fine {
            let degrees = 360.0 * f64::from(k) / f64::from(spokes * fine);
            let is_main = k % fine == 0;
            if is_main || self.has_fine {
                // fine spokes run together near the middle
                let from = if is_main { 0.0 } else { radius / 3.0 };
                let weight = if is_main { Weight::Main } else { Weight::Fine };
                self.grid_line(
                    weight,
                    [ray(degrees, from), ray(degrees, radius)].into_iter(),
                );
            }
        }
        self.ring(Weight::Zero, center, radius);
        for k in 0..spokes {
            let degrees = 360.0 * f64::from(k) / f64::from(spokes);
            self.text.clear();
            write_alone(self.text, degrees, &Unit::none(), false);
            self.text.push('°');
            self.rim(center, radius, direction(degrees, polar.zero));
        }
        for tick in ticks.list() {
            // the middle has its spokes
            let Some(text) = ticks.number(tick).filter(|_| tick.at > 1.0) else {
                continue;
            };
            self.text.clear();
            self.text.push_str(text);
            let at = center[1] as f32 - tick.at;
            // beside the upright spoke
            self.number(Edge::Inside, |w, _| [center[0] as f32 + 3.0 + w / 2.0, at]);
        }
    }

    pub(super) fn triangle_grid(&mut self, triangle: &Triangle, corners: [[f64; 2]; 3], base: f32) {
        let side = hypot(corners[0][0] - corners[2][0], corners[0][1] - corners[2][1]);
        let (main, fine) = if side >= 260.0 { (10, 2) } else { (5, 2) };
        let along =
            |a: [f64; 2], b: [f64; 2], t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        for k in 1..main * fine {
            let is_main = k % fine == 0;
            if !is_main && !self.has_fine {
                continue;
            }
            let t = f64::from(k) / f64::from(main * fine);
            let weight = if is_main { Weight::Main } else { Weight::Fine };
            for i in 0..3 {
                // where the part of corner i is t
                let (a, b, c) = (corners[i], corners[(i + 1) % 3], corners[(i + 2) % 3]);
                self.grid_line(weight, [along(b, a, t), along(c, a, t)].into_iter());
            }
        }
        let [a, b, c] = corners;
        self.grid_line(Weight::Zero, [a, b, c, a].into_iter());
        // each side counts the part of the corner it runs to, against the clock
        for i in 0..3 {
            let (to, from) = (corners[i], corners[(i + 2) % 3]);
            for k in (0..main).filter(|k| k % 2 == 0 && *k > 0) {
                let t = f64::from(k) / f64::from(main);
                self.text.clear();
                write_alone(
                    self.text,
                    (triangle.whole * 1e9 * t).round() * decimal(1.0, -9),
                    &Unit::none(),
                    false,
                );
                let p = along(from, to, t).map(|v| v as f32);
                self.number(Edge::Rim, |w, h| match i {
                    0 => [p[0], p[1] + h / 2.0 + 3.0],
                    1 => [p[0] + w / 2.0 + 5.0, p[1]],
                    _ => [p[0] - w / 2.0 - 5.0, p[1]],
                });
            }
        }
        for (i, name) in triangle.corners.iter().enumerate() {
            let p = corners[i].map(|v| v as f32);
            let row = self.row();
            self.text.clear();
            self.text.push_str(name);
            let y = if i == 1 {
                p[1] - row * 0.6
            } else {
                base - row * 0.5
            };
            self.title(Edge::Rim, [p[0], y], 0.5);
        }
    }
}

/// `x` as a reactance: `j25`, `−j25`.
fn reactance(out: &mut String, x: f64) {
    if x < 0.0 {
        out.push('\u{2212}');
    }
    out.push('j');
    write_alone(out, x.abs(), &Unit::none(), false);
}
