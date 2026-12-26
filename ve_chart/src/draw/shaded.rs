//! Boxes, and points and circles with a colour each.

use super::{FAR, Pen};
use crate::chart::{Circle, Role, Symbol};
use crate::data::{Boxes, GapWhy, Hull, Series, Shades};
use crate::place::Rect;
use crate::scene::{Form, Ink, Run};

/// More points with a colour each than this are one raster, where each place has the strongest colour of its points.
const POINTS_MAX: usize = 4_096;
/// Points under this strength have an edge, or they were lost on the ground.
const FAINT: u8 = 80;
/// The strength of a filled circle or box.
const FILLED: f32 = 0.75;

fn ink(strength: u8) -> Ink {
    match strength {
        0 => Ink::Role(Role::Quiet),
        strength => Ink::Heat(strength),
    }
}

impl Pen<'_> {
    /// Rectangles between two corners each. One narrower than a pixel is a pixel wide, and those of one height that start
    /// in the same pixel are one, in the strongest of their colours.
    pub(super) fn boxes(&mut self, boxes: &Boxes, shades: Option<&Shades>) {
        let from = self.scene.points.len();
        let mut strengths = std::mem::take(self.scratch);
        strengths.clear();
        let top = boxes.depth() - 1;
        if boxes.hull(top, 0).is_some() {
            self.box_group(boxes, (top, 0), shades, &mut strengths);
        }
        self.line.from = self.scene.points.len();
        if shades.is_some() {
            self.by_strength(from, &strengths);
        } else if let Some(points) = self.since(from) {
            self.add(Form::Rects {
                points,
                ink: self.stroke.ink,
                strength: FILLED,
            });
        }
        *self.scratch = strengths;
    }

    /// Draws a group as one box where it is as wide as a pixel, else what is in it.
    fn box_group(
        &mut self,
        boxes: &Boxes,
        (level, at): (usize, usize),
        shades: Option<&Shades>,
        out: &mut Vec<u32>,
    ) {
        let strongest = |rows: &[usize]| {
            let all = |s: &Shades| rows.iter().map(|row| s.strength(*row)).max();
            u32::from(shades.and_then(all).unwrap_or(0))
        };
        let Some(hull) = boxes.hull(level, at) else {
            return;
        };
        let Some([lo, hi]) = self.on_screen(hull) else {
            return self.box_parts(boxes, (level, at), shades, out);
        };
        if self.is_off(lo, hi) {
            self.note(lo);
            self.note(hi);
            return;
        }
        let is_thin = |i: usize| (hi[i] - lo[i]) * self.pixels <= 1.0;
        if is_thin(0) && (hull.is_lane || is_thin(1)) {
            self.one_box([lo, hi], strongest(boxes.rows(level, at)), out);
        } else {
            self.box_parts(boxes, (level, at), shades, out);
        }
    }

    fn box_parts(
        &mut self,
        boxes: &Boxes,
        (level, at): (usize, usize),
        shades: Option<&Shades>,
        out: &mut Vec<u32>,
    ) {
        if let Some(level) = level.checked_sub(1) {
            for at in Boxes::under(at) {
                self.box_group(boxes, (level, at), shades, out);
            }
            return;
        }
        for row in boxes.rows(0, at) {
            if let Some(ends) = self.on_screen(&boxes.one(*row)) {
                self.one_box(ends, shades.map_or(0, |s| s.strength(*row).into()), out);
            }
        }
    }

    fn on_screen(&self, hull: &Hull) -> Option<[[f64; 2]; 2]> {
        let up = |[x, y]: [f64; 2]| [x, y + self.lift];
        self.place.hull(self.side, up(hull.lo), up(hull.hi))
    }

    /// Whether a box lies off the pane.
    fn is_off(&self, lo: [f64; 2], hi: [f64; 2]) -> bool {
        (0..2).any(|i| hi[i] < f64::from(self.rect.min[i]) || lo[i] > f64::from(self.rect.max[i]))
    }

    fn one_box(&mut self, [lo, hi]: [[f64; 2]; 2], strength: u32, out: &mut Vec<u32>) {
        if self.is_off(lo, hi) {
            self.note(lo);
            return;
        }
        let least = 1.0 / self.pixels;
        let cut = |v: f64, i: usize| (v as f32).clamp(self.rect.min[i], self.rect.max[i]);
        let min = [cut(lo[0], 0), cut(lo[1], 1)];
        let max = [
            cut(hi[0].max(lo[0] + least), 0),
            cut(hi[1].max(lo[1] + least), 1),
        ];
        // the box before starts in the same pixel, and what was put into it reaches into the next one at most
        let pixel = |x: f32| (f64::from(x) * self.pixels).floor();
        let is_thin = |a: f32, b: f32, pixels: f64| f64::from(b - a) <= least * pixels * 1.01;
        if let ([.., first, end], Some(before)) = (&mut self.scene.points[..], out.last_mut())
            && first[1] == min[1]
            && end[1] == max[1]
            && pixel(first[0]) == pixel(min[0])
            && is_thin(first[0], end[0], 2.0)
            && is_thin(min[0], max[0], 1.0)
        {
            end[0] = end[0].max(max[0]);
            *before = strength.max(*before);
            return;
        }
        self.scene.points.extend([min, max]);
        out.push(strength);
        let middle = min[0].midpoint(max[0]);
        // a text has no room in an upright bar this narrow, and would stand across it
        if max[0] - min[0] < self.font {
            self.taken.line([middle, min[1]], [middle, max[1]]);
        } else {
            for y in [min[1], max[1]] {
                self.taken.line([min[0], y], [max[0], y]);
            }
        }
        self.anchor([middle, min[1]].map(f64::from));
    }

    /// Makes a shape for each colour of the boxes since `from`, the strongest on top.
    fn by_strength(&mut self, from: usize, strengths: &[u32]) {
        let count = strengths.len();
        let points = &mut self.scene.points;
        // how many boxes are weaker, for each strength
        let mut starts = [0usize; 257];
        for s in strengths.iter() {
            starts[*s as usize + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let ends = starts;
        points.resize(from + 4 * count, [0.0; 2]);
        for (i, s) in strengths.iter().enumerate() {
            let to = &mut starts[*s as usize];
            let (source, target) = (from + 2 * i, from + 2 * (count + *to));
            points.copy_within(source..source + 2, target);
            *to += 1;
        }
        points.copy_within(from + 2 * count.., from);
        points.truncate(from + 2 * count);
        self.line.from = points.len();
        for (strength, of) in ends.windows(2).enumerate() {
            if of[0] < of[1] {
                let points = Run {
                    from: (from + 2 * of[0]) as u32,
                    to: (from + 2 * of[1]) as u32,
                };
                self.add(Form::Rects {
                    points,
                    ink: ink(strength as u8),
                    strength: FILLED,
                });
            }
        }
    }

    /// A symbol at each point in the colour of its value, the strongest on top.
    pub(super) fn shaded(&mut self, s: &Series, shades: &Shades, symbol: Symbol, size: f32) {
        let sorted = self.sweep(s).map(|sweep| sweep.rows());
        let seen = sorted.unwrap_or(0..s.len());
        let mut rows = std::mem::take(self.scratch);
        rows.clear();
        for row in s.runs(seen).flatten() {
            let Some(p) = self.at(s.point(row)) else {
                continue;
            };
            self.note(p);
            if self.rect.holds(p.map(|v| v as f32)) {
                rows.push(row as u32);
            }
        }
        if rows.len() > POINTS_MAX {
            self.shaded_raster(s, shades, &rows, size);
        } else {
            rows.sort_unstable_by_key(|row| (shades.strength(*row as usize), *row));
            let strength = |row: &u32| shades.strength(*row as usize);
            for run in rows.chunk_by(|a, b| strength(a) == strength(b)) {
                let from = self.scene.points.len();
                run.iter()
                    .for_each(|row| self.symbol(s.point(*row as usize)));
                let strength = strength(&run[0]);
                self.end_symbols(from, symbol, size, ink(strength));
                if strength > 0 && strength < FAINT && symbol == Symbol::Dot {
                    let from = self.scene.points.len();
                    run.iter()
                        .for_each(|row| self.symbol(s.point(*row as usize)));
                    self.end_symbols(from, Symbol::Ring, size, Ink::Role(Role::Quiet));
                }
            }
        }
        *self.scratch = rows;
        self.left_out(s, size);
    }

    /// The points that are not trusted or left out, as quiet rings.
    pub(super) fn left_out(&mut self, s: &Series, size: f32) {
        let from = self.scene.points.len();
        for gap in s.gaps().iter().filter(|g| g.why != GapWhy::NotRecorded) {
            gap.rows.clone().for_each(|row| self.symbol(s.point(row)));
        }
        self.end_symbols(from, Symbol::Ring, size, Ink::Role(Role::Quiet));
    }

    fn shaded_raster(&mut self, s: &Series, shades: &Shades, rows: &[u32], size: f32) {
        let cell = size.max(2.0);
        let count = self
            .rect
            .size()
            .map(|v| (v / cell).ceil().clamp(1.0, 1_024.0) as usize);
        let from = self.scene.bytes.len();
        self.scene.bytes.resize(from + count[0] * count[1], 0);
        for row in rows {
            let Some(p) = self.at(s.point(*row as usize)) else {
                continue;
            };
            let at = |i: usize| {
                let share = (p[i] as f32 - self.rect.min[i]) / self.rect.size()[i];
                ((share * count[i] as f32).max(0.0) as usize).min(count[i] - 1)
            };
            let byte = &mut self.scene.bytes[from + at(1) * count[0] + at(0)];
            *byte = (*byte).max(shades.strength(*row as usize));
        }
        let bytes = Run {
            from: from as u32,
            to: self.scene.bytes.len() as u32,
        };
        let rect: Rect = self.rect;
        self.add(Form::Raster {
            rect,
            size: count.map(|v| v as u32),
            bytes,
        });
    }

    /// Circles filled with the colour of their value.
    pub(super) fn discs(&mut self, list: &[Circle], shades: &Shades) {
        let own = self.stroke.ink;
        for (row, circle) in list.iter().enumerate() {
            self.stroke.ink = ink(shades.strength(row));
            let from = self.scene.points.len();
            for p in circle.corners().skip(1) {
                if let Some(p) = self.at(p) {
                    self.scene.points.push(p.map(|v| v.clamp(-FAR, FAR) as f32));
                }
            }
            self.line.from = self.scene.points.len();
            if let Some(points) = self.since(from) {
                self.add(Form::Fill {
                    points,
                    ink: self.stroke.ink,
                    strength: FILLED,
                });
            }
            // its edge in the look of the layer, or the faintest colours were lost on a light ground
            self.stroke.ink = own;
            self.circle(circle);
        }
    }
}
