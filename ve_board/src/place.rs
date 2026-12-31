//! Places and sizes, in cells and in points.

use std::fmt;
use std::ops::{Add, Sub};

use crate::POINTS_MAX;

/// One cell of a grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Cell {
    /// The column, 0 at the left.
    pub x: u32,
    /// The row, 0 at the top.
    pub y: u32,
}

impl Cell {
    /// The cell in column `x` and row `y`.
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }
}

/// A size in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Span {
    /// Columns.
    pub w: u32,
    /// Rows.
    pub h: u32,
}

impl Span {
    /// `w` columns and `h` rows.
    pub const fn new(w: u32, h: u32) -> Self {
        Self { w, h }
    }

    /// The cells in it.
    pub fn cells(self) -> u64 {
        u64::from(self.w) * u64::from(self.h)
    }

    /// Whether `other` fits into it.
    pub(crate) fn holds(self, other: Self) -> bool {
        other.w <= self.w && other.h <= self.h
    }
}

/// The cells a block takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Area {
    /// The first column.
    pub x: u32,
    /// The first row.
    pub y: u32,
    /// Columns.
    pub w: u32,
    /// Rows.
    pub h: u32,
}

impl Area {
    /// `w` by `h` cells from column `x` and row `y`.
    pub const fn new(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    /// `span` cells from `cell` on.
    pub const fn at(cell: Cell, span: Span) -> Self {
        Self::new(cell.x, cell.y, span.w, span.h)
    }

    /// Its first cell.
    pub const fn cell(self) -> Cell {
        Cell::new(self.x, self.y)
    }

    /// Its size.
    pub const fn span(self) -> Span {
        Span::new(self.w, self.h)
    }

    /// The first column after it.
    pub const fn right(self) -> u32 {
        self.x.saturating_add(self.w)
    }

    /// The first row under it.
    pub const fn bottom(self) -> u32 {
        self.y.saturating_add(self.h)
    }

    /// Whether `cell` is in it.
    pub fn contains(self, cell: Cell) -> bool {
        (self.x..self.right()).contains(&cell.x) && (self.y..self.bottom()).contains(&cell.y)
    }

    /// The cells it shares with `other`.
    pub fn shared_cells(self, other: Self) -> u64 {
        let w = self
            .right()
            .min(other.right())
            .saturating_sub(self.x.max(other.x));
        let h = self
            .bottom()
            .min(other.bottom())
            .saturating_sub(self.y.max(other.y));
        Span::new(w, h).cells()
    }

    /// Whether it shares a cell with `other`.
    pub fn overlaps(self, other: Self) -> bool {
        self.shared_cells(other) > 0
    }

    /// The area with `sides` pulled by `dx` columns and `dy` rows; the other sides stand still. At least one cell stays.
    #[must_use]
    pub fn pulled(self, sides: Sides, dx: i32, dy: i32) -> Self {
        let (x, w) = pull_cells(self.x, self.w, sides.x, dx);
        let (y, h) = pull_cells(self.y, self.h, sides.y, dy);
        Self { x, y, w, h }
    }
}

fn pull_cells(at: u32, len: u32, end: Option<End>, by: i32) -> (u32, u32) {
    match end {
        None => (at, len),
        Some(End::High) => (at, len.saturating_add_signed(by).max(1)),
        Some(End::Low) => {
            let last = at.saturating_add(len).saturating_sub(1);
            let from = at.saturating_add_signed(by).min(last);
            (from, last - from + 1)
        }
    }
}

/// Whole points of the screen, at a zoom of 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct Pt(pub i32);

impl Pt {
    /// The point nearest to `points`.
    pub fn nearest(points: f32) -> Self {
        // A cast of a float stops at the ends of the range, and 0 stands for what is not a number.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the ends of the range are meant"
        )]
        Self(points.round() as i32)
    }

    /// For a painter.
    #[expect(clippy::cast_precision_loss, reason = "POINTS_MAX is far below 2^24")]
    pub fn get(self) -> f32 {
        self.0 as f32
    }

    /// The nearest multiple of `step`; itself when `step` is not above 0.
    pub(crate) fn on_step(self, step: Self) -> Self {
        if step.0 <= 0 {
            return self;
        }
        let into = self.0.rem_euclid(step.0);
        let down = Self(self.0 - into);
        if into > step.0 / 2 { down + step } else { down }
    }
}

impl Add for Pt {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl Sub for Pt {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

/// A place on a free page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point {
    /// From the left edge.
    pub x: Pt,
    /// From the top edge.
    pub y: Pt,
}

impl Point {
    /// `x` points from the left and `y` from the top.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x: Pt(x), y: Pt(y) }
    }
}

/// A size in points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Size {
    /// Width.
    pub w: Pt,
    /// Height.
    pub h: Pt,
}

impl Size {
    /// `w` points wide and `h` high.
    pub const fn new(w: i32, h: i32) -> Self {
        Self { w: Pt(w), h: Pt(h) }
    }

    /// The greater width and the greater height of the two.
    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            w: self.w.max(other.w),
            h: self.h.max(other.h),
        }
    }
}

/// The place and size of a block on a free page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Frame {
    /// From the left edge.
    pub x: Pt,
    /// From the top edge.
    pub y: Pt,
    /// Width.
    pub w: Pt,
    /// Height.
    pub h: Pt,
}

impl Frame {
    /// `w` by `h` points, `x` from the left and `y` from the top.
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            x: Pt(x),
            y: Pt(y),
            w: Pt(w),
            h: Pt(h),
        }
    }

    /// `size` at `point`.
    pub const fn at(point: Point, size: Size) -> Self {
        Self {
            x: point.x,
            y: point.y,
            w: size.w,
            h: size.h,
        }
    }

    /// Its top left corner.
    pub const fn point(self) -> Point {
        Point {
            x: self.x,
            y: self.y,
        }
    }

    /// Its size.
    pub const fn size(self) -> Size {
        Size {
            w: self.w,
            h: self.h,
        }
    }

    /// Its right edge.
    pub fn right(self) -> Pt {
        self.x + self.w
    }

    /// Its lower edge.
    pub fn bottom(self) -> Pt {
        self.y + self.h
    }

    /// Whether it covers a part of `other`.
    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// The frame with `sides` pulled by `dx` and `dy`; the other sides stand still. At least one point stays.
    #[must_use]
    pub fn pulled(self, sides: Sides, dx: Pt, dy: Pt) -> Self {
        let (x, w) = pull_points(self.x, self.w, sides.x, dx);
        let (y, h) = pull_points(self.y, self.h, sides.y, dy);
        Self { x, y, w, h }
    }

    /// Within the range every place is in, so no sum of two overflows.
    pub(crate) fn in_range(self) -> Self {
        let place = |p: Pt| p.clamp(Pt(-POINTS_MAX.0), POINTS_MAX);
        let length = |p: Pt| p.clamp(Pt(0), POINTS_MAX);
        Self {
            x: place(self.x),
            y: place(self.y),
            w: length(self.w),
            h: length(self.h),
        }
    }
}

fn pull_points(at: Pt, len: Pt, end: Option<End>, by: Pt) -> (Pt, Pt) {
    match end {
        None => (at, len),
        Some(End::High) => (at, (len + by).max(Pt(1))),
        Some(End::Low) => {
            let from = (at + by).min(at + len - Pt(1));
            (from, at + len - from)
        }
    }
}

/// One of the two ends of an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    /// Left or top.
    Low,
    /// Right or bottom.
    High,
}

/// The sides of a block that are pulled: one, or two at a corner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sides {
    /// The left or the right one.
    pub x: Option<End>,
    /// The upper or the lower one.
    pub y: Option<End>,
}

/// Where a block stands and how large it is, on either sort of board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Place {
    /// On a grid.
    Cells(Area),
    /// On a free page.
    Points(Frame),
}

impl From<Area> for Place {
    fn from(area: Area) -> Self {
        Self::Cells(area)
    }
}

impl From<Frame> for Place {
    fn from(frame: Frame) -> Self {
        Self::Points(frame)
    }
}

/// Where the top left of a block goes, on either sort of board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Spot {
    /// On a grid.
    Cell(Cell),
    /// On a free page.
    Point(Point),
}

/// A size on either sort of board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Extent {
    /// On a grid.
    Cells(Span),
    /// On a free page.
    Points(Size),
}

impl fmt::Display for Extent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cells(s) => write!(f, "{} × {} cells", s.w, s.h),
            Self::Points(s) => write!(f, "{} × {} pt", s.w.0, s.h.0),
        }
    }
}
