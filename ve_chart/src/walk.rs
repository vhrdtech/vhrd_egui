//! From one mark to another: how a keyboard reads a chart.

use std::ops::Range;

use crate::chart::{Chart, Grow, Layer, Mark, Role, Rule, Side};
use crate::data::{GapWhy, Levels, Order, Series};
use crate::hit::{Hit, Reading, read};
use crate::layout::ACROSS;
use crate::layout::range::owner;
use crate::place::Place;
use crate::scene::Scene;

/// Where to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// To the left, or a row back where rows have no order across.
    Left,
    /// To the right, or a row on.
    Right,
    /// To the layer that lies above at the same x, or the cell above.
    Up,
    /// To the layer below.
    Down,
}

/// The most rows without an order, or of marks that lie on each other, that one step looks at.
const LOOK_MAX: usize = 65_536;
/// The most nodes a search for peaks looks at.
const NODES_MAX: usize = 4_096;
/// How far a peak stands out from what is beside it, as a part of the pane's height.
const PEAK: f64 = 0.05;

/// The mark `row` of a layer, wherever it is; `None` for a row that is not drawn.
pub fn mark_at(chart: &Chart, scene: &Scene, [pane, layer]: [usize; 2], row: usize) -> Option<Hit> {
    let l = chart.panes.get(pane)?.layers.get(layer)?;
    let place = &scene.panes().get(pane)?.place;
    let (values, end) = values_at(&l.mark, row)?;
    let at = place.px(l.side, [end[0], end[1] + l.lift])?;
    at.iter().all(|v| v.is_finite()).then_some(Hit {
        pane,
        layer,
        row: Some(row),
        values,
        at: at.map(|v| v as f32),
        distance: 0.0,
    })
}

/// The values of a row, and the values of the point that stands for it.
// spirit-level: allow(function-complexity) one flat arm a mark
fn values_at(mark: &Mark, row: usize) -> Option<([f64; 2], [f64; 2])> {
    let both = |v: [f64; 2]| Some((v, v));
    match mark {
        Mark::Line(s) | Mark::Points(s) | Mark::Sticks(s) | Mark::Area(s) | Mark::Outline(s) => {
            both(point(s, row)?)
        }
        Mark::Band(band) => both(point(band.low(), row)?),
        Mark::Bars { bins, grow } => {
            let ([a, b], tall) = bins.bin(row)?;
            let (middle, top) = (a.midpoint(b), bins.base(row) + tall);
            Some(match grow {
                Grow::Up => ([middle, tall], [middle, top]),
                Grow::Right => ([tall, middle], [top, middle]),
            })
        }
        Mark::Cells { cells, .. } => {
            let [columns, rows] = cells.size();
            let (column, up) = (row % columns, row / columns);
            if up >= rows || !cells.value(column, up).is_finite() {
                return None;
            }
            let [xs, ys] = cells.edges();
            both([
                xs.at(column).midpoint(xs.at(column + 1)),
                ys.at(up).midpoint(ys.at(up + 1)),
            ])
        }
        Mark::Boxes(boxes) => {
            let [a, b] = *boxes.list().get(row)?;
            both([a[0].midpoint(b[0]), a[1].midpoint(b[1])])
        }
        Mark::Circles(list) => {
            let c = list.get(row)?;
            both([c.center[0] + c.radius, c.center[1]])
        }
        Mark::Arrows(list) => both(list.get(row)?[1]),
        Mark::Names(list) => both(list.get(row)?.at),
        Mark::Region { .. } | Mark::Rule(_) | Mark::Contours(_) => None,
    }
}

/// A point that is drawn.
fn point(s: &Series, row: usize) -> Option<[f64; 2]> {
    let is_drawn = row < s.len()
        && s.gap_at(row)
            .is_none_or(|gap| gap.why != GapWhy::NotRecorded);
    let p = s.point(row);
    (is_drawn && p.iter().all(|v| v.is_finite())).then_some(p)
}

/// Where a keyboard starts to read: the mark nearest to the middle of the first pane that has one.
pub fn start(chart: &Chart, scene: &Scene) -> Option<Hit> {
    scene.panes().iter().enumerate().find_map(|(pane, area)| {
        let middle = area.rect.middle().map(f64::from);
        let layers = chart.panes.get(pane)?.layers.iter().enumerate();
        layers
            .filter_map(|(layer, l)| {
                let [x, _] = area.place.value(l.side, middle)?;
                let row = match read(l, x) {
                    Some(Reading::Point { row, .. }) => row,
                    _ => l.mark.rows() / 2,
                };
                let is_in = |hit: &Hit| area.rect.holds(hit.at);
                mark_at(chart, scene, [pane, layer], row)
                    .filter(is_in)
                    .or_else(|| {
                        let rows = 0..l.mark.rows().min(LOOK_MAX);
                        rows.filter_map(|row| mark_at(chart, scene, [pane, layer], row))
                            .find(is_in)
                    })
            })
            .next()
    })
}

/// The mark beside `from`, at least `least` points further on in the same layer; the last one before the end where none
/// is as far. `None` at the end.
pub fn step(chart: &Chart, scene: &Scene, from: &Hit, way: Way, least: f32) -> Option<Hit> {
    let l = layer_of(chart, from)?;
    let row = from.row?;
    let at = [from.pane, from.layer];
    let is_on = match way {
        Way::Left | Way::Right => (way == Way::Right) == is_rising(l, scene, from.pane),
        Way::Up | Way::Down => {
            let Mark::Cells { cells, .. } = &l.mark else {
                return beside(chart, scene, from, way);
            };
            let columns = cells.size()[0];
            let mut rows = steps(row, l.mark.rows(), columns, way == Way::Up);
            return rows.find_map(|row| mark_at(chart, scene, at, row));
        }
    };
    let series = series_of(&l.mark).filter(|s| s.levels().order() != Order::Free);
    let mut last = None;
    if let Some(s) = series {
        // straight to where it is far enough: rows may lie a thousandth of a point apart
        let place = &scene.panes().get(from.pane)?.place;
        let to = if way == Way::Right { least } else { -least };
        let here = [from.at[0] + to, from.at[1]].map(f64::from);
        let x = place.value(l.side, here)?[0];
        let far = if is_on {
            first_past(s, x).max(row + 1)
        } else {
            first_past(s, x).min(row)
        };
        let mut rows = steps(if is_on { far - 1 } else { far }, s.len(), 1, is_on);
        let mut found =
            over_gaps(s, rows.next(), is_on).filter_map(|row| mark_at(chart, scene, at, row));
        if let Some(hit) = found.next() {
            return Some(hit);
        }
        let end = if is_on { s.len() - 1 } else { 0 };
        return (end != row)
            .then(|| mark_at(chart, scene, at, end))
            .flatten();
    }
    for row in steps(row, l.mark.rows(), 1, is_on).take(LOOK_MAX) {
        let Some(hit) = mark_at(chart, scene, at, row) else {
            continue;
        };
        let d = [hit.at[0] - from.at[0], hit.at[1] - from.at[1]];
        last = Some(hit);
        if d[0].abs().max(d[1].abs()) >= least {
            break;
        }
    }
    last
}

/// The next peak of the layer of `from`: where it stands out by a twentieth of the pane's height from what is beside
/// it. Only what the pane shows across is searched.
pub fn next_peak(chart: &Chart, scene: &Scene, from: &Hit, is_right: bool) -> Option<Hit> {
    let rows = peaks(chart, scene, [from.pane, from.layer]);
    let row = from.row?;
    let is_on = is_right == is_rising(layer_of(chart, from)?, scene, from.pane);
    let next = if is_on {
        rows.into_iter().find(|r| *r > row)
    } else {
        rows.into_iter().rev().find(|r| *r < row)
    };
    mark_at(chart, scene, [from.pane, from.layer], next?)
}

/// The next mark in `pane` that means [`Role::Fault`] or [`Role::Warning`], right or left of `from`.
pub fn next_fault(chart: &Chart, scene: &Scene, from: &Hit, is_right: bool) -> Option<Hit> {
    let pane = from.pane;
    let sign = if is_right { 1.0 } else { -1.0 };
    let key = |hit: &Hit| (hit.at[0] * sign, hit.layer, hit.row);
    let is_after = |hit: &Hit| {
        let (a, b) = (key(hit), key(from));
        a.0.total_cmp(&b.0)
            .then((a.1, a.2).cmp(&(b.1, b.2)))
            .is_gt()
    };
    let layers = chart.panes.get(pane)?.layers.iter().enumerate();
    layers
        .filter(|(_, l)| matches!(l.look.role, Role::Fault | Role::Warning))
        .filter_map(|(layer, l)| {
            let sorted = series_of(&l.mark).filter(|s| s.levels().order() != Order::Free);
            if let Some(s) = sorted {
                let place = &scene.panes().get(pane)?.place;
                let x = place.value(l.side, from.at.map(f64::from))?[0];
                let is_on = is_right == is_rising(l, scene, pane);
                let near = first_past(s, x);
                let first = if is_on {
                    near.saturating_sub(1)
                } else {
                    near.min(s.len() - 1)
                };
                return over_gaps(s, Some(first), is_on)
                    .filter_map(|row| mark_at(chart, scene, [pane, layer], row))
                    .find(is_after);
            }
            let rows = 0..l.mark.rows().min(LOOK_MAX);
            rows.filter_map(|row| mark_at(chart, scene, [pane, layer], row))
                .chain(alone(chart, scene, [pane, layer]))
                .filter(is_after)
                .min_by(|a, b| key(a).0.total_cmp(&key(b).0))
        })
        .min_by(|a, b| key(a).0.total_cmp(&key(b).0))
}

/// The rows of the peaks of a layer that its pane shows, in order.
pub fn peaks(chart: &Chart, scene: &Scene, [pane, layer]: [usize; 2]) -> Vec<usize> {
    let mut out = Vec::new();
    let l = chart.panes.get(pane).and_then(|p| p.layers.get(layer));
    let Some((l, area)) = l.zip(scene.panes().get(pane)) else {
        return out;
    };
    let Some(s) = series_of(&l.mark) else {
        return out;
    };
    // how high a value lies, as a part of the pane
    let axis = match (&area.place, l.side) {
        (Place::Xy { y, .. }, Side::Left) => Some(y),
        (Place::Xy { right, .. }, Side::Right) => right.as_ref(),
        _ => None,
    };
    let [_, reach] = s.extent();
    let height = |v: f64| match axis {
        Some(axis) => {
            let [from, to] = axis.ends();
            axis.px(v + l.lift).map(|px| (px - from) / (to - from))
        }
        None => Some((v - reach.lo) / (reach.hi - reach.lo)),
    };
    let rows = rows_shown(s, l, area.rect.min[0], area.rect.max[0], &area.place);
    let levels = s.levels();
    let size = |level: usize| Levels::rows(level, 0, usize::MAX).len();
    let level = (0..levels.depth()).find(|level| rows.len() / size(*level) <= NODES_MAX);
    let mut search = Search::default();
    if rows.len() <= NODES_MAX || level.is_none() {
        for row in rows.take(LOOK_MAX) {
            if let Some(h) = point(s, row).and_then(|p| height(p[1])) {
                out.extend(search.next(h, row));
            }
        }
        return out;
    }
    let level = level.unwrap_or_default();
    let nodes = rows.start / size(level)..rows.end.div_ceil(size(level)).min(levels.count(level));
    for at in nodes {
        let [_, y] = levels.bounds(s.x(), level, at);
        if !y.is_some() {
            continue;
        }
        // the lowest first: a peak then stands out from its own surroundings too
        for v in [y.lo, y.hi] {
            if let Some(h) = height(v) {
                out.extend(search.next(h, at));
            }
        }
    }
    // the row within its node
    for at in &mut out {
        let rows = Levels::rows(level, *at, s.len());
        let top = rows
            .clone()
            .filter_map(|row| Some((row, point(s, row)?[1])))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        *at = top.map_or(rows.start, |(row, _)| row);
    }
    out.dedup();
    out
}

/// Finds what stands out in heights given one by one.
#[derive(Default)]
struct Search {
    /// The lowest since the last peak, and the highest after it with where it is.
    low: Option<f64>,
    high: Option<(f64, usize)>,
}

impl Search {
    /// Takes the height at `at`; gives the peak that this shows to be one.
    fn next(&mut self, h: f64, at: usize) -> Option<usize> {
        let low = *self.low.get_or_insert(h);
        match self.high {
            Some((top, _)) if h > top => self.high = Some((h, at)),
            Some((top, peak)) if h <= top - PEAK => {
                (self.low, self.high) = (Some(h), None);
                return Some(peak);
            }
            Some(_) => {}
            None if h >= low + PEAK => self.high = Some((h, at)),
            None => self.low = Some(low.min(h)),
        }
        None
    }
}

fn layer_of<'a>(chart: &'a Chart, hit: &Hit) -> Option<&'a Layer> {
    chart.panes.get(hit.pane)?.layers.get(hit.layer)
}

fn series_of(mark: &Mark) -> Option<&Series> {
    match mark {
        Mark::Line(s) | Mark::Points(s) | Mark::Sticks(s) | Mark::Area(s) | Mark::Outline(s) => {
            Some(s)
        }
        Mark::Band(band) => Some(band.low()),
        Mark::Bars {
            bins,
            grow: Grow::Up,
        } => Some(bins.series()),
        _ => None,
    }
}

/// Whether later rows lie further right.
fn is_rising(l: &Layer, scene: &Scene, pane: usize) -> bool {
    let is_reversed = matches!(
        scene.panes().get(pane).map(|p| &p.place),
        Some(Place::Xy { x, .. }) if x.ends()[1] < x.ends()[0]
    );
    let is_falling = series_of(&l.mark).is_some_and(|s| s.levels().order() == Order::Falling);
    is_reversed == is_falling
}

/// The rows after `row`, or before it, `by` apart.
fn steps(row: usize, len: usize, by: usize, is_on: bool) -> impl Iterator<Item = usize> {
    std::iter::successors(Some(row), move |row| {
        if is_on {
            row.checked_add(by).filter(|row| *row < len)
        } else {
            row.checked_sub(by)
        }
    })
    .skip(1)
}

/// The rows from `first` on, or back, without those that are not recorded: a stretch is left out at once.
fn over_gaps(s: &Series, first: Option<usize>, is_on: bool) -> impl Iterator<Item = usize> {
    let mut row = first.filter(|row| *row < s.len());
    std::iter::from_fn(move || {
        while let Some(gap) = s.gap_at(row?).filter(|gap| gap.why == GapWhy::NotRecorded) {
            row = if is_on {
                Some(gap.rows.end).filter(|row| *row < s.len())
            } else {
                gap.rows.start.checked_sub(1)
            };
        }
        let now = row?;
        row = steps(now, s.len(), 1, is_on).next();
        Some(now)
    })
}

/// How many rows of a sorted series lie before `x` or at it.
fn first_past(s: &Series, x: f64) -> usize {
    let is_rising = s.levels().order() == Order::Rising;
    let (mut lo, mut hi) = (0, s.len());
    while lo < hi {
        let middle = lo.midpoint(hi);
        let v = s.point(middle)[0];
        if (v <= x && is_rising) || (v >= x && !is_rising) {
            lo = middle + 1;
        } else {
            hi = middle;
        }
    }
    lo
}

/// The rows between two points of the screen; all of a series without an order.
fn rows_shown(s: &Series, l: &Layer, from: f32, to: f32, place: &Place) -> Range<usize> {
    if s.levels().order() == Order::Free {
        return 0..s.len();
    }
    let x = |px: f32| place.value(l.side, [f64::from(px), 0.0]).map(|v| v[0]);
    let (Some(a), Some(b)) = (x(from), x(to)) else {
        return 0..s.len();
    };
    let (a, b) = (first_past(s, a), first_past(s, b));
    a.min(b)..a.max(b).min(s.len())
}

/// The nearest layer above or below at the x of `from`, through the panes that share its axis across.
fn beside(chart: &Chart, scene: &Scene, from: &Hit, way: Way) -> Option<Hit> {
    let from_owner = owner(chart, from.pane, ACROSS).ok();
    let away = |hit: &Hit| {
        let up = from.at[1] - hit.at[1];
        if way == Way::Up { up } else { -up }
    };
    let panes = chart.panes.iter().enumerate();
    panes
        .filter(|(pane, _)| {
            *pane == from.pane
                || (from_owner.is_some() && owner(chart, *pane, ACROSS).ok() == from_owner)
        })
        .flat_map(|(pane, p)| {
            p.layers
                .iter()
                .enumerate()
                .map(move |(at, l)| (pane, at, l))
        })
        .filter(|(pane, layer, _)| (*pane, *layer) != (from.pane, from.layer))
        .filter_map(|(pane, layer, l)| {
            let place = &scene.panes().get(pane)?.place;
            let x = place.value(l.side, from.at.map(f64::from))?[0];
            match read(l, x)? {
                Reading::Point { row, .. } => mark_at(chart, scene, [pane, layer], row),
                Reading::Gap(_) => None,
            }
        })
        .filter(|hit| {
            // of marks on each other the later one counts as higher, so that no step comes back
            let is_past = (hit.pane, hit.layer) > (from.pane, from.layer);
            away(hit) > 0.0 || (away(hit) == 0.0 && is_past == (way == Way::Up))
        })
        .min_by(|a, b| {
            let order = (a.pane, a.layer).cmp(&(b.pane, b.layer));
            let order = if way == Way::Up {
                order
            } else {
                order.reverse()
            };
            away(a).total_cmp(&away(b)).then(order)
        })
}

/// A mark without rows as a hit: the middle of a region, a rule at the middle of the pane.
fn alone(chart: &Chart, scene: &Scene, [pane, layer]: [usize; 2]) -> Option<Hit> {
    let l = chart.panes.get(pane)?.layers.get(layer)?;
    let area = scene.panes().get(pane)?;
    let mut values = area
        .place
        .value(l.side, area.rect.middle().map(f64::from))?;
    match &l.mark {
        Mark::Region { x, y } => {
            for (v, ends) in values.iter_mut().zip([x, y]) {
                if let Some([a, b]) = ends {
                    *v = a.midpoint(*b);
                }
            }
        }
        Mark::Rule(Rule::X(v)) => values[0] = *v,
        Mark::Rule(Rule::Y(v)) => values[1] = *v,
        _ => return None,
    }
    Some(Hit {
        pane,
        layer,
        row: None,
        values,
        at: area.place.px(l.side, values)?.map(|v| v as f32),
        distance: 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peak_stands_out_on_both_sides() {
        let found = |heights: &[f64]| {
            let mut search = Search::default();
            let next = |(at, h): (usize, &f64)| search.next(*h, at);
            heights
                .iter()
                .enumerate()
                .filter_map(next)
                .collect::<Vec<_>>()
        };
        assert_eq!(found(&[0.0, 0.5, 0.2, 0.9, 0.1]), [1, 3]);
        assert_eq!(found(&[0.9, 0.5, 0.1]), [], "it only falls");
        assert_eq!(found(&[0.1, 0.5, 0.9]), [], "it may rise on");
        assert_eq!(found(&[0.5, 0.52, 0.5, 0.53, 0.5]), [], "noise");
    }
}
