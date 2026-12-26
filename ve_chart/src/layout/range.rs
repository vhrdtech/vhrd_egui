//! What an axis shows: its own range, or all that its layers reach.

use crate::chart::{
    Axis, AxisOf, Chart, ChartError, Grow, Layer, Mark, Plane, Range, Rule, Side, Xy,
};
use crate::data::{Extent, Series};
use crate::fold::Folds;
use crate::scale::{DecibelOf, Scale, Span};

/// The room beyond the data on each side, as a part of them.
const MARGIN: f64 = 0.05;

/// The axes of a plane at a right angle.
pub(crate) const ACROSS: usize = 0;
pub(crate) const UP: usize = 1;
pub(crate) const RIGHT: usize = 2;

/// What the layers of an axis reach, and how it ends.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Need {
    extent: Extent,
    /// Whether marks stand on the value 0.
    has_base: bool,
    /// Whether marks need room beyond their values.
    is_loose: bool,
}

impl Need {
    fn join(&mut self, other: Self) {
        self.extent.join(other.extent);
        self.has_base |= other.has_base;
        self.is_loose |= other.is_loose;
    }

    fn of(extent: Extent) -> Self {
        Self {
            extent,
            ..Self::default()
        }
    }

    fn loose(mut self) -> Self {
        self.is_loose = true;
        self
    }

    fn base(mut self) -> Self {
        self.has_base = true;
        self.loose()
    }

    fn values(values: impl IntoIterator<Item = f64>) -> Self {
        let mut extent = Extent::default();
        values.into_iter().for_each(|v| extent.add(v));
        Self::of(extent).loose()
    }

    fn lifted(mut self, lift: f64) -> Self {
        if lift != 0.0 {
            let old = self.extent;
            self.extent = Extent::default();
            [old.lo, old.hi, old.least_positive]
                .iter()
                .for_each(|v| self.extent.add(v + lift));
        }
        self
    }
}

/// What `layer` reaches across and up.
// spirit-level: allow(function-complexity) one flat arm a mark
fn needs(layer: &Layer) -> [Need; 2] {
    let line = |s: &Series| {
        let [x, y] = s.reach();
        [Need::of(x), Need::of(y).loose()]
    };
    let [x, y] = match &layer.mark {
        Mark::Line(s) => line(s),
        Mark::Points(s) => line(s).map(Need::loose),
        Mark::Outline(s) => line(s).map(Need::loose),
        Mark::Sticks(s) => {
            let [x, y] = line(s);
            [x.loose(), y.base()]
        }
        Mark::Area(s) => {
            let [x, y] = line(s);
            [x, y.base()]
        }
        Mark::Bars { bins, grow } => {
            let [x, mut y] = line(bins.series());
            if let Some(lows) = bins.lows() {
                y.join(line(lows)[1]);
            }
            match grow {
                Grow::Up => [x, y.base()],
                Grow::Right => [y.base(), x],
            }
        }
        Mark::Band(band) => {
            let [mut x, mut y] = line(band.low());
            let [x1, y1] = line(band.high());
            x.join(x1);
            y.join(y1);
            [x, y]
        }
        Mark::Region { x, y } => [x, y].map(|r| Need::values(r.iter().flatten().copied())),
        Mark::Rule(Rule::X(v)) => [Need::values([*v]), Need::default()],
        Mark::Rule(Rule::Y(v)) => [Need::default(), Need::values([*v])],
        Mark::Cells { cells, .. } => cells.edges().map(|e| {
            let mut need = Need::values([e.at(0), e.at(1), e.at(e.len() - 1)]);
            need.is_loose = false;
            need
        }),
        Mark::Contours(contours) => {
            let mut all = [Need::default(); 2];
            for s in contours.list().iter().flat_map(|c| &c.lines) {
                let [x, y] = s.reach();
                all[0].join(Need::of(x));
                all[1].join(Need::of(y));
            }
            all
        }
        Mark::Circles(list) => [0, 1].map(|i| {
            Need::values(
                list.iter()
                    .flat_map(|c| [c.center[i] - c.radius, c.center[i] + c.radius]),
            )
        }),
        Mark::Arrows(list) => [0, 1].map(|i| Need::values(list.iter().flatten().map(|p| p[i]))),
        Mark::Boxes(boxes) => boxes.extent().map(|e| Need::of(e).loose()),
        Mark::Names(list) => [0, 1].map(|i| Need::values(list.iter().map(|n| n.at[i]))),
    };
    [x, y.lifted(layer.lift)]
}

/// The pane whose axis `i` the pane `at` has.
pub(crate) fn owner(chart: &Chart, at: usize, i: usize) -> Result<usize, ChartError> {
    let mut pane = at;
    loop {
        let Some(xy) = xy_of(chart, pane) else {
            return Err(ChartError::NoAxisBefore { pane: at });
        };
        match if i == ACROSS { &xy.x } else { &xy.y } {
            AxisOf::Own(_) => return Ok(pane),
            AxisOf::Before if pane == 0 => return Err(ChartError::NoAxisBefore { pane: at }),
            AxisOf::Before => pane -= 1,
        }
    }
}

pub(crate) fn xy_of(chart: &Chart, pane: usize) -> Option<&Xy> {
    match &chart.panes.get(pane)?.plane {
        Plane::Xy(xy) => Some(xy),
        _ => None,
    }
}

/// The axis `i` of `pane`, its own or the one it shares.
pub(crate) fn axis_of(chart: &Chart, pane: usize, i: usize) -> Option<&Axis> {
    if i == RIGHT {
        return xy_of(chart, pane)?.right.as_ref();
    }
    let xy = xy_of(chart, owner(chart, pane, i).ok()?)?;
    match if i == ACROSS { &xy.x } else { &xy.y } {
        AxisOf::Own(axis) => Some(axis),
        AxisOf::Before => None,
    }
}

/// What every axis of the panes needs, into `out`: across, up and right.
pub(crate) fn collect(chart: &Chart, out: &mut Vec<[Need; 3]>) -> Result<(), ChartError> {
    out.clear();
    out.resize(chart.panes.len(), [Need::default(); 3]);
    for (at, pane) in chart.panes.iter().enumerate() {
        let xy = xy_of(chart, at);
        let owners = match xy {
            Some(_) => [owner(chart, at, ACROSS)?, owner(chart, at, UP)?],
            None => [at, at],
        };
        for (layer, l) in pane.layers.iter().enumerate() {
            let [x, y] = needs(l);
            out[owners[ACROSS]][ACROSS].join(x);
            match l.side {
                Side::Left => out[owners[UP]][UP].join(y),
                Side::Right if xy.is_some_and(|xy| xy.right.is_some()) => out[at][RIGHT].join(y),
                Side::Right => return Err(ChartError::NoRightAxis { pane: at, layer }),
            }
        }
    }
    Ok(())
}

/// The values that `axis` shows for `need`; `None` where its scale has no place for them.
pub(crate) fn span(axis: &Axis, need: &Need) -> Option<Span> {
    match axis.range {
        Range::Fixed(span) => {
            let has_place =
                axis.scale.place(span.lo()).is_some() && axis.scale.place(span.hi()).is_some();
            has_place.then_some(span)
        }
        // half a step about the first and the last name
        Range::Fit if axis.scale == Scale::Names && !axis.names.is_empty() => {
            Span::new(-0.5, axis.names.len() as f64 - 0.5)
        }
        Range::Fit => fit(axis.scale, need, axis.folds.as_ref()),
    }
}

/// The colours of `extent` on the scale of `heat`.
pub(crate) fn heat_span(heat: &Axis, extent: Extent) -> Option<Span> {
    span(heat, &Need::of(extent))
}

fn fit(scale: Scale, need: &Need, folds: Option<&Folds>) -> Option<Span> {
    if need.extent.lo > need.extent.hi {
        // nothing to show: an axis all the same
        return match scale {
            Scale::Probability(_) => Span::new(0.01, 0.99),
            _ if scale.needs_positive() => Span::new(0.1, 1.0),
            _ => Span::new(0.0, 1.0),
        };
    }
    let (lo, hi) = ends(scale, need);
    if lo == hi {
        return about(scale, lo);
    }
    let all = Span::new(lo, hi).or_else(|| Span::about(lo))?;
    if need.is_loose {
        // the margin is a share of what is shown
        let folded = folds.map_or(0.0, |f| f.within(all));
        loose(scale, need, all, folded).or(Some(all))
    } else {
        Some(all)
    }
}

/// The ends of `need`, as far as the scale has them, with the base line where a mark stands on it.
fn ends(scale: Scale, need: &Need) -> (f64, f64) {
    let Extent { mut lo, mut hi, .. } = need.extent;
    let is_share = matches!(scale, Scale::Probability(_));
    if scale.needs_positive() {
        lo = need.extent.least_positive;
        if need.has_base && !is_share {
            // the lowest bar has a height too
            lo /= 2.0;
        }
    } else if need.has_base {
        (lo, hi) = (lo.min(0.0), hi.max(0.0));
    }
    if scale == Scale::SquareRoot {
        lo = lo.max(0.0);
    }
    if is_share && hi >= 1.0 {
        hi = 1.0 - lo.min(1e-3);
    }
    (lo, hi)
}

/// A range about one value.
fn about(scale: Scale, v: f64) -> Option<Span> {
    match scale {
        Scale::Probability(_) => Span::new(v / 2.0, 0.5 + v / 2.0),
        Scale::SquareRoot if v > 0.0 => Span::new(v / 2.0, v * 2.0),
        _ if scale.needs_positive() => Span::new(v / 2.0, v * 2.0),
        _ => Span::about(v),
    }
}

/// `all` with a margin at each end that is not the base line.
fn loose(scale: Scale, need: &Need, all: Span, folded: f64) -> Option<Span> {
    let (a, b) = (scale.place(all.lo())?, scale.place(all.hi())?);
    let more = (b - a - folded) * MARGIN;
    let low = match scale {
        _ if need.has_base && all.lo() == 0.0 => a,
        Scale::SquareRoot => (a - more).max(0.0),
        _ => a - more,
    };
    let high = match scale {
        _ if need.has_base && all.hi() == 0.0 => b,
        // the end of the scale is never reached
        Scale::Reciprocal => (b + more).min(b * 0.9),
        _ => b + more,
    };
    Span::new(scale.value(low), scale.value(high))
}

/// Widens one of two linear ranges so that a unit is as long on both axes.
pub(crate) fn square(spans: [Span; 2], size: [f64; 2]) -> Option<[Span; 2]> {
    let each = [0, 1].map(|i| (spans[i].hi() - spans[i].lo()) / size[i]);
    let most = each[0].max(each[1]);
    let widen = |i: usize| {
        let middle = spans[i].lo().midpoint(spans[i].hi());
        let half = most * size[i] / 2.0;
        Span::new(middle - half, middle + half)
    };
    Some([widen(0)?, widen(1)?])
}

/// Whether an axis can be made square with another.
pub(crate) fn is_even(axis: &Axis) -> bool {
    axis.folds.is_none() && matches!(axis.scale, Scale::Linear | Scale::Decibel(DecibelOf::Level))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Distribution;

    fn need(values: &[f64]) -> Need {
        Need::values(values.iter().copied())
    }

    #[test]
    fn a_range_fits_its_data_on_every_scale() {
        let span = |scale, need: &Need| fit(scale, need, None).map(|s| (s.lo(), s.hi()));
        assert_eq!(span(Scale::Linear, &need(&[0.0, 10.0])), Some((-0.5, 10.5)));
        assert_eq!(
            span(Scale::Linear, &need(&[2.0, 10.0]).base()),
            Some((0.0, 10.5))
        );
        assert_eq!(span(Scale::Linear, &need(&[5.0])), Some((4.5, 5.5)));
        assert_eq!(span(Scale::Linear, &Need::default()), Some((0.0, 1.0)));
        let (lo, hi) = span(Scale::Log, &need(&[0.0, 1.0, 1000.0])).unwrap();
        assert!(
            lo > 0.5 && lo < 1.0 && hi > 1000.0,
            "a value of 0 has no place on a log axis"
        );
        assert_eq!(span(Scale::Log, &need(&[-1.0, 0.0])), None);
        let (lo, _) = span(Scale::SquareRoot, &need(&[0.0, 9.0])).unwrap();
        assert_eq!(lo, 0.0);
        let (_, hi) = span(Scale::Probability(Distribution::Normal), &need(&[0.1, 1.0])).unwrap();
        assert!(hi < 1.0);
        let (_, hi) = span(Scale::Reciprocal, &need(&[1.0, 1000.0])).unwrap();
        assert!(hi.is_finite());
    }

    #[test]
    fn a_square_plane_widens_the_closer_axis() {
        let [x, y] = [Span::new(0.0, 10.0).unwrap(), Span::new(0.0, 10.0).unwrap()];
        let [x, y] = square([x, y], [200.0, 100.0]).unwrap();
        assert_eq!((x.lo(), x.hi()), (-5.0, 15.0));
        assert_eq!((y.lo(), y.hi()), (0.0, 10.0));
    }
}
