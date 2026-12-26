//! Lines, symbols and areas along a series.

use std::ops::Range;

use super::sleeve::Sleeve;
use super::{FAR, Pen};
use crate::chart::{Look, Role, Symbol};
use crate::data::{Band, GapWhy, Levels, Series};
use crate::hit::nearest_row;
use crate::place::{Place, Rect};
use crate::scene::{Form, Ink, Part, Stroke};

/// More rows than this many a pixel are drawn as their lowest and highest value.
const ROWS_A_PIXEL: usize = 3;
/// The most parts of an unsorted series that a frame looks at; what it draws counts too.
const STEPS_MAX: u32 = 8_000;
/// The most boxes that stand for an unsorted series with more parts than that.
const BLOCKS_MAX: usize = 4_096;

/// What a walk over an unsorted series comes to.
enum Met {
    /// One row.
    Row(usize),
    /// The first of rows that are in one pixel or straight on to the next ones, and where it is on screen.
    Small(usize, [f64; 2]),
    /// Rows off the pane.
    Away(Range<usize>),
}

impl Pen<'_> {
    /// The line through `s`, broken at its gaps and missing values.
    pub(super) fn curve(&mut self, s: &Series) {
        let Some(sweep) = self.sweep(s) else {
            return self.free_curve(s);
        };
        let rows = sweep.rows();
        if rows.len() <= sweep.count() * ROWS_A_PIXEL {
            // the neighbours off the pane, to which the line leads
            let wide = rows.start.saturating_sub(1)..(rows.end + 1).min(s.len());
            for run in s.runs(wide) {
                run.for_each(|row| self.to(self.at(s.point(row))));
                self.end();
            }
            return;
        }
        for run in s.runs(rows) {
            let mut before = None;
            let mut is_slope = false;
            for (middle, rows) in sweep.pixels(run) {
                if rows.len() <= ROWS_A_PIXEL {
                    rows.for_each(|row| self.to(self.at(s.point(row))));
                    continue;
                }
                let found = s.levels().extremes(s.y(), rows.clone());
                if !found.is_some() {
                    self.end();
                    continue;
                }
                let Some((lo, hi)) = self.up(found.lo).zip(self.up(found.hi)) else {
                    continue;
                };
                // noise reaches what the pixel before did, and its rows are not worth a look
                let is_new = before.is_some_and(|(lo, hi): (f64, f64)| {
                    hi.min(found.hi) - lo.max(found.lo) < (found.hi - found.lo) / 2.0
                });
                before = Some((found.lo, found.hi));
                is_slope = (is_new || is_slope) && !found.holes;
                if is_slope {
                    let [first, last] = [rows.start, rows.end - 1].map(|row| s.point(row));
                    let ends = [first[1].min(last[1]), first[1].max(last[1])];
                    // a slope or the tip of a peak, not a stroke a pixel: each end where it is
                    let past = [(ends[0] > found.lo, lo), (ends[1] < found.hi, hi)];
                    is_slope = !(past[0].0 && past[1].0);
                    if is_slope {
                        self.to(self.at(first));
                        for (_, tip) in past.into_iter().filter(|(is_past, _)| *is_past) {
                            self.on_to(Some([middle, tip]));
                            self.anchor([middle, tip]);
                        }
                        self.to(self.at(last));
                        continue;
                    }
                }
                // on from the end that is nearer, so that no stroke doubles back
                let last = self.line.last.map_or(lo, |p| p[1]);
                let (a, b) = if (lo - last).abs() <= (hi - last).abs() {
                    (lo, hi)
                } else {
                    (hi, lo)
                };
                self.on_to(Some([middle, a]));
                self.on_to(Some([middle, b]));
                if found.holes {
                    self.end();
                }
                if let Some([a, b]) = super::clip(&self.rect, [middle, a], [middle, b]) {
                    self.taken.line(a.map(|v| v as f32), b.map(|v| v as f32));
                    self.anchor(if a[1] < b[1] { a } else { b });
                }
            }
            self.end();
        }
    }

    fn free_curve(&mut self, s: &Series) {
        // what a point costs beside looking at its part
        const EACH: u32 = 1;
        let width = 0.25 / self.pixels;
        let mut sleeve: Option<Sleeve> = None;
        let is_done = self.walk(s, &mut |pen, part| match part {
            Met::Small(_, p) => {
                let needed = match &mut sleeve {
                    Some(sleeve) => sleeve.next(p),
                    None => Some(sleeve.insert(Sleeve::new(p, width)).last()),
                };
                needed.map_or(0, |p| {
                    pen.to(Some(p));
                    EACH
                })
            }
            Met::Row(row) => {
                pen.end_sleeve(&mut sleeve);
                pen.to(pen.at(s.point(row)));
                EACH
            }
            Met::Away(rows) => {
                pen.end_sleeve(&mut sleeve);
                pen.to(pen.at(s.point(rows.start)));
                pen.to(pen.at(s.point(rows.end - 1)));
                EACH
            }
        });
        if !is_done {
            self.blocks(s);
        }
    }

    /// Draws the line on to the last point of a sleeve.
    fn end_sleeve(&mut self, sleeve: &mut Option<Sleeve>) {
        if let Some(sleeve) = sleeve.take() {
            self.to(Some(sleeve.last()));
        }
    }

    /// Whether a look at some of its smallest nodes already tells that an unsorted series is far too much for a frame, so
    /// that no time goes into the start of it.
    fn is_too_much(&self, s: &Series) -> bool {
        const LOOKS: usize = 64;
        /// Fewer rows apart on screen than this are chance.
        const APART_MIN: usize = 8;
        let nodes = s.levels().count(0);
        if s.len() < STEPS_MAX as usize * LOOKS / APART_MIN {
            return false;
        }
        let looks = (0..LOOKS).filter(|k| {
            let at = k * nodes / LOOKS;
            self.node(s, 0, at)
                .is_some_and(|hull| !self.is_away(&hull) && !self.is_small(s, (0, at), &hull))
        });
        looks.count() >= APART_MIN
    }

    /// Whether a box lies off the pane.
    fn is_away(&self, [lo, hi]: &[[f64; 2]; 2]) -> bool {
        (0..2).any(|i| hi[i] < f64::from(self.rect.min[i]) || lo[i] > f64::from(self.rect.max[i]))
    }

    /// Whether the rows of a node, whose box is `hull`, are within a pixel or look straight.
    fn is_small(&self, s: &Series, (level, at): (usize, usize), [lo, hi]: &[[f64; 2]; 2]) -> bool {
        (0..2).all(|i| (hi[i] - lo[i]) * self.pixels <= 1.0)
            || self.is_straight(s.levels().bend(level, at))
    }

    /// Goes over the runs of an unsorted series, leaving out what a pixel holds or the pane does not. `false` where that
    /// is too much for a frame; what was drawn is then taken back.
    fn walk(&mut self, s: &Series, see: &mut impl FnMut(&mut Self, Met) -> u32) -> bool {
        if self.is_too_much(s) {
            return false;
        }
        let (shapes, points) = (self.scene.shapes.len(), self.scene.points.len());
        let top = s.levels().depth() - 1;
        let mut steps = 0;
        for run in s.runs(0..s.len()) {
            for at in 0..s.levels().count(top) {
                if !self.walk_node(s, &run, (top, at), &mut steps, see) {
                    self.scene.shapes.truncate(shapes);
                    self.scene.points.truncate(points);
                    self.line = super::Open {
                        from: points,
                        ..Default::default()
                    };
                    return false;
                }
            }
            self.end();
        }
        true
    }

    fn walk_node(
        &mut self,
        s: &Series,
        run: &Range<usize>,
        (level, at): (usize, usize),
        steps: &mut u32,
        see: &mut impl FnMut(&mut Self, Met) -> u32,
    ) -> bool {
        let all = Levels::rows(level, at, s.len());
        let rows = all.start.max(run.start)..all.end.min(run.end);
        if rows.is_empty() {
            return true;
        }
        *steps += 1;
        if *steps > STEPS_MAX {
            return false;
        }
        if rows == all
            && let Some(hull) = self.node(s, level, at)
        {
            if self.is_away(&hull) {
                *steps += see(self, Met::Away(rows));
                return true;
            }
            let start = s.levels().start(level, at).and_then(|p| self.at(p));
            if let Some(start) = start
                && self.is_small(s, (level, at), &hull)
            {
                *steps += see(self, Met::Small(rows.start, start));
                if rows.end == run.end {
                    *steps += see(self, Met::Row(rows.end - 1));
                }
                return true;
            }
        }
        if level == 0 {
            *steps += rows.map(|row| see(self, Met::Row(row))).sum::<u32>();
            return true;
        }
        s.levels()
            .under(level, at)
            .all(|child| self.walk_node(s, run, (level - 1, child), steps, see))
    }

    /// Whether rows that are off a straight way by `bend` in x and y look straight.
    fn is_straight(&self, bend: [f64; 2]) -> bool {
        const OFF_MAX: f64 = 0.25;
        self.place
            .per_unit(self.side)
            .is_some_and(|per| (0..2).all(|i| bend[i] * per[i] * self.pixels <= OFF_MAX))
    }

    /// The box on screen of a node without missing values.
    fn node(&self, s: &Series, level: usize, at: usize) -> Option<[[f64; 2]; 2]> {
        let [x, y] = s.levels().bounds(s.x(), level, at);
        let is_whole = !x.holes && !y.holes && x.is_some() && y.is_some();
        is_whole
            .then(|| {
                self.place.hull(
                    self.side,
                    [x.lo, y.lo + self.lift],
                    [x.hi, y.hi + self.lift],
                )
            })
            .flatten()
    }

    /// Where an unsorted series runs, as boxes.
    fn blocks(&mut self, s: &Series) {
        let levels = s.levels();
        let level = (0..levels.depth()).find(|l| levels.count(*l) <= BLOCKS_MAX);
        let Some(level) = level else { return };
        let from = self.scene.points.len();
        for at in 0..levels.count(level) {
            if let Some([lo, hi]) = self.node(s, level, at) {
                let cut = |p: [f64; 2]| {
                    let at = |i: usize| (p[i] as f32).clamp(self.rect.min[i], self.rect.max[i]);
                    [at(0), at(1)]
                };
                let (lo, hi) = (cut(lo), cut(hi));
                self.scene.points.extend([lo, hi]);
                self.anchor([f64::from(lo[0].midpoint(hi[0])), f64::from(lo[1])]);
            }
        }
        if let Some(points) = self.since(from) {
            self.add(Form::Rects {
                points,
                ink: self.stroke.ink,
                strength: 0.5,
            });
        }
        self.line.from = self.scene.points.len();
    }

    /// The symbol of `look` here and there on the line through `s`, elsewhere for each series, so that two lines on each
    /// other are told apart.
    pub(super) fn along(&mut self, s: &Series, look: &Look) {
        /// From one symbol to the next, and between those of two series, in points.
        const APART: f64 = 80.0;
        const MOVED: f64 = 23.0;
        let Place::Xy { x, .. } = &self.place else {
            return;
        };
        let x = x.clone();
        let n = match look.role {
            Role::Series(n) => f64::from(n),
            _ => 0.0,
        };
        let [left, right] = [self.rect.min[0], self.rect.max[0]].map(f64::from);
        let start = left + (n * MOVED) % APART;
        let cells = ((right - start) / APART).max(0.0).ceil() as usize;
        let from = self.scene.points.len();
        let is_sorted = self.sweep(s).is_some();
        if is_sorted {
            for k in 0..cells {
                let middle = start + (k as f64 + 0.5) * APART;
                let Some(row) = nearest_row(s, x.value(middle)) else {
                    continue;
                };
                let point = s.point(row);
                let is_near = x
                    .px(point[0])
                    .is_some_and(|px| (px - middle).abs() <= APART / 2.0);
                if is_near {
                    self.symbol(point);
                }
            }
        } else if s.len() <= STEPS_MAX as usize {
            let mut last = None;
            for point in (0..s.len()).map(|row| s.point(row)) {
                let Some(px) = self.at(point).map(|p| p[0]) else {
                    continue;
                };
                let cell = ((px - start) / APART).floor();
                if cell >= 0.0 && last.replace(cell) != Some(cell) {
                    self.symbol(point);
                }
            }
        }
        self.end_symbols(from, look.symbol, look.size, self.stroke.ink);
    }

    /// A symbol at each point; those not trusted or left out as quiet rings.
    pub(super) fn symbols(&mut self, s: &Series, symbol: Symbol, size: f32) {
        let from = self.scene.points.len();
        let Some(sweep) = self.sweep(s) else {
            let is_done = self.walk(s, &mut |pen, part| match part {
                Met::Row(row) | Met::Small(row, _) => {
                    pen.symbol(s.point(row));
                    2
                }
                Met::Away(_) => 0,
            });
            if !is_done {
                return self.blocks(s);
            }
            return self.end_symbols(from, symbol, size, self.stroke.ink);
        };
        let rows = sweep.rows();
        if rows.len() > sweep.count() * ROWS_A_PIXEL {
            for run in s.runs(rows) {
                for (middle, rows) in sweep.pixels(run) {
                    let found = s.levels().extremes(s.y(), rows);
                    let ends = if found.is_some() {
                        self.up(found.lo).zip(self.up(found.hi))
                    } else {
                        None
                    };
                    if let Some((lo, hi)) = ends {
                        // one point is as high as its symbol
                        let half = f64::from(size) / 2.0;
                        self.upright(middle, lo + half, hi - half);
                    }
                }
            }
            return self.end_segments(from, 1.0 / self.pixels as f32);
        }
        for run in s.runs(rows.clone()) {
            run.for_each(|row| self.symbol(s.point(row)));
        }
        self.end_symbols(from, symbol, size, self.stroke.ink);
        let from = self.scene.points.len();
        for gap in s.gaps().iter().filter(|g| g.why != GapWhy::NotRecorded) {
            for row in gap.rows.start.max(rows.start)..gap.rows.end.min(rows.end) {
                self.symbol(s.point(row));
            }
        }
        self.end_symbols(from, Symbol::Ring, size, Ink::Role(Role::Quiet));
    }

    pub(super) fn symbol(&mut self, point: [f64; 2]) {
        let Some(p) = self.at(point) else { return };
        self.note(p);
        self.line.from = self.scene.points.len();
        let at = p.map(|v| v as f32);
        if self.rect.holds(at) {
            self.scene.points.push(at);
            self.line.from += 1;
            let r = self.reach;
            self.taken.line([at[0], at[1] - r], [at[0], at[1] + r]);
            self.taken.line([at[0] - r, at[1]], [at[0] + r, at[1]]);
            self.anchor(p);
        }
    }

    pub(super) fn end_symbols(&mut self, from: usize, symbol: Symbol, size: f32, ink: Ink) {
        if let Some(points) = self.since(from) {
            self.add(Form::Symbols {
                points,
                symbol,
                size,
                ink,
            });
        }
    }

    /// Adds an upright line to a run of segments.
    fn upright(&mut self, x: f64, a: f64, b: f64) {
        self.note([x, a]);
        self.note([x, b]);
        let p = |y: f64| [x, y.clamp(-FAR, FAR)];
        if let Some([a, b]) = super::clip(&self.rect, p(a), p(b)) {
            let ends = [a, b].map(|p| p.map(|v| v as f32));
            self.scene.points.extend(ends);
            self.line.from = self.scene.points.len();
            self.taken.line(ends[0], ends[1]);
            self.anchor(if a[1] < b[1] { a } else { b });
        }
    }

    fn end_segments(&mut self, from: usize, width: f32) {
        if let Some(points) = self.since(from) {
            let stroke = Stroke {
                width,
                ..self.stroke
            };
            self.add(Form::Segments { points, stroke });
        }
    }

    /// The errors of the points. Those too close to be told apart are one, from the lowest end to the highest; of more
    /// than a frame can look at there are none.
    pub(super) fn errors(&mut self, s: &Series) {
        const CAP: f64 = 2.5;
        if s.errors().iter().all(Option::is_none) {
            return;
        }
        let rows = match self.sweep(s) {
            Some(sweep) => {
                let rows = sweep.rows();
                if rows.len() * 2 > sweep.count() {
                    return self.joined_errors(s, rows);
                }
                rows
            }
            None if s.len() <= STEPS_MAX as usize / 4 => 0..s.len(),
            None => return,
        };
        let from = self.scene.points.len();
        for row in s.runs(rows).flatten() {
            let point = s.point(row);
            let Some(p) = self.at(point) else { continue };
            for (axis, error) in s.errors().iter().enumerate() {
                let Some(error) = error else { continue };
                let [under, over] = error.at(row, point[axis]);
                let mut ends = [p, p];
                for (end, by) in ends.iter_mut().zip([-under, over]) {
                    let mut to = point;
                    to[axis] += by;
                    // √n of a count of 1 reaches down to 0, which a log axis does not have
                    let far = if axis == 1 {
                        self.up(to[1]).map(|y| [p[0], y])
                    } else {
                        None
                    };
                    if let Some(at) = self.at(to).or(far) {
                        *end = at;
                    }
                }
                let across = 1 - axis;
                let mut cap = [0.0; 2];
                cap[across] = CAP;
                let lines = [ends].into_iter().chain(ends.map(|e| {
                    [
                        [e[0] - cap[0], e[1] - cap[1]],
                        [e[0] + cap[0], e[1] + cap[1]],
                    ]
                }));
                for [a, b] in lines {
                    if let Some(line) = super::clip(&self.rect, a, b) {
                        let line = line.map(|p| p.map(|v| v as f32));
                        self.scene.points.extend(line);
                        self.taken.line(line[0], line[1]);
                    }
                }
            }
        }
        self.line.from = self.scene.points.len();
        self.end_segments(from, 1.0);
    }

    /// The errors up of `rows`, one for each few points of the screen.
    fn joined_errors(&mut self, s: &Series, rows: Range<usize>) {
        const APART: f64 = 3.0;
        let Some(error) = s.errors()[1]
            .as_ref()
            .filter(|_| rows.len() <= STEPS_MAX as usize)
        else {
            return;
        };
        let from = self.scene.points.len();
        let mut open: Option<[f64; 3]> = None;
        for row in s.runs(rows).flatten() {
            let point = s.point(row);
            let [under, over] = error.at(row, point[1]);
            let ends = self.up(point[1] - under).zip(self.up(point[1] + over));
            let Some((p, (low, high))) = self.at(point).zip(ends) else {
                continue;
            };
            let (top, foot) = (low.min(high), low.max(high));
            open = Some(match open {
                Some([x, a, b]) if (p[0] - x).abs() < APART => [x, a.min(top), b.max(foot)],
                before => {
                    if let Some([x, a, b]) = before {
                        self.upright(x, a, b);
                    }
                    [p[0], top, foot]
                }
            });
        }
        if let Some([x, a, b]) = open {
            self.upright(x, a, b);
        }
        self.line.from = self.scene.points.len();
        self.end_segments(from, 1.0);
    }

    /// A stick from the base line to each point.
    pub(super) fn sticks(&mut self, s: &Series) {
        let Some(sweep) = self.sweep(s) else { return };
        let Some(base) = self.up(0.0) else { return };
        let from = self.scene.points.len();
        let rows = sweep.rows();
        let is_dense = rows.len() > sweep.count();
        for run in s.runs(rows) {
            if is_dense {
                for (middle, rows) in sweep.pixels(run) {
                    let found = s.levels().extremes(s.y(), rows);
                    if let Some((lo, hi)) = self.up(found.lo).zip(self.up(found.hi)) {
                        self.upright(middle, lo.max(base), hi.min(base));
                    }
                }
                continue;
            }
            for row in run {
                let point = s.point(row);
                if let (Some(p), Some(y)) = (self.at(point), self.up(point[1])) {
                    self.upright(p[0], base, y);
                }
            }
        }
        self.end_segments(from, self.stroke.width);
    }

    /// The area between `s` and the base line; on a circle, within the line.
    pub(super) fn area(&mut self, s: &Series) {
        const STRENGTH: f32 = 0.22;
        if self.sweep(s).is_none() {
            return self.fill(s, STRENGTH);
        }
        let Some(base) = self.up(0.0) else { return };
        self.strip(s, STRENGTH, |pen, rows| {
            let (lo, hi) = pen.reach(s, rows)?;
            Some([hi.min(base), lo.max(base)])
        });
    }

    pub(super) fn band(&mut self, band: &Band) {
        let (low, high) = (band.low(), band.high());
        self.strip(low, 0.25, |pen, rows| {
            let (a, b) = pen.reach(low, rows.clone())?;
            let (c, d) = pen.reach(high, rows)?;
            Some([b.min(d), a.max(c)])
        });
    }

    /// Where the lowest and the highest value of `rows` are.
    fn reach(&self, s: &Series, rows: Range<usize>) -> Option<(f64, f64)> {
        let found = s.levels().extremes(s.y(), rows);
        if !found.is_some() {
            return None;
        }
        self.up(found.lo).zip(self.up(found.hi))
    }

    /// The area between the two ends that `ends` gives for the rows of each x.
    fn strip(
        &mut self,
        s: &Series,
        strength: f32,
        ends: impl Fn(&Self, Range<usize>) -> Option<[f64; 2]>,
    ) {
        let Some(sweep) = self.sweep(s) else { return };
        let rows = sweep.rows();
        let is_dense = rows.len() > sweep.count() * ROWS_A_PIXEL;
        let wide = rows.start.saturating_sub(1)..(rows.end + 1).min(s.len());
        for run in s.runs(if is_dense { rows } else { wide }) {
            let mut strip = Strip {
                from: self.scene.points.len(),
                last: None,
                strength,
            };
            if is_dense {
                for (middle, rows) in sweep.pixels(run) {
                    let pair = ends(self, rows).map(|[a, b]| [middle, a, b]);
                    self.strip_to(&mut strip, pair);
                }
            } else {
                for row in run {
                    let at = s.point(row)[0];
                    let x = self.across([at, at]).map(|x| f64::from(x[0]));
                    let pair = x.zip(ends(self, row..row + 1)).map(|(x, [a, b])| [x, a, b]);
                    self.strip_to(&mut strip, pair);
                }
            }
            self.strip_to(&mut strip, None);
        }
    }

    /// Adds a pair to a strip, cut at the sides of the pane; `None` ends it.
    fn strip_to(&mut self, strip: &mut Strip, pair: Option<[f64; 3]>) {
        let sides = [self.rect.min[0], self.rect.max[0]].map(f64::from);
        let last = strip.last;
        strip.last = pair;
        let Some(pair) = pair else {
            let points = self.scene.points_since(strip.from);
            if points.len() >= 4 {
                self.add(Form::Strip {
                    points,
                    ink: self.stroke.ink,
                    strength: strip.strength,
                });
            } else {
                self.scene.points.truncate(strip.from);
            }
            strip.from = self.scene.points.len();
            self.line.from = strip.from;
            return;
        };
        let mut put = |[x, a, b]: [f64; 3]| {
            let up = |y: f64| [x as f32, y.clamp(-FAR, FAR) as f32];
            self.scene.points.extend([up(a), up(b)]);
        };
        let cross = |from: [f64; 3], side: f64| {
            let t = (side - from[0]) / (pair[0] - from[0]);
            [
                side,
                from[1] + (pair[1] - from[1]) * t,
                from[2] + (pair[2] - from[2]) * t,
            ]
        };
        if let Some(from) = last {
            let mut crossed = sides.map(|side| {
                ((from[0] < side) != (pair[0] < side) && from[0] != side && pair[0] != side)
                    .then_some(side)
            });
            if from[0] > pair[0] {
                crossed.reverse();
            }
            crossed
                .into_iter()
                .flatten()
                .for_each(|side| put(cross(from, side)));
        }
        if sides[0] <= pair[0] && pair[0] <= sides[1] {
            put(pair);
            let top = [pair[0], pair[1]];
            self.anchor(top);
        }
    }

    /// The area within the closed line `s`.
    pub(super) fn fill(&mut self, s: &Series, strength: f32) {
        let from = self.scene.points.len();
        let put = |pen: &mut Self, row: usize| {
            if let Some(p) = pen.at(s.point(row)) {
                pen.scene.points.push(p.map(|v| v.clamp(-FAR, FAR) as f32));
                pen.line.from = pen.scene.points.len();
            }
        };
        let is_done = self.walk(s, &mut |pen, part| match part {
            Met::Row(row) | Met::Small(row, _) => {
                put(pen, row);
                1
            }
            Met::Away(rows) => {
                put(pen, rows.start);
                put(pen, rows.end - 1);
                2
            }
        });
        let points = self.scene.points_since(from);
        if is_done && points.len() > 2 {
            self.add(Form::Fill {
                points,
                ink: self.stroke.ink,
                strength,
            });
        }
    }

    /// The gaps of `s` behind its line, hatched by their reason. Points left out are drawn themselves.
    pub(super) fn gaps(&mut self, s: &Series, is_line: bool) {
        if s.is_empty() || self.sweep(s).is_none() {
            return;
        }
        let mut last: Option<(Rect, GapWhy)> = None;
        for gap in s.gaps() {
            if !is_line && gap.why != GapWhy::NotRecorded {
                continue;
            }
            let ends = [
                gap.rows.start.saturating_sub(1),
                gap.rows.end.min(s.len() - 1),
            ];
            let Some([a, b]) = self.across(ends.map(|row| s.point(row)[0])) else {
                continue;
            };
            let mut rect = Rect {
                min: [a.min(b), self.rect.min[1]],
                max: [a.max(b).max(a.min(b) + 1.0), self.rect.max[1]],
            };
            if rect.max[0] < self.rect.min[0] || rect.min[0] > self.rect.max[0] {
                continue;
            }
            rect.min[0] = rect.min[0].max(self.rect.min[0]);
            rect.max[0] = rect.max[0].min(self.rect.max[0]);
            match &mut last {
                Some((before, why)) if *why == gap.why && rect.min[0] - before.max[0] < 1.0 => {
                    before.max[0] = before.max[0].max(rect.max[0]);
                }
                _ => {
                    self.hatch(last.replace((rect, gap.why)));
                }
            }
        }
        self.hatch(last);
    }

    fn hatch(&mut self, gap: Option<(Rect, GapWhy)>) {
        if let Some((rect, why)) = gap {
            self.scene
                .add(self.pane, Part::Gap(self.layer), Form::Hatch { rect, why });
        }
    }

    /// Where two x are, on axes at a right angle.
    pub(super) fn across(&self, x: [f64; 2]) -> Option<[f32; 2]> {
        let crate::place::Place::Xy { x: axis, .. } = &self.place else {
            return None;
        };
        Some([axis.px(x[0])? as f32, axis.px(x[1])? as f32])
    }
}

/// A strip being drawn.
struct Strip {
    from: usize,
    last: Option<[f64; 3]>,
    strength: f32,
}
