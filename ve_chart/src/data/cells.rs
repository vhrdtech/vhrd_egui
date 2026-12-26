//! Values over a plane in columns and rows: heat maps, densities, maps over two settings.

use std::sync::Arc;

use super::{Column, DataError, Extent, check_edges};
use crate::chart::Axis;
use crate::layout::range::heat_span;
use crate::scale::{Placed, Span};

/// A grid of values between edges, and the colours they have.
///
/// It keeps the colours in smaller copies too, each cell the strongest of four, so that a frame reads about as many
/// cells as it has pixels and a rare high one is never lost.
#[derive(Clone, Debug)]
pub struct Cells(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    /// Row by row from the lowest y.
    values: Vec<f64>,
    extent: Extent,
    heat: Axis,
    span: Span,
    /// The grid as it is, then each of half the size of the one before.
    sizes: Vec<Grid>,
}

impl PartialEq for Cells {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (&*self.0, &*other.0);
        Arc::ptr_eq(&self.0, &other.0)
            || (a.values == b.values && a.heat == b.heat && a.sizes == b.sizes)
    }
}

/// One size of the grid, as strengths of a colour from 1 to 255; 0 for a cell without one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grid {
    pub(crate) x: Column,
    pub(crate) y: Column,
    strengths: Vec<u8>,
}

impl Grid {
    pub(crate) fn columns(&self) -> usize {
        self.x.len() - 1
    }

    pub(crate) fn rows(&self) -> usize {
        self.y.len() - 1
    }

    pub(crate) fn strength(&self, column: usize, row: usize) -> u8 {
        self.row(row).get(column).copied().unwrap_or(0)
    }

    /// The strengths of a row; empty past the last.
    pub(crate) fn row(&self, row: usize) -> &[u8] {
        let columns = self.columns();
        self.strengths
            .get(row * columns..(row + 1) * columns)
            .unwrap_or_default()
    }

    /// The grid of half the size.
    fn half(&self) -> Self {
        let mut strengths =
            Vec::with_capacity(self.columns().div_ceil(2) * self.rows().div_ceil(2));
        for row in 0..self.rows().div_ceil(2) {
            let (a, b) = (self.row(row * 2), self.row(row * 2 + 1));
            let most = |part: &[u8]| part.iter().copied().max().unwrap_or(0);
            // the last row of an odd grid has none over it
            let over = b.chunks(2).map(most).chain(std::iter::repeat(0));
            strengths.extend(
                a.chunks(2)
                    .zip(over)
                    .map(|(under, over)| most(under).max(over)),
            );
        }
        Self {
            x: every_second(&self.x),
            y: every_second(&self.y),
            strengths,
        }
    }
}

/// Every second edge, and the last.
fn every_second(edges: &Column) -> Column {
    let last = edges.len() - 1;
    (0..=last.div_ceil(2))
        .map(|i| edges.at((i * 2).min(last)))
        .collect()
}

impl Cells {
    /// The `values` row by row, from the lowest y, between the edges `x` and `y`, which rise. One that is not finite is
    /// missing.
    ///
    /// `heat` says what the values are, and its range which have the faintest and the strongest colour. A density is
    /// mostly on [`Scale::Log`](crate::Scale::Log), where a count of 0 has no colour.
    pub fn new(
        x: impl Into<Column>,
        y: impl Into<Column>,
        values: Vec<f64>,
        heat: Axis,
    ) -> Result<Self, DataError> {
        let (x, y) = (x.into(), y.into());
        check_edges(&x)?;
        check_edges(&y)?;
        let want = x
            .len()
            .saturating_sub(1)
            .checked_mul(y.len().saturating_sub(1));
        if want != Some(values.len()) || values.is_empty() {
            return Err(DataError::Lengths {
                want: want.unwrap_or(usize::MAX),
                got: values.len(),
            });
        }
        let (extent, span, strengths) = strengths(&values, &heat)?;
        let mut sizes = vec![Grid { x, y, strengths }];
        while let Some(last) = sizes.last()
            && last.columns() * last.rows() > 1
        {
            let next = last.half();
            sizes.push(next);
        }
        Ok(Self(Arc::new(Inner {
            values,
            extent,
            heat,
            span,
            sizes,
        })))
    }

    /// What its values are, and which of them have the faintest and the strongest colour.
    pub fn heat(&self) -> (&Axis, Span) {
        (&self.0.heat, self.0.span)
    }

    /// How many columns and rows it has.
    pub fn size(&self) -> [usize; 2] {
        [self.full().columns(), self.full().rows()]
    }

    /// The value of a cell, rows from the lowest y; NaN for a missing one.
    pub fn value(&self, column: usize, row: usize) -> f64 {
        let columns = self.full().columns();
        let is_in = column < columns;
        is_in
            .then(|| self.0.values.get(row * columns + column).copied())
            .flatten()
            .unwrap_or(f64::NAN)
    }

    /// The edges across and up.
    pub fn edges(&self) -> [&Column; 2] {
        [&self.full().x, &self.full().y]
    }

    /// What its values reach.
    pub fn extent(&self) -> Extent {
        self.0.extent
    }

    pub(crate) fn full(&self) -> &Grid {
        &self.0.sizes[0]
    }

    /// The grid as it is, then each of half the size of the one before.
    pub(crate) fn sizes(&self) -> &[Grid] {
        &self.0.sizes
    }
}

/// What `values` reach, which of them `heat` gives the faintest and the strongest colour, and the strength of each.
pub(super) fn strengths(values: &[f64], heat: &Axis) -> Result<(Extent, Span, Vec<u8>), DataError> {
    let mut extent = Extent::default();
    values.iter().for_each(|v| extent.add(*v));
    let span = heat_span(heat, extent).ok_or(DataError::Colours)?;
    let ends = if heat.reversed {
        [255.0, 1.0]
    } else {
        [1.0, 255.0]
    };
    let place = Placed::new(heat.scale, span, ends).ok_or(DataError::Colours)?;
    let strengths = values.iter().map(|v| strength_of(&place, *v)).collect();
    Ok((extent, span, strengths))
}

/// The strength of the colour of `value`; 0 for one that has no place, as a count of 0 on a log scale, or is missing.
fn strength_of(place: &Placed, value: f64) -> u8 {
    let [a, b] = place.ends();
    // beyond the ends a colour stays that of the end
    place
        .px(value)
        .map_or(0, |v| v.clamp(a.min(b), a.max(b)).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_copy_keeps_the_rare_high_cell() {
        let mut values = vec![0.0; 15];
        values[13] = 9.0;
        values[0] = f64::NAN;
        let even = |len| Column::Even {
            start: 0.0,
            step: 1.0,
            len,
        };
        let cells = Cells::new(even(6), even(4), values, Axis::default()).unwrap();
        assert_eq!(
            [cells.full().strength(0, 0), cells.full().strength(1, 0)],
            [0, 1]
        );
        for grid in cells.sizes() {
            let all = (0..grid.rows()).flat_map(|r| grid.row(r));
            assert_eq!(all.max(), Some(&255));
            assert_eq!(
                [grid.x.at(grid.columns()), grid.y.at(grid.rows())],
                [5.0, 3.0]
            );
        }
        assert_eq!(
            cells.sizes()[1].strength(0, 0),
            1,
            "a missing cell hides no neighbour"
        );
        assert!(Cells::new(even(3), even(3), vec![0.0; 3], Axis::default()).is_err());
        let log = Axis::default().scale(crate::Scale::Log);
        let cells = Cells::new(even(3), even(2), vec![0.0, 5.0], log).unwrap();
        assert_eq!(
            cells.full().row(0)[0],
            0,
            "a count of 0 has no colour on a log scale"
        );
    }
}
