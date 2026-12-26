//! The data of a chart: columns, series with their gaps, bins and cells, each checked once when it is made.
//!
//! Making one reads every value, which for millions of them belongs on a thread of its own. After that a frame reads
//! what its pixels need. All are cheap to clone.

mod boxes;
mod cells;
mod contours;
mod levels;
mod shades;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

pub use boxes::Boxes;
pub(crate) use boxes::Hull;
pub(crate) use cells::Grid;
pub use cells::{Cells, Kept};
pub use contours::{Contour, Contours};
pub(crate) use levels::{Levels, Order, RADIX};
pub use shades::Shades;

/// The most gaps a series lists. Single missing values need none: they are not finite.
pub const GAPS_MAX: usize = 10_000;

/// Values one after the other.
#[derive(Clone, Debug, PartialEq)]
pub enum Column {
    /// `len` values from `start`, a `step` apart: samples over time, bins of one width.
    Even {
        /// The first value.
        start: f64,
        /// From one value to the next, not 0.
        step: f64,
        /// How many.
        len: usize,
    },
    /// The values themselves.
    Values(Arc<[f64]>),
}

impl Column {
    /// How many values it has.
    pub fn len(&self) -> usize {
        match self {
            Self::Even { len, .. } => *len,
            Self::Values(v) => v.len(),
        }
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The value `row`; `None` past its end.
    pub fn get(&self, row: usize) -> Option<f64> {
        match self {
            Self::Even { start, step, len } => (row < *len).then(|| start + step * row as f64),
            Self::Values(v) => v.get(row).copied(),
        }
    }

    /// The value `row`, NaN past its end, as a missing one.
    pub(crate) fn at(&self, row: usize) -> f64 {
        self.get(row).unwrap_or(f64::NAN)
    }
}

impl From<Vec<f64>> for Column {
    fn from(values: Vec<f64>) -> Self {
        Self::Values(values.into())
    }
}

impl FromIterator<f64> for Column {
    fn from_iter<I: IntoIterator<Item = f64>>(values: I) -> Self {
        Self::Values(values.into_iter().collect())
    }
}

/// Why a stretch of data is not drawn as the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GapWhy {
    /// Nothing was recorded.
    NotRecorded,
    /// Recorded, but not to be believed.
    NotTrusted,
    /// Left out by a person or a fit.
    LeftOut,
}

/// A stretch of rows that no line crosses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gap {
    /// Its rows. An empty range `5..5` is a gap between rows 4 and 5.
    pub rows: Range<usize>,
    /// Why.
    pub why: GapWhy,
}

/// What is wrong with the data given.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DataError {
    /// Two columns that belong together differ in length.
    Lengths {
        /// How long one is.
        want: usize,
        /// How long the other is.
        got: usize,
    },
    /// Steps of an even column that are 0 or not finite.
    Step(f64),
    /// Edges of bins or cells that do not rise.
    Edges {
        /// The first edge that is not above the one before.
        at: usize,
    },
    /// A gap out of order, or past the last row.
    Gap {
        /// Which one.
        at: usize,
    },
    /// More gaps than [`GAPS_MAX`].
    Gaps(usize),
    /// A folded stretch that is empty, not finite, or not after the one before.
    Fold {
        /// Which one.
        at: usize,
    },
    /// The scale of the colours has no place for the values.
    Colours,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lengths { want, got } => {
                write!(f, "a column has {got} values where {want} belong to it")
            }
            Self::Step(step) => write!(f, "an even column has a step of {step}"),
            Self::Edges { at } => write!(f, "edge {at} is not above the one before"),
            Self::Gap { at } => write!(f, "gap {at} is out of order or past the last row"),
            Self::Gaps(count) => write!(f, "{count} gaps, at most {GAPS_MAX} are drawn"),
            Self::Fold { at } => write!(f, "fold {at} is empty or not after the one before"),
            Self::Colours => write!(f, "the scale of the colours has no place for the values"),
        }
    }
}

impl std::error::Error for DataError {}

/// The values of one direction: from the lowest to the highest, and the lowest above 0, where a log axis starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    /// The lowest.
    pub lo: f64,
    /// The highest.
    pub hi: f64,
    /// The lowest above 0; infinite where there is none.
    pub least_positive: f64,
}

impl Default for Extent {
    /// Of nothing: the low end above the high one.
    fn default() -> Self {
        Self {
            lo: f64::INFINITY,
            hi: f64::NEG_INFINITY,
            least_positive: f64::INFINITY,
        }
    }
}

impl Extent {
    /// Takes in `v`, unless it is not finite.
    pub(crate) fn add(&mut self, v: f64) {
        if v.is_finite() {
            self.lo = self.lo.min(v);
            self.hi = self.hi.max(v);
            if v > 0.0 {
                self.least_positive = self.least_positive.min(v);
            }
        }
    }

    pub(crate) fn join(&mut self, other: Self) {
        self.lo = self.lo.min(other.lo);
        self.hi = self.hi.max(other.hi);
        self.least_positive = self.least_positive.min(other.least_positive);
    }
}

/// Points in order: a curve, samples, measured values.
///
/// A value that is not finite is missing, and no line crosses it. Where x never turns back, a frame costs by its
/// pixels; a curve of any other order costs by the parts of it that are apart on screen.
#[derive(Clone, Debug)]
pub struct Series(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    x: Column,
    y: Column,
    gaps: Vec<Gap>,
    levels: Levels,
    extent: [Extent; 2],
    errors: [Option<Error>; 2],
    /// The extent with the errors.
    reach: [Extent; 2],
}

impl PartialEq for Series {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (&*self.0, &*other.0);
        Arc::ptr_eq(&self.0, &other.0)
            || (a.x == b.x && a.y == b.y && a.gaps == b.gaps && a.errors == b.errors)
    }
}

impl Series {
    /// The points of `x` and `y`, without gaps.
    pub fn new(x: impl Into<Column>, y: impl Into<Column>) -> Result<Self, DataError> {
        Self::with_gaps(x, y, Vec::new())
    }

    /// The points of `x` and `y` with `gaps`, in order and apart.
    pub fn with_gaps(
        x: impl Into<Column>,
        y: impl Into<Column>,
        gaps: Vec<Gap>,
    ) -> Result<Self, DataError> {
        let (x, y) = (x.into(), y.into());
        if x.len() != y.len() {
            return Err(DataError::Lengths {
                want: x.len(),
                got: y.len(),
            });
        }
        Self::build(x, y, gaps)
    }

    /// As [`Self::with_gaps`], for an `x` that may be longer than `y`: the edges of bins.
    fn build(x: Column, y: Column, gaps: Vec<Gap>) -> Result<Self, DataError> {
        for column in [&x, &y] {
            if let Column::Even { start, step, .. } = column
                && !(step.is_finite() && *step != 0.0 && start.is_finite())
            {
                return Err(DataError::Step(*step));
            }
        }
        if gaps.len() > GAPS_MAX {
            return Err(DataError::Gaps(gaps.len()));
        }
        let mut end = 0;
        for (at, gap) in gaps.iter().enumerate() {
            if gap.rows.start < end || gap.rows.end < gap.rows.start || gap.rows.end > y.len() {
                return Err(DataError::Gap { at });
            }
            end = gap.rows.end;
        }
        let mut extent = [Extent::default(); 2];
        for row in 0..y.len() {
            extent[1].add(y.at(row));
        }
        match &x {
            Column::Even { .. } => [0, x.len().saturating_sub(1)]
                .iter()
                .for_each(|row| extent[0].add(x.at(*row))),
            Column::Values(v) => v.iter().for_each(|v| extent[0].add(*v)),
        }
        if let Column::Even { .. } = x
            && extent[0].lo <= 0.0
        {
            // the first value above 0 lies between the two ends
            (0..x.len()).for_each(|row| extent[0].add(x.at(row)));
        }
        let levels = Levels::new(&x, &y);
        Ok(Self(Arc::new(Inner {
            x,
            y,
            gaps,
            levels,
            extent,
            errors: [None, None],
            reach: extent,
        })))
    }

    /// With the errors of x and y.
    pub fn with_errors(self, errors: [Option<Error>; 2]) -> Result<Self, DataError> {
        let mut reach = self.0.extent;
        for (axis, error) in errors.iter().enumerate() {
            let Some(error) = error else { continue };
            if let Some(got) = error.lengths().find(|got| *got != self.len()) {
                return Err(DataError::Lengths {
                    want: self.len(),
                    got,
                });
            }
            for row in 0..self.len() {
                let value = self.point(row)[axis];
                let [under, over] = error.at(row, value);
                reach[axis].add(value - under);
                reach[axis].add(value + over);
            }
        }
        let inner = match Arc::try_unwrap(self.0) {
            Ok(inner) => Inner {
                errors,
                reach,
                ..inner
            },
            Err(shared) => {
                let Self(new) =
                    Self::build(shared.x.clone(), shared.y.clone(), shared.gaps.clone())?;
                match Arc::try_unwrap(new) {
                    Ok(inner) => Inner {
                        errors,
                        reach,
                        ..inner
                    },
                    Err(_) => unreachable!("a series just built is held once"),
                }
            }
        };
        Ok(Self(Arc::new(inner)))
    }

    /// With the error of y.
    pub fn measured(self, error: Error) -> Result<Self, DataError> {
        self.with_errors([None, Some(error)])
    }

    /// How many points it has, missing ones included.
    pub fn len(&self) -> usize {
        self.0.y.len()
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The point `row`; NaN past the end and for a missing value.
    pub fn point(&self, row: usize) -> [f64; 2] {
        [self.0.x.at(row), self.0.y.at(row)]
    }

    /// The gaps, in order.
    pub fn gaps(&self) -> &[Gap] {
        &self.0.gaps
    }

    /// What x and y reach.
    pub fn extent(&self) -> [Extent; 2] {
        self.0.extent
    }

    /// The errors of x and y.
    pub fn errors(&self) -> &[Option<Error>; 2] {
        &self.0.errors
    }

    /// What x and y reach with their errors.
    pub(crate) fn reach(&self) -> [Extent; 2] {
        self.0.reach
    }

    pub(crate) fn x(&self) -> &Column {
        &self.0.x
    }

    pub(crate) fn y(&self) -> &Column {
        &self.0.y
    }

    pub(crate) fn levels(&self) -> &Levels {
        &self.0.levels
    }

    /// The gap that `row` lies in.
    pub(crate) fn gap_at(&self, row: usize) -> Option<&Gap> {
        let i = self.0.gaps.partition_point(|g| g.rows.end <= row);
        self.0.gaps.get(i).filter(|g| g.rows.contains(&row))
    }

    /// The stretches of `rows` between gaps.
    pub(crate) fn runs(&self, rows: Range<usize>) -> impl Iterator<Item = Range<usize>> + '_ {
        let first = self.0.gaps.partition_point(|g| g.rows.end <= rows.start);
        let mut from = rows.start;
        let mut gaps = self.0.gaps[first..].iter();
        let mut is_done = false;
        std::iter::from_fn(move || {
            while !is_done {
                let next = gaps.next().filter(|g| g.rows.start < rows.end);
                let run = from..next.map_or(rows.end, |g| g.rows.start);
                match next {
                    Some(gap) => from = gap.rows.end,
                    None => is_done = true,
                }
                if !run.is_empty() {
                    return Some(run);
                }
            }
            None
        })
    }

    /// This one's y less `other`'s, row by row: what a fit left over.
    pub fn less(&self, other: &Self) -> Result<Self, DataError> {
        self.against(other, |_| 1.0)
    }

    /// This one's y less `other`'s, over the error of each row: how many errors a fit is off. Without errors a pull is
    /// missing.
    pub fn pulls(&self, other: &Self) -> Result<Self, DataError> {
        self.against(other, |row| {
            let value = self.0.y.at(row);
            let Some(error) = &self.0.errors[1] else {
                return f64::NAN;
            };
            let [under, over] = error.at(row, value);
            // the error on the side of the fit
            if value < other.0.y.at(row) {
                over
            } else {
                under
            }
        })
    }

    fn against(&self, other: &Self, by: impl Fn(usize) -> f64) -> Result<Self, DataError> {
        if self.len() != other.len() {
            return Err(DataError::Lengths {
                want: self.len(),
                got: other.len(),
            });
        }
        let y = (0..self.len()).map(|row| (self.0.y.at(row) - other.0.y.at(row)) / by(row));
        Self::with_gaps(self.0.x.clone(), y.collect::<Column>(), self.0.gaps.clone())
    }
}

/// The error of each value of a series, up and down.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The same for all.
    Same(f64),
    /// One for each row.
    Each(Column),
    /// One down and one up for each row.
    Between {
        /// How far the true value may lie under.
        under: Column,
        /// How far above.
        over: Column,
    },
    /// The square root of the value itself, a count.
    Count,
}

impl Error {
    /// How far `value` of `row` may be off, down and up; NaN for none.
    pub fn at(&self, row: usize, value: f64) -> [f64; 2] {
        match self {
            Self::Same(e) => [*e; 2],
            Self::Each(c) => [c.at(row); 2],
            Self::Between { under, over } => [under.at(row), over.at(row)],
            Self::Count => [value.max(0.0).sqrt(); 2],
        }
    }

    /// How long its columns are.
    fn lengths(&self) -> impl Iterator<Item = usize> {
        let (a, b) = match self {
            Self::Same(_) | Self::Count => (None, None),
            Self::Each(c) => (Some(c.len()), None),
            Self::Between { under, over } => (Some(under.len()), Some(over.len())),
        };
        a.into_iter().chain(b)
    }
}

/// The area between two values at each x: a confidence band, limits.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    low: Series,
    high: Series,
}

impl Band {
    /// Between `low` and `high` over `x`.
    pub fn new(
        x: impl Into<Column>,
        low: impl Into<Column>,
        high: impl Into<Column>,
    ) -> Result<Self, DataError> {
        let x = x.into();
        Ok(Self {
            low: Series::new(x.clone(), low)?,
            high: Series::new(x, high)?,
        })
    }

    /// Its lower side.
    pub fn low(&self) -> &Series {
        &self.low
    }

    /// Its upper side, over the same x.
    pub fn high(&self) -> &Series {
        &self.high
    }
}

/// Counts or other heights over the stretches between edges: a histogram.
#[derive(Clone, Debug, PartialEq)]
pub struct Bins {
    /// The lower edges with the upper ends of the bars.
    tops: Series,
    /// What the bars stand on, where that is not 0.
    base: Option<Base>,
}

#[derive(Clone, Debug, PartialEq)]
struct Base {
    heights: Column,
    lows: Series,
}

impl Bins {
    /// The `heights` between `edges`, which rise and are one more.
    pub fn new(edges: impl Into<Column>, heights: impl Into<Column>) -> Result<Self, DataError> {
        let (edges, heights) = (edges.into(), heights.into());
        if edges.len() != heights.len() + 1 {
            return Err(DataError::Lengths {
                want: heights.len() + 1,
                got: edges.len(),
            });
        }
        check_edges(&edges)?;
        Ok(Self {
            tops: Series::build(edges, heights, Vec::new())?,
            base: None,
        })
    }

    /// The same bars standing on those of `below`, which has the same edges.
    pub fn on(self, below: &Self) -> Result<Self, DataError> {
        if self.tops.x() != below.tops.x() {
            let want = self.tops.x().len();
            let got = below.tops.x().len();
            return Err(if want == got {
                DataError::Edges { at: 0 }
            } else {
                DataError::Lengths { want, got }
            });
        }
        let lows: Vec<f64> = (0..below.len()).map(|row| below.tops.y().at(row)).collect();
        self.with_base(lows)
    }

    /// The same bars, each standing on its value of `base` and not on 0.
    pub fn with_base(self, base: impl Into<Column>) -> Result<Self, DataError> {
        let base = base.into();
        let (want, got) = (self.len(), base.len());
        if want != got {
            return Err(DataError::Lengths { want, got });
        }
        let edges = self.tops.x().clone();
        let heights = self.heights().clone();
        let tops: Column = (0..want)
            .map(|row| base.at(row) + heights.at(row))
            .collect();
        Ok(Self {
            tops: Series::build(edges.clone(), tops, Vec::new())?,
            base: Some(Base {
                heights,
                lows: Series::build(edges, base, Vec::new())?,
            }),
        })
    }

    fn heights(&self) -> &Column {
        match &self.base {
            Some(base) => &base.heights,
            None => self.tops.y(),
        }
    }

    /// What bar `row` stands on: 0 without a base.
    pub fn base(&self, row: usize) -> f64 {
        self.base.as_ref().map_or(0.0, |b| b.lows.y().at(row))
    }

    /// The lower edges with what the bars stand on.
    pub(crate) fn lows(&self) -> Option<&Series> {
        self.base.as_ref().map(|b| &b.lows)
    }

    /// How many bins it has.
    pub fn len(&self) -> usize {
        self.tops.len()
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.tops.is_empty()
    }

    /// The edges and the height of bin `row`.
    pub fn bin(&self, row: usize) -> Option<([f64; 2], f64)> {
        (row < self.len()).then(|| {
            (
                [self.tops.x().at(row), self.tops.x().at(row + 1)],
                self.heights().at(row),
            )
        })
    }

    /// The lower edges with the upper ends of the bars.
    pub(crate) fn series(&self) -> &Series {
        &self.tops
    }
}

/// Edges that rise, all finite.
pub(crate) fn check_edges(edges: &Column) -> Result<(), DataError> {
    if let Column::Even { step, .. } = edges {
        return if *step > 0.0 {
            Ok(())
        } else {
            Err(DataError::Step(*step))
        };
    }
    if !edges.at(0).is_finite() {
        return Err(DataError::Edges { at: 0 });
    }
    let falls = |at: &usize| !(edges.at(*at) > edges.at(at - 1) && edges.at(*at).is_finite());
    match (1..edges.len()).find(falls) {
        Some(at) => Err(DataError::Edges { at }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn even(len: usize) -> Column {
        Column::Even {
            start: 0.0,
            step: 1.0,
            len,
        }
    }

    #[test]
    fn data_that_does_not_fit_is_refused() {
        assert_eq!(
            Series::new(even(3), vec![1.0]).unwrap_err(),
            DataError::Lengths { want: 3, got: 1 }
        );
        let gap = |rows| Gap {
            rows,
            why: GapWhy::LeftOut,
        };
        assert_eq!(
            Series::with_gaps(even(3), vec![1.0; 3], vec![gap(1..2), gap(0..1)]).unwrap_err(),
            DataError::Gap { at: 1 }
        );
        assert_eq!(
            Series::with_gaps(even(3), vec![1.0; 3], vec![gap(1..4)]).unwrap_err(),
            DataError::Gap { at: 0 }
        );
        assert_eq!(
            Bins::new(vec![0.0, 2.0, 1.0], vec![1.0, 1.0]).unwrap_err(),
            DataError::Edges { at: 2 }
        );
        let still = Column::Even {
            start: 0.0,
            step: 0.0,
            len: 3,
        };
        assert_eq!(
            Series::new(still, vec![1.0; 3]).unwrap_err(),
            DataError::Step(0.0)
        );
    }

    #[test]
    fn runs_lie_between_the_gaps() {
        let gap = |rows| Gap {
            rows,
            why: GapWhy::NotRecorded,
        };
        let s = Series::with_gaps(
            even(20),
            vec![0.0; 20],
            vec![gap(0..2), gap(5..5), gap(9..12)],
        )
        .unwrap();
        let runs = |rows| s.runs(rows).collect::<Vec<_>>();
        assert_eq!(runs(0..20), [2..5, 5..9, 12..20]);
        assert_eq!(runs(3..10), [3..5, 5..9]);
        assert_eq!(runs(10..11), Vec::<Range<usize>>::new());
        assert_eq!(s.gap_at(10).unwrap().rows, 9..12);
        assert!(s.gap_at(5).is_none(), "an empty gap holds no row");
    }

    #[test]
    fn residuals_and_pulls_follow_the_fit() {
        let measured = Series::new(even(2), vec![9.0, 16.0]).unwrap();
        let fit = Series::new(even(2), vec![6.0, 20.0]).unwrap();
        let left = measured.less(&fit).unwrap();
        assert_eq!([left.point(0)[1], left.point(1)[1]], [3.0, -4.0]);
        let pulls = measured
            .measured(Error::Count)
            .unwrap()
            .pulls(&fit)
            .unwrap();
        assert_eq!([pulls.point(0)[1], pulls.point(1)[1]], [1.0, -1.0]);
    }
}
