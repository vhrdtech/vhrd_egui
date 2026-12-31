//! Which part of a chart is shown: what a person zoomed to, apart from the chart itself.

use crate::chart::Chart;
use crate::layout::range::owner;
use crate::layout::{ACROSS, Layout, RIGHT, UP};
use crate::place::{Place, Rect};
use crate::scale::{Placed, Span};

/// An axis of a pane whose axes stand at a right angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisSide {
    /// The one across.
    Across,
    /// The one up, at the left.
    Up,
    /// The one at the right.
    Right,
}

impl AxisSide {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Across, Self::Up, Self::Right];

    pub(crate) fn index(self) -> usize {
        match self {
            Self::Across => ACROSS,
            Self::Up => UP,
            Self::Right => RIGHT,
        }
    }

    /// Which way it runs on screen: 0 across, 1 up.
    fn way(self) -> usize {
        usize::from(self != Self::Across)
    }

    fn of(self, place: &Place) -> Option<&Placed> {
        let Place::Xy { x, y, right } = place else {
            return None;
        };
        match self {
            Self::Across => Some(x),
            Self::Up => Some(y),
            Self::Right => right.as_ref(),
        }
    }
}

/// The part of a chart that is shown, and whether its fine lines are. It starts as the whole chart.
///
/// Panes that share an axis share its part too. A Smith chart, a polar one and a triangle are always whole.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// Whether the fine lines show; `None` as the chart says.
    pub fine_lines: Option<bool>,
    /// Whether a person may zoom out and move past the ends of an axis: room beside the data. A folded axis stays
    /// within its ends.
    pub is_open: bool,
    /// By the pane that owns the axis.
    parts: Vec<(usize, AxisSide, Span)>,
}

impl View {
    /// The whole chart.
    pub const WHOLE: &'static Self = &Self {
        fine_lines: None,
        is_open: false,
        parts: Vec::new(),
    };

    /// The whole chart, with [`Self::is_open`].
    pub const fn open() -> Self {
        Self {
            fine_lines: None,
            is_open: true,
            parts: Vec::new(),
        }
    }

    /// Whether every axis shows all it has.
    pub fn is_whole(&self) -> bool {
        self.parts.is_empty()
    }

    /// Shows all of every axis again.
    pub fn show_whole(&mut self) {
        self.parts.clear();
    }

    /// What an axis of `pane` is set to show; `None` for all of it.
    pub fn part(&self, chart: &Chart, pane: usize, side: AxisSide) -> Option<Span> {
        self.part_of(owner_of(chart, pane, side)?, side.index())
    }

    /// The part of the axis `i` that `pane` owns.
    pub(crate) fn part_of(&self, pane: usize, i: usize) -> Option<Span> {
        let is_it = |p: &&(usize, AxisSide, Span)| p.0 == pane && p.1.index() == i;
        self.parts.iter().find(is_it).map(|p| p.2)
    }

    /// Shows `part` of an axis of `pane`, or all of it.
    pub fn show(&mut self, chart: &Chart, pane: usize, side: AxisSide, part: Option<Span>) {
        let Some(pane) = owner_of(chart, pane, side) else {
            return;
        };
        self.parts.retain(|p| !(p.0 == pane && p.1 == side));
        if let Some(span) = part {
            self.parts.push((pane, side, span));
        }
    }

    /// Zooms axes of `pane` about the point `at`: above 1 comes closer. What lies there stays there, unless an end of
    /// the axis is reached. A square pane zooms its axes together. Says whether anything changed.
    pub fn zoom(
        &mut self,
        chart: &Chart,
        layout: &Layout,
        pane: usize,
        (sides, at): (&[AxisSide], [f32; 2]),
        by: f64,
    ) -> bool {
        let sides = if layout.is_square(chart, pane) {
            &[AxisSide::Across, AxisSide::Up]
        } else {
            sides
        };
        if !(by.is_finite() && by > 0.0) {
            return false;
        }
        let to = |side: AxisSide, end| {
            let about = f64::from(at[side.way()]);
            about + (end - about) / by
        };
        self.turn(chart, layout, pane, (sides, Some(at)), to)
    }

    /// Moves `pane` by `by` points, as a hand on the paper: to the right shows what is further left. An axis it does not
    /// move keeps fitting its data.
    pub fn pan(&mut self, chart: &Chart, layout: &Layout, pane: usize, by: [f32; 2]) -> bool {
        let sides: &[AxisSide] = match by {
            [0.0, 0.0] => return false,
            [_, 0.0] => &[AxisSide::Across],
            [0.0, _] => &[AxisSide::Up, AxisSide::Right],
            _ => &AxisSide::ALL,
        };
        self.turn(chart, layout, pane, (sides, None), |side, end| {
            end - f64::from(by[side.way()])
        })
    }

    /// Zooms the axes `sides` of `pane` about the point `at` by `zoom` and moves the pane by `pan` points, in one step:
    /// what a device asks that does both at once. As [`Self::zoom`] and then [`Self::pan`], which each start from what
    /// `layout` shows and so cannot follow one another in a frame. Says whether anything changed.
    pub fn steer(
        &mut self,
        chart: &Chart,
        layout: &Layout,
        pane: usize,
        (sides, at): (&[AxisSide], [f32; 2]),
        (zoom, pan): (f64, [f32; 2]),
    ) -> bool {
        if !(zoom.is_finite() && zoom > 0.0 && pan.iter().all(|by| by.is_finite())) {
            return false;
        }
        let sides = if layout.is_square(chart, pane) {
            &[AxisSide::Across, AxisSide::Up]
        } else {
            sides
        };
        let mut has_changed = false;
        for side in AxisSide::ALL {
            let by = f64::from(pan[side.way()]);
            let zoom = if sides.contains(&side) { zoom } else { 1.0 };
            if zoom == 1.0 && by == 0.0 {
                continue;
            }
            // a point that also moves is not held
            let hold = (by == 0.0).then_some(at);
            let about = f64::from(at[side.way()]);
            has_changed |= self.turn(chart, layout, pane, (&[side], hold), |_, end| {
                about + (end - by - about) / zoom
            });
        }
        has_changed
    }

    /// Shows what lies in `rect`, points on screen.
    pub fn zoom_to(&mut self, chart: &Chart, layout: &Layout, pane: usize, rect: Rect) -> bool {
        let Some(area) = layout.scene().panes().get(pane).map(|p| p.rect) else {
            return false;
        };
        self.turn(chart, layout, pane, (&AxisSide::ALL, None), |side, end| {
            let i = side.way();
            let is_first =
                (end - f64::from(area.min[i])).abs() < (end - f64::from(area.max[i])).abs();
            f64::from(if is_first { rect.min[i] } else { rect.max[i] })
        })
    }

    /// Moves `pane` until the point `at` lies in it, with some room about it.
    pub fn follow(&mut self, chart: &Chart, layout: &Layout, pane: usize, at: [f32; 2]) -> bool {
        let Some(area) = layout.scene().panes().get(pane).map(|p| p.rect) else {
            return false;
        };
        let by = [0, 1].map(|i| {
            let room = area.size()[i] * 0.1;
            if at[i] < area.min[i] {
                area.min[i] + room - at[i]
            } else if at[i] > area.max[i] {
                area.max[i] - room - at[i]
            } else {
                0.0
            }
        });
        by != [0.0; 2] && self.pan(chart, layout, pane, by)
    }

    /// Gives every axis of `sides` the ends that `to` makes of its ends on screen. What lies at `hold` stays there.
    fn turn(
        &mut self,
        chart: &Chart,
        layout: &Layout,
        pane: usize,
        (sides, hold): (&[AxisSide], Option<[f32; 2]>),
        to: impl Fn(AxisSide, f64) -> f64,
    ) -> bool {
        let (Some(now), Some(whole)) =
            (layout.scene().panes().get(pane), layout.whole(chart, pane))
        else {
            return false;
        };
        let mut has_changed = false;
        for &side in sides {
            let (Some(axis), Some(all)) = (side.of(&now.place), side.of(&whole)) else {
                continue;
            };
            let [low, high] = axis.ends();
            let mut ends = [low, high].map(|end| axis.value(to(side, end)));
            if let Some(at) = hold {
                ends = all.held(axis, ends, f64::from(at[side.way()]));
            }
            let part = if self.is_open && !all.has_folds() {
                beyond(ends)
            } else {
                within(all, ends)
            };
            let Some(part) = part else { continue };
            if self.part(chart, pane, side) != part {
                self.show(chart, pane, side, part);
                has_changed = true;
            }
        }
        has_changed
    }
}

fn owner_of(chart: &Chart, pane: usize, side: AxisSide) -> Option<usize> {
    if side == AxisSide::Right {
        return Some(pane);
    }
    owner(chart, pane, side.index()).ok()
}

/// The part from `lo` to `hi`, wherever it is; `None` where a number has no digits left to tell its ends apart.
fn beyond([lo, hi]: [f64; 2]) -> Option<Option<Span>> {
    const WIDTH_MIN: f64 = 1e-13;
    let is_wide = hi - lo > lo.abs().max(hi.abs()) * WIDTH_MIN;
    Span::new(lo, hi).filter(|_| is_wide).map(Some)
}

/// The part from `lo` to `hi` moved into `all`; `Some(None)` where it holds all of it, `None` where it is none.
fn within(all: &Placed, [lo, hi]: [f64; 2]) -> Option<Option<Span>> {
    let [from, to] = all.ends();
    let long = to - from;
    // shares of the way along the whole axis; a value past the scale lies past its end
    let share = |v: f64, past: f64| all.px(v).map_or(past, |px| (px - from) / long);
    let (mut a, mut b) = (share(lo, -1.0), share(hi, 2.0));
    if b - a >= 1.0 - 1e-9 {
        return Some(None);
    }
    let over = if a < 0.0 {
        -a
    } else if b > 1.0 {
        1.0 - b
    } else {
        // as it was asked for, to the last bit
        return Span::new(lo, hi).map(Some);
    };
    (a, b) = (a + over, b + over);
    Span::new(all.value(from + a * long), all.value(from + b * long)).map(Some)
}
