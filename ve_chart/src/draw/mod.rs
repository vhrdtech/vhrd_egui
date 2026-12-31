//! From marks to shapes. What a mark costs follows the pixels it covers: many rows in one pixel become their lowest
//! and highest value.

mod cells;
mod curve;
mod marks;
mod shaded;
mod sleeve;
pub(crate) mod sweep;

pub(crate) use cells::cell_of;

use crate::chart::{Layer, Mark, Side};
use crate::data::Series;
use crate::labels::Taken;
use crate::place::{Place, Rect};
use crate::scene::{Form, Ink, Part, Run, Scene, Stroke};
use crate::text::Measure;
use sweep::Sweep;

/// Points further out than this are pulled in, in points: a painter keeps its digits.
const FAR: f64 = 1e5;
/// How many places of a layer are kept for its name.
const ANCHORS: usize = 16;

/// Places of a layer where its name can stand, from left to right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Anchors([Option<[f32; 2]>; ANCHORS]);

impl Anchors {
    fn add(&mut self, rect: &Rect, p: [f32; 2]) {
        let share = (p[0] - rect.min[0]) / rect.size()[0].max(1.0);
        let slot = &mut self.0[((share * ANCHORS as f32).max(0.0) as usize).min(ANCHORS - 1)];
        // the highest one, over which there is mostly room
        if slot.is_none_or(|q| p[1] < q[1]) {
            *slot = Some(p);
        }
    }

    /// Them from the right, the ends last.
    pub(crate) fn places(&self) -> impl Iterator<Item = [f32; 2]> + Clone + '_ {
        let inner = (1..ANCHORS - 1).rev();
        inner.chain([ANCHORS - 1, 0]).filter_map(|i| self.0[i])
    }
}

/// Draws one layer into a pane.
pub(crate) struct Pen<'a> {
    pub(crate) scene: &'a mut Scene,
    pub(crate) taken: &'a mut Taken,
    pub(crate) anchors: &'a mut Anchors,
    pub(crate) scratch: &'a mut Vec<u32>,
    pub(crate) text: &'a mut String,
    pub(crate) beyond: &'a mut Vec<(usize, [f32; 2])>,
    pub(crate) measure: &'a dyn Measure,
    pub(crate) place: Place,
    pub(crate) rect: Rect,
    pub(crate) pane: usize,
    pub(crate) layer: usize,
    pub(crate) side: Side,
    pub(crate) lift: f64,
    /// How far a symbol reaches from its point.
    pub(crate) reach: f32,
    pub(crate) stroke: Stroke,
    /// Device pixels in a point.
    pub(crate) pixels: f64,
    /// The size of the font.
    pub(crate) font: f32,
    line: Open,
    /// Where values lie above and below the pane, from left to right.
    outside: [Option<[f32; 2]>; 2],
}

/// A line being drawn.
#[derive(Clone, Copy, Default)]
struct Open {
    from: usize,
    last: Option<[f64; 2]>,
    /// Whether nothing of it is drawn yet.
    is_alone: bool,
}

/// What a pen needs of its pane.
pub(crate) struct Ground<'a> {
    pub(crate) scene: &'a mut Scene,
    pub(crate) taken: &'a mut Taken,
    pub(crate) anchors: &'a mut Anchors,
    pub(crate) scratch: &'a mut Vec<u32>,
    pub(crate) text: &'a mut String,
    pub(crate) beyond: &'a mut Vec<(usize, [f32; 2])>,
    pub(crate) measure: &'a dyn Measure,
    pub(crate) pixels: f64,
    pub(crate) font: f32,
}

impl<'a> Pen<'a> {
    /// For `layer`, number `at` of `pane`, whose area is in the scene.
    pub(crate) fn new(ground: Ground<'a>, pane: usize, (at, layer): (usize, &Layer)) -> Self {
        let area = ground.scene.panes[pane].clone();
        *ground.anchors = Anchors::default();
        ground.beyond.clear();
        ground.taken.start_layer();
        Self {
            scene: ground.scene,
            taken: ground.taken,
            anchors: ground.anchors,
            scratch: ground.scratch,
            text: ground.text,
            beyond: ground.beyond,
            measure: ground.measure,
            place: area.place,
            rect: area.rect,
            pane,
            layer: at,
            side: layer.side,
            lift: layer.lift,
            reach: layer.look.size / 2.0,
            stroke: Stroke {
                ink: Ink::Role(layer.look.role),
                width: layer.look.width,
                dash: layer.look.dash,
            },
            pixels: ground.pixels,
            font: ground.font,
            line: Open::default(),
            outside: [None; 2],
        }
    }

    /// Draws the marks of `layer`.
    pub(crate) fn draw(mut self, layer: &Layer) {
        let look = &layer.look;
        match &layer.mark {
            Mark::Line(s) => {
                self.gaps(s, true);
                self.curve(s);
                if look.marked {
                    self.along(s, look);
                }
            }
            Mark::Points(s) => {
                self.gaps(s, false);
                self.errors(s);
                match &layer.shades {
                    Some(shades) => self.shaded(s, shades, look.symbol, look.size),
                    None => self.symbols(s, look.symbol, look.size),
                }
            }
            Mark::Bars { bins, grow } => self.bars(bins, *grow),
            Mark::Sticks(s) => {
                self.gaps(s, true);
                self.sticks(s);
            }
            Mark::Area(s) => {
                self.gaps(s, true);
                self.area(s);
                self.curve(s);
            }
            Mark::Band(band) => self.band(band),
            Mark::Region { x, y } => self.region(*x, *y),
            Mark::Rule(rule) => self.rule(*rule),
            Mark::Cells { cells, written } => self.cells(cells, *written),
            Mark::Contours(contours) => self.contours(contours),
            Mark::Circles(list) => match &layer.shades {
                Some(shades) => self.discs(list, shades),
                None => list.iter().for_each(|c| self.circle(c)),
            },
            Mark::Boxes(boxes) => self.boxes(boxes, layer.shades.as_ref()),
            Mark::Outline(s) => {
                self.fill(s, 0.12);
                self.curve(s);
                if s.len() > 1 {
                    self.to(self.at(s.point(s.len() - 1)));
                    self.to(self.at(s.point(0)));
                    self.end();
                }
            }
            Mark::Arrows(list) => list.iter().for_each(|a| self.arrow(*a)),
            // they make room for all else, so they come last
            Mark::Names(_) => {}
        }
        self.mark_outside();
    }

    fn at(&self, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        self.place.px(self.side, [x, y + self.lift])
    }

    /// Where `y` is on an axis up; under the pane where the scale has no place so low.
    fn up(&self, y: f64) -> Option<f64> {
        let Place::Xy { y: left, right, .. } = &self.place else {
            return None;
        };
        let axis = match self.side {
            Side::Left => left,
            Side::Right => right.as_ref()?,
        };
        let y = y + self.lift;
        if !y.is_finite() {
            return None;
        }
        let [low, high] = axis.ends();
        Some(axis.px(y).unwrap_or(low + (low - high) * 10.0))
    }

    /// The rows of `s` by pixel, on axes at a right angle with a sorted x.
    fn sweep<'s>(&self, s: &'s Series) -> Option<Sweep<'s>> {
        let Place::Xy { x, .. } = &self.place else {
            return None;
        };
        let ends = [self.rect.min[0], self.rect.max[0]].map(f64::from);
        Sweep::new(s, x.clone(), ends, self.pixels)
    }

    fn add(&mut self, form: Form) {
        self.scene.add(self.pane, Part::Layer(self.layer), form);
    }

    fn anchor(&mut self, p: [f64; 2]) {
        let p = p.map(|v| v as f32);
        if self.rect.holds(p) {
            self.anchors.add(&self.rect, p);
        }
    }

    /// Draws the line on to `p` and keeps names off it; ends it where there is no place.
    fn to(&mut self, p: Option<[f64; 2]>) {
        if let Some([a, b]) = self.on_to(p) {
            self.taken.line(a, b);
            if self.rect.holds(b) {
                self.anchors.add(&self.rect, b);
            }
        }
    }

    /// Draws the line on to `p`. Returns the part of it on the pane.
    fn on_to(&mut self, p: Option<[f64; 2]>) -> Option<[[f32; 2]; 2]> {
        let Some(p) = p else {
            self.end();
            return None;
        };
        let p = p.map(|v| v.clamp(-FAR, FAR));
        self.note(p);
        let Some(last) = self.line.last.replace(p) else {
            self.line.is_alone = true;
            self.line.from = self.scene.points.len();
            return None;
        };
        let Some([a, b]) = clip(&self.rect, last, p) else {
            self.flush();
            return None;
        };
        self.line.is_alone = false;
        let (start, end) = (a.map(|v| v as f32), b.map(|v| v as f32));
        if self.line.from == self.scene.points.len() {
            self.scene.points.push(start);
        }
        if start != end {
            self.scene.points.push(end);
        }
        if b != p {
            self.flush();
        }
        Some([start, end])
    }

    /// Ends the line. A lone sample between two gaps is a dot.
    fn end(&mut self) {
        // no line is open: the points so far are those of others
        let Some(last) = self.line.last.take() else {
            return;
        };
        if self.line.is_alone {
            let p = last.map(|v| v as f32);
            if self.rect.holds(p) {
                let points = self.scene.add_points([p]);
                self.add(Form::Symbols {
                    points,
                    symbol: crate::chart::Symbol::Dot,
                    size: self.stroke.width * 2.0,
                    ink: self.stroke.ink,
                });
            }
        }
        self.flush();
    }

    /// Makes a shape of the points so far.
    fn flush(&mut self) {
        let points = self.scene.points_since(self.line.from);
        if points.len() > 1 {
            let stroke = self.stroke;
            self.add(Form::Line { points, stroke });
        } else {
            self.scene.points.truncate(self.line.from);
        }
        self.line.from = self.scene.points.len();
    }

    /// Notes a value above or below the pane, so that its edge tells of it.
    fn note(&mut self, p: [f64; 2]) {
        /// Values up to this far apart are one stretch, so that the arrowheads of two never touch.
        const APART: f32 = 10.0;
        if !matches!(self.place, Place::Xy { .. }) {
            return;
        }
        let x = p[0] as f32;
        if x < self.rect.min[0] || x > self.rect.max[0] {
            return;
        }
        let side = if p[1] < f64::from(self.rect.min[1]) - 0.5 {
            0
        } else if p[1] > f64::from(self.rect.max[1]) + 0.5 {
            1
        } else {
            return;
        };
        match &mut self.outside[side] {
            Some(span) if (x - span[1]).abs() <= APART || (span[0]..=span[1]).contains(&x) => {
                *span = [span[0].min(x), span[1].max(x)];
            }
            other => {
                // marked at the end: a line or a run of symbols being drawn has its points in one stretch
                self.beyond
                    .extend(other.replace([x, x]).map(|span| (side, span)));
            }
        }
    }

    /// Draws arrowheads along the edge wherever values lie beyond it. They point out of the pane and stand apart, so that no
    /// one takes them for the line itself, solid or dashed.
    fn mark_outside(&mut self) {
        /// From one arrowhead of a layer to its next; those of three layers have room side by side.
        const STEP: f32 = 21.0;
        /// Half the width of one, and its height.
        const HALF: f32 = 3.0;
        const HEIGHT: f32 = 4.0;
        // they stand at fixed places of the pane, so they hold still while the values move
        let start = self.rect.min[0] + STEP / 6.0 + (self.layer % 3) as f32 * STEP / 3.0;
        for side in [0, 1] {
            let last = self.outside[side].take();
            self.beyond.extend(last.map(|span| (side, span)));
            let (tip, foot) = if side == 0 {
                let tip = self.rect.min[1] + 1.5;
                (tip, tip + HEIGHT)
            } else {
                let tip = self.rect.max[1] - 1.5;
                (tip, tip - HEIGHT)
            };
            let from = self.scene.points.len();
            for (_, [a, b]) in self.beyond.iter().filter(|(at, _)| *at == side) {
                let first = start + ((a - start) / STEP).ceil() * STEP;
                // a stretch between two places has one of its own
                let mut x = if first > *b { a.midpoint(*b) } else { first };
                while x <= *b {
                    // a whole one at the corners too
                    let at = x.min(self.rect.max[0] - HALF).max(self.rect.min[0] + HALF);
                    let arrow = [[at - HALF, foot], [at, tip], [at, tip], [at + HALF, foot]];
                    self.scene.points.extend(arrow);
                    x += STEP;
                }
            }
            if let Some(points) = self.since(from) {
                let stroke = Stroke {
                    width: 1.5,
                    ..Stroke::thin(self.stroke.ink)
                };
                let part = Part::Outside(self.layer);
                self.scene
                    .add(self.pane, part, Form::Segments { points, stroke });
            }
        }
    }

    /// The points added since `from`, unless there are none.
    fn since(&self, from: usize) -> Option<Run> {
        Some(self.scene.points_since(from)).filter(|run| !run.is_empty())
    }
}

/// The part of the line from `a` to `b` within `rect`.
fn clip(rect: &Rect, a: [f64; 2], b: [f64; 2]) -> Option<[[f64; 2]; 2]> {
    let is_in = |p: [f64; 2]| {
        (0..2).all(|i| f64::from(rect.min[i]) <= p[i] && p[i] <= f64::from(rect.max[i]))
    };
    if is_in(a) && is_in(b) {
        return Some([a, b]);
    }
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for i in 0..2 {
        let d = b[i] - a[i];
        let (lo, hi) = (f64::from(rect.min[i]) - a[i], f64::from(rect.max[i]) - a[i]);
        if d == 0.0 {
            if lo > 0.0 || hi < 0.0 {
                return None;
            }
            continue;
        }
        let (enter, leave) = if d > 0.0 {
            (lo / d, hi / d)
        } else {
            (hi / d, lo / d)
        };
        from = from.max(enter);
        to = to.min(leave);
    }
    let at = |t: f64| {
        if t == 0.0 {
            a
        } else if t == 1.0 {
            b
        } else {
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        }
    };
    (from <= to).then(|| [at(from), at(to)])
}
