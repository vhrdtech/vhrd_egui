//! Bars, regions, rules, contours, circles and arrows.

use super::{FAR, Pen, Sweep};
use crate::chart::{Circle, Grow, Rule};
use crate::data::{Bins, Contours};
use crate::labels::{Wanted, place};
use crate::math::hypot;
use crate::place::Place;
use crate::scale::Placed;
use crate::scene::{Form, LeftOut, Part};
use crate::unit::Unit;

impl Pen<'_> {
    /// Bars between the edges of bins. Where bins are narrower than a pixel, the highest of each pixel; a bar that is
    /// not 0 is at least a pixel high, so that a rare count is seen.
    pub(super) fn bars(&mut self, bins: &Bins, grow: Grow) {
        let Place::Xy { x, y, .. } = self.place.clone() else {
            return;
        };
        let (along, tall, i) = match grow {
            Grow::Up => (&x, &y, 0),
            Grow::Right => (&y, &x, 1),
        };
        let ends = [self.rect.min[i], self.rect.max[i]].map(f64::from);
        let s = bins.series();
        let Some(sweep) = Sweep::new(s, along.clone(), ends, self.pixels) else {
            return;
        };
        let mut rows = sweep.rows();
        // the bin that starts before the pane, and no bin after the last edge
        rows.start = rows.start.saturating_sub(1);
        rows.end = rows.end.min(bins.len());
        if rows.is_empty() {
            return;
        }
        let low = tall.ends()[0];
        let foot = |v: f64| tall.px(v).unwrap_or(low);
        let base = foot(0.0);
        let from = self.scene.points.len();
        if rows.len() > sweep.count() {
            let half = 0.5 / self.pixels;
            let sides = |middle: f64| [middle - half, middle + half];
            for (middle, rows) in sweep.pixels(rows) {
                let found = s.levels().extremes(s.y(), rows.clone());
                if let Some(lows) = bins.lows()
                    && found.is_some()
                {
                    // from the lowest foot to the highest top, or the other way round
                    let feet = lows.levels().extremes(lows.y(), rows);
                    let ends = [found.lo.min(feet.lo), found.hi.max(feet.hi)];
                    self.bar(grow, sides(middle), tall, foot(ends[0]), ends[1]);
                } else if found.is_some() {
                    self.bar(grow, sides(middle), tall, base, found.hi.max(0.0));
                    self.bar(grow, sides(middle), tall, base, found.lo.min(0.0));
                }
            }
        } else {
            for row in rows {
                let Some((edges, height)) = bins.bin(row) else {
                    continue;
                };
                // the first edge of a log axis may be 0
                let px = edges.map(|e| along.px(e).unwrap_or(along.ends()[0]));
                let (a, b) = (px[0].min(px[1]), px[0].max(px[1]));
                let apart = if b - a >= 4.0 { 0.5 } else { 0.0 };
                if height == 0.0 {
                    continue;
                }
                let under = bins.base(row);
                let sides = [a + apart, b - apart];
                self.bar(grow, sides, tall, foot(under), under + height);
            }
        }
        self.line.from = self.scene.points.len();
        if let Some(points) = self.since(from) {
            self.add(Form::Rects {
                points,
                ink: self.stroke.ink,
                strength: 0.75,
            });
        }
    }

    fn bar(&mut self, grow: Grow, sides: [f64; 2], tall: &Placed, base: f64, height: f64) {
        if height == 0.0 || !height.is_finite() {
            return;
        }
        let [a, b, base] = [sides[0], sides[1], base].map(|v| v.clamp(-FAR, FAR));
        let mut top = tall.px(height).unwrap_or(tall.ends()[0]).clamp(-FAR, FAR);
        let least = 1.0 / self.pixels;
        if (top - base).abs() < least {
            let up = (tall.ends()[1] - tall.ends()[0]).signum() * height.signum();
            top = base + up * least;
        }
        let corners = match grow {
            Grow::Up => [[a, base.min(top)], [b, base.max(top)]],
            Grow::Right => [[base.min(top), a], [base.max(top), b]],
        };
        let [min, max] = corners.map(|p| p.map(|v| v as f32));
        self.scene.points.extend([min, max]);
        let (start, end, tip) = match grow {
            Grow::Up => ([a, top], [b, top], [f64::midpoint(a, b), top]),
            Grow::Right => ([top, a], [top, b], [top, f64::midpoint(a, b)]),
        };
        if grow == Grow::Up {
            self.note(tip);
        }
        self.taken
            .line(start.map(|v| v as f32), end.map(|v| v as f32));
        self.anchor(tip);
    }

    pub(super) fn region(&mut self, x: Option<[f64; 2]>, y: Option<[f64; 2]>) {
        let Place::Xy { x: across, .. } = &self.place else {
            return;
        };
        let mut corners = [self.rect.min, self.rect.max];
        let low = across.ends()[0];
        let px = x.map(|x| x.map(|v| across.px(v).unwrap_or(low)));
        let py = y.and_then(|[a, b]| Some([self.up(a)?, self.up(b)?]));
        if y.is_some() && py.is_none() {
            return;
        }
        for (i, ends) in [px, py].into_iter().enumerate() {
            let Some([a, b]) = ends else { continue };
            corners[0][i] = corners[0][i].max(a.min(b) as f32);
            corners[1][i] = corners[1][i].min(a.max(b) as f32);
            if corners[0][i] >= corners[1][i] {
                return;
            }
        }
        let points = self.scene.add_points(corners);
        self.line.from = self.scene.points.len();
        self.add(Form::Rects {
            points,
            ink: self.stroke.ink,
            strength: 0.12,
        });
        let [min, max] = corners.map(|p| p.map(f64::from));
        // the name stands within, at the top
        let top = min[1] + f64::from(self.font) * 1.5;
        [0.25, 0.5, 0.75]
            .into_iter()
            .for_each(|t| self.anchor([min[0] + (max[0] - min[0]) * t, top.min(max[1])]));
    }

    pub(super) fn rule(&mut self, rule: Rule) {
        let [min, max] = [self.rect.min, self.rect.max].map(|p| p.map(f64::from));
        let ends = match rule {
            Rule::X(v) => self
                .across([v, v])
                .map(|x| [[f64::from(x[0]), min[1]], [f64::from(x[0]), max[1]]]),
            Rule::Y(v) => self.up(v).map(|y| [[min[0], y], [max[0], y]]),
        };
        let Some([a, b]) = ends else { return };
        self.to(Some(a));
        self.to(Some(b));
        self.end();
        for k in 1..8 {
            let t = f64::from(k) / 8.0;
            self.anchor([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }

    /// Lines of equal value, each level with its number once where it has room.
    pub(super) fn contours(&mut self, contours: &Contours) {
        for (row, contour) in contours.list().iter().enumerate() {
            contour.lines.iter().for_each(|line| self.curve(line));
            let Some(longest) = contour.lines.first() else {
                continue;
            };
            let mut number = std::mem::take(self.text);
            number.clear();
            crate::unit::write_alone(&mut number, contour.level, &Unit::none(), false);
            let (at, len) = (self.place.clone(), longest.len());
            let (side, lift) = (self.side, self.lift);
            let places = |_: f32| {
                let at = &at;
                (0..8).filter_map(move |k| {
                    let [x, y] = longest.point(len * k / 8);
                    at.px(side, [x, y + lift]).map(|p| p.map(|v| v as f32))
                })
            };
            let wanted = Wanted {
                text: &number,
                size: self.font * 0.85,
                ink: self.stroke.ink,
                or: LeftOut {
                    pane: self.pane,
                    part: Part::Name(self.layer),
                    row: Some(row),
                },
                within: self.rect,
                about: None,
            };
            place((self.scene, self.taken, self.measure), &wanted, places);
            *self.text = number;
        }
    }

    pub(super) fn circle(&mut self, circle: &Circle) {
        circle.corners().for_each(|p| self.to(self.at(p)));
        self.end();
    }

    pub(super) fn arrow(&mut self, [from, to]: [[f64; 2]; 2]) {
        const HEAD: f64 = 6.0;
        let Some((a, b)) = self.at(from).zip(self.at(to)) else {
            return;
        };
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = hypot(d[0], d[1]);
        if len == 0.0 {
            return;
        }
        self.to(Some(a));
        self.to(Some(b));
        self.end();
        let head = HEAD.min(len / 2.0) / len;
        let (back, side) = (d.map(|v| v * head), [-d[1] * head * 0.4, d[0] * head * 0.4]);
        let tip = |s: f64| [b[0] - back[0] + side[0] * s, b[1] - back[1] + side[1] * s];
        let ends = [tip(1.0), b, tip(-1.0)];
        if ends.iter().all(|p| self.rect.holds(p.map(|v| v as f32))) {
            let points = self.scene.add_points(ends.map(|p| p.map(|v| v as f32)));
            self.line.from = self.scene.points.len();
            let ink = self.stroke.ink;
            self.add(Form::Fill {
                points,
                ink,
                strength: 1.0,
            });
        }
    }
}
