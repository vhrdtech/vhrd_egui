//! The path a tool drew, and what it picks: geometry only.

use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Shape, Stroke, Vec2, ViewportId, pos2};

/// The most points an outline keeps; a longer one is thinned out.
pub const POINTS_MAX: usize = 512;

/// How far around the line of a lasso or a stroke its picture still goes, in points: a line has no inside.
pub const MARGIN: f32 = 8.0;

/// The least distance between two points of an outline, in points.
const STEP: f32 = 3.0;

/// A drag that stays in a box with a diagonal shorter than this, in points, is a click.
pub const DRAG_MIN: f32 = 8.0;

/// The least width and height of a drawn rectangle, in points; a flat drag gives a flat rectangle, not none.
pub const SIDE_MIN: f32 = 4.0;

/// What the person draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    /// A rectangle from the press to the release: picks what it touches inside.
    Rectangle,
    /// A line around something, closed from its end to its start: picks what it touches inside.
    Lasso,
    /// A free line: picks what the line itself touches.
    Stroke,
}

/// What a tool drew: its path, in points of its window.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The window it was drawn in, as its context names it.
    pub window: ViewportId,
    /// What it was drawn with; it decides what is inside.
    pub tool: Tool,
    points: Arc<[Pos2]>,
}

/// Adds `at`, and thins the line out when it is full.
pub(crate) fn push(line: &mut Vec<Pos2>, at: Pos2) {
    if !at.is_finite() || line.last().is_some_and(|last| last.distance(at) < STEP) {
        return;
    }
    if line.len() >= POINTS_MAX {
        let mut keep = false;
        line.retain(|_| {
            keep = !keep;
            keep
        });
    }
    line.push(at);
}

/// The corners of the rectangle around `line`.
pub(crate) fn corners(line: &[Pos2]) -> [Pos2; 4] {
    let rect = Rect::from_points(line);
    let rect = Rect::from_center_size(rect.center(), rect.size().max(Vec2::splat(SIDE_MIN)));
    [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
}

/// The line in dashes, on a dark one so it shows on any ground; `closed` joins its ends.
pub(crate) fn dashes(line: &[Pos2], stroke: Stroke, closed: bool) -> Shape {
    if line.len() < 2 {
        return Shape::Noop;
    }
    let mut line = line.to_vec();
    if closed {
        line.extend(line.first().copied());
    }
    let shade = Color32::from_black_alpha(stroke.color.a() / 2);
    let mut shapes = Shape::dashed_line(&line, stroke, 6.0, 4.0);
    shapes.insert(0, Shape::line(line, Stroke::new(stroke.width + 2.0, shade)));
    Shape::Vec(shapes)
}

impl Outline {
    /// What `tool` makes of `line` in `window`; `None` for a click ([`DRAG_MIN`]). A rectangle is the one around the
    /// line. Points that are not finite are left out.
    pub fn new(window: ViewportId, tool: Tool, line: &[Pos2]) -> Option<Self> {
        let finite: Vec<Pos2> = line.iter().copied().filter(|p| p.is_finite()).collect();
        let size = Rect::from_points(&finite).size();
        if finite.len() < 2 || size.length() < DRAG_MIN {
            return None;
        }
        let points = match tool {
            Tool::Rectangle => corners(&finite).to_vec(),
            Tool::Lasso | Tool::Stroke => {
                let mut points = Vec::new();
                for at in finite {
                    push(&mut points, at);
                }
                points
            }
        };
        Some(Self {
            window,
            tool,
            points: points.into(),
        })
    }

    /// The points of the path. A rectangle has its four corners; it and a lasso close from the last to the first.
    pub fn points(&self) -> &[Pos2] {
        &self.points
    }

    /// Whether the path closes from its last point to its first.
    pub fn is_closed(&self) -> bool {
        match self.tool {
            Tool::Rectangle | Tool::Lasso => true,
            Tool::Stroke => false,
        }
    }

    /// The rectangle around its picture: with [`MARGIN`], but for a drawn rectangle.
    pub fn bounds(&self) -> Rect {
        Rect::from_points(&self.points).expand(self.margin())
    }

    /// Whether `at` is on its picture: inside it, or within [`MARGIN`] of the line of a lasso or a stroke.
    pub fn contains(&self, at: Pos2) -> bool {
        self.winds(at)
            || self
                .drawn_lines()
                .any(|[a, b]| distance(at, a, b) <= self.margin())
    }

    /// Whether it picks `rect`: a rectangle and a lasso when any of it is inside, a stroke when its line touches it.
    /// Exact, without [`MARGIN`]. An inverted `rect`, such as [`Rect::NOTHING`], is never picked.
    pub fn touches(&self, rect: Rect) -> bool {
        if rect.any_nan() || rect.is_negative() {
            return false;
        }
        self.lines().any(|[a, b]| crosses(rect, a, b)) || self.winds(rect.center())
    }

    fn margin(&self) -> f32 {
        match self.tool {
            Tool::Rectangle => 0.0,
            Tool::Lasso | Tool::Stroke => MARGIN,
        }
    }

    /// The lines the person drew, without the one that closes it.
    fn drawn_lines(&self) -> impl Iterator<Item = [Pos2; 2]> + '_ {
        self.points.windows(2).map(|p| [p[0], p[1]])
    }

    /// All lines of the path, with the one that closes it.
    fn lines(&self) -> impl Iterator<Item = [Pos2; 2]> + '_ {
        let ends = self
            .points
            .last()
            .copied()
            .zip(self.points.first().copied())
            .filter(|_| self.is_closed());
        self.drawn_lines().chain(ends.map(|(a, b)| [a, b]))
    }

    /// Whether the closed path goes around `at`; a line that crosses itself keeps what is inside both loops.
    fn winds(&self, at: Pos2) -> bool {
        turns(&self.crossings(at.y), at.x) != 0
    }

    /// Where the closed path crosses the height `y`, and whether going down (1) or up (-1). None for a stroke: it
    /// has no inside.
    fn crossings(&self, y: f32) -> Vec<(f32, i32)> {
        if !self.is_closed() {
            return Vec::new();
        }
        crossings(&self.points, y)
    }

    /// For each pixel of a picture, row by row, whether its centre is inside. `origin` is its first corner and
    /// `step` a pixel's size, in points.
    pub(crate) fn raster(&self, [w, h]: [usize; 2], origin: Pos2, step: Vec2) -> Vec<bool> {
        let margin = self.margin();
        let mut inside = Vec::with_capacity(w * h);
        #[expect(clippy::cast_precision_loss, reason = "pixels of a picture")]
        let centre = |i: usize, from: f32, step: f32| from + (i as f32 + 0.5) * step;
        for row in 0..h {
            let y = centre(row, origin.y, step.y);
            let crossings = self.crossings(y);
            // only the lines near this row, so a pixel looks at a few
            let near: Vec<[Pos2; 2]> = self
                .drawn_lines()
                .filter(|[a, b]| a.y.min(b.y) - margin <= y && y <= a.y.max(b.y) + margin)
                .collect();
            inside.extend((0..w).map(|column| {
                let at = pos2(centre(column, origin.x, step.x), y);
                turns(&crossings, at.x) != 0
                    || near.iter().any(|[a, b]| distance(at, *a, *b) <= margin)
            }));
        }
        inside
    }
}

/// Where the path through `points`, closed, crosses the height `y`, and whether going down (1) or up (-1).
fn crossings(points: &[Pos2], y: f32) -> Vec<(f32, i32)> {
    let next = points.iter().cycle().skip(1);
    points
        .iter()
        .zip(next)
        .filter(|(a, b)| (a.y <= y) != (b.y <= y))
        .map(|(a, b)| {
            let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
            (x, if a.y < b.y { 1 } else { -1 })
        })
        .collect()
}

/// Whether the closed path through `points` goes around `at`; one that crosses itself keeps what is inside both loops.
pub(crate) fn goes_around(points: &[Pos2], at: Pos2) -> bool {
    turns(&crossings(points, at.y), at.x) != 0
}

/// How often a path with these `crossings` of a row goes around the point at `x` in it.
fn turns(crossings: &[(f32, i32)], x: f32) -> i32 {
    let right = crossings.iter().filter(|(at, _)| *at > x);
    right.map(|(_, turn)| turn).sum()
}

/// How far `at` is from the line between `a` and `b`.
fn distance(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let share = (at - a).dot(along) / along.length_sq().max(f32::EPSILON);
    at.distance(a + share.clamp(0.0, 1.0) * along)
}

/// Whether any of the line between `a` and `b` is in `rect`: what is left of it after cutting it at each side.
pub(crate) fn crosses(rect: Rect, a: Pos2, b: Pos2) -> bool {
    let along = b - a;
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for axis in 0..2 {
        let (low, high) = (rect.min[axis] - a[axis], rect.max[axis] - a[axis]);
        if along[axis].abs() < f32::EPSILON {
            if low > 0.0 || high < 0.0 {
                return false;
            }
            continue;
        }
        let (one, other) = (low / along[axis], high / along[axis]);
        from = from.max(one.min(other));
        to = to.min(one.max(other));
    }
    from <= to
}
