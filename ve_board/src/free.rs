//! The rules of a free page: every block whole on it, and what a moved one snaps to.

use crate::{BlockId, End, Frame, Free, Point, Pt, Sides, Size};

/// `frame` at its least size or more and whole on the page.
pub(crate) fn on_page(frame: Frame, page: Size, least: Size) -> Frame {
    let f = frame.in_range();
    let w = f.w.max(least.w).min(page.w);
    let h = f.h.max(least.h).min(page.h);
    Frame {
        x: f.x.clamp(Pt(0), page.w - w),
        y: f.y.clamp(Pt(0), page.h - h),
        w,
        h,
    }
}

/// `frame` stretched from `was`: at its least size or more with the still side still, and cut at the page.
pub(crate) fn stretched(frame: Frame, was: Frame, page: Size, least: Size) -> Frame {
    let side = |at: Pt, len: Pt, was_end: Pt, page: Pt, least: Pt| {
        let end = (at + len).min(page);
        if at + len == was_end {
            // The low side is the one that moves, or none.
            let from = at.max(Pt(0)).min(end - least);
            (from, end - from)
        } else {
            let from = at.max(Pt(0));
            (from, (end - from).max(least))
        }
    };
    let f = frame.in_range();
    let (x, w) = side(f.x, f.w, was.right(), page.w, least.w);
    let (y, h) = side(f.y, f.h, was.bottom(), page.h, least.h);
    on_page(Frame { x, y, w, h }, page, least)
}

/// The place for a new block of `size`: the first on `step` that covers no other, or one shifted from the last block.
pub(crate) fn first_free(page: Size, step: Pt, size: Size, taken: &[Frame]) -> Point {
    /// Every block has this many places tried along each axis at most.
    const TRIES: i32 = 64;
    let stride = |room: Pt| Pt((room.0 / TRIES).max(16)).on_step(step).max(Pt(1));
    let (right, bottom) = (page.w - size.w, page.h - size.h);
    let along = |end: Pt| {
        let by = stride(end).0;
        (0..=end.0.max(0) / by).map(move |n| Pt(n * by))
    };
    let clear = along(bottom)
        .flat_map(|y| along(right).map(move |x| Point { x, y }))
        .find(|&p| taken.iter().all(|t| !t.overlaps(Frame::at(p, size))));
    clear.unwrap_or_else(|| {
        let last = taken.last().map_or(Point::default(), |t| t.point());
        let shift = Pt(24);
        let next = Point {
            x: last.x + shift,
            y: last.y + shift,
        };
        if next.x > right || next.y > bottom {
            Point::default()
        } else {
            next
        }
    })
}

/// The way a guide line runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    /// From left to right, at a height.
    Across,
    /// From top to bottom, at a distance from the left.
    Down,
}

/// A thin line that shows what a block lines up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guide {
    /// The way it runs.
    pub axis: Axis,
    /// Its distance from the top or the left.
    pub at: Pt,
    /// Where it begins along its way.
    pub from: Pt,
    /// Where it ends.
    pub to: Pt,
}

/// A place after snapping, and what it lines up with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapped {
    /// The place, to be put into a [`Change`](crate::Change).
    pub frame: Frame,
    /// The lines it now shares with other blocks and with the page.
    pub guides: Vec<Guide>,
}

/// An interval along one axis: a block or the page.
#[derive(Clone, Copy)]
struct Interval {
    from: Pt,
    to: Pt,
}

impl Interval {
    /// Twice its centre, which is a whole number.
    fn centre_doubled(self) -> i32 {
        self.from.0.saturating_add(self.to.0)
    }

    /// The way from this to `other` where edges or centres meet, no longer than `reach`: the shortest.
    fn nearest(self, others: &[Self], reach: Pt, moves: Moves) -> Option<Pt> {
        let mut best: Option<Pt> = None;
        let mut offer = |by: Pt| {
            if by.0.abs() <= reach.0 && best.is_none_or(|b| by.0.abs() < b.0.abs()) {
                best = Some(by);
            }
        };
        for o in others {
            for edge in [o.from, o.to] {
                if moves != Moves::High {
                    offer(edge - self.from);
                }
                if moves != Moves::Low {
                    offer(edge - self.to);
                }
            }
            if moves == Moves::Whole {
                offer(Pt((o.centre_doubled() - self.centre_doubled()) / 2));
            }
        }
        best
    }

    /// The lines it shares with `other`.
    fn shared(self, other: Self) -> Vec<Pt> {
        let mut lines: Vec<Pt> = [self.from, self.to]
            .into_iter()
            .filter(|e| [other.from, other.to].contains(e))
            .collect();
        // One point off is as near as two centres get when one of the sizes is odd.
        if (self.centre_doubled() - other.centre_doubled()).abs() <= 1 {
            lines.push(Pt(other.centre_doubled() / 2));
        }
        lines
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Moves {
    Whole,
    Low,
    High,
}

impl From<End> for Moves {
    fn from(end: End) -> Self {
        match end {
            End::Low => Self::Low,
            End::High => Self::High,
        }
    }
}

impl<D> Free<D> {
    /// The place for `frame` of a block being moved: its edges or centre on those of another block or of the page when
    /// one is within `reach`, else on the grid of points. `id` is the block itself, which it does not line up with.
    pub fn snap_move(&self, id: Option<&BlockId>, frame: Frame, reach: Pt) -> Snapped {
        let (columns, rows) = self.intervals(id);
        let by = |own: Interval, others: &[Interval]| {
            own.nearest(others, reach, Moves::Whole)
                .unwrap_or_else(|| own.from.on_step(self.step) - own.from)
        };
        let x = frame.x + by(across(frame), &columns);
        let y = frame.y + by(down(frame), &rows);
        self.with_guides(id, Frame { x, y, ..frame })
    }

    /// The place for `frame` of a block whose `sides` are pulled: only those sides snap.
    pub fn snap_stretch(&self, id: &BlockId, frame: Frame, sides: Sides, reach: Pt) -> Snapped {
        let (columns, rows) = self.intervals(Some(id));
        let by = |own: Interval, others: &[Interval], side: Option<End>| {
            let Some(end) = side else { return Pt(0) };
            let edge = if end == End::Low { own.from } else { own.to };
            own.nearest(others, reach, end.into())
                .unwrap_or_else(|| edge.on_step(self.step) - edge)
        };
        let dx = by(across(frame), &columns, sides.x);
        let dy = by(down(frame), &rows, sides.y);
        self.with_guides(Some(id), frame.pulled(sides, dx, dy))
    }

    fn others<'a>(&'a self, id: Option<&'a BlockId>) -> impl Iterator<Item = Frame> + 'a {
        let page = Frame::at(Point::default(), self.size);
        let blocks = self
            .blocks
            .iter()
            .filter(move |b| Some(&b.id) != id)
            .map(|b| b.at);
        std::iter::once(page).chain(blocks)
    }

    fn intervals(&self, id: Option<&BlockId>) -> (Vec<Interval>, Vec<Interval>) {
        self.others(id).map(|f| (across(f), down(f))).unzip()
    }

    fn with_guides(&self, id: Option<&BlockId>, frame: Frame) -> Snapped {
        let mut guides: Vec<Guide> = Vec::new();
        let mut add = |axis: Axis, at: Pt, along: [Interval; 2]| {
            let from = along[0].from.min(along[1].from);
            let to = along[0].to.max(along[1].to);
            match guides.iter_mut().find(|g| g.axis == axis && g.at == at) {
                Some(g) => (g.from, g.to) = (g.from.min(from), g.to.max(to)),
                None => guides.push(Guide { axis, at, from, to }),
            }
        };
        for other in self.others(id) {
            for at in across(frame).shared(across(other)) {
                add(Axis::Down, at, [down(frame), down(other)]);
            }
            for at in down(frame).shared(down(other)) {
                add(Axis::Across, at, [across(frame), across(other)]);
            }
        }
        Snapped { frame, guides }
    }
}

fn across(f: Frame) -> Interval {
    Interval {
        from: f.x,
        to: f.right(),
    }
}

fn down(f: Frame) -> Interval {
    Interval {
        from: f.y,
        to: f.bottom(),
    }
}
