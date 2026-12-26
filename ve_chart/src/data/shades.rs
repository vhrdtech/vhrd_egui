//! A value for each mark, as its colour.

use std::sync::Arc;

use super::cells::strengths;
use super::{DataError, Extent};
use crate::chart::Axis;
use crate::scale::Span;

/// A value for each point, circle or box of a layer, which gives it its colour.
#[derive(Clone, Debug)]
pub struct Shades(Arc<Inner>);

#[derive(Debug, PartialEq)]
struct Inner {
    values: Vec<f64>,
    heat: Axis,
    extent: Extent,
    span: Span,
    strengths: Vec<u8>,
}

impl PartialEq for Shades {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl Shades {
    /// The `values`, one a mark; one that is not finite has no colour, and its mark is quiet.
    ///
    /// `heat` says what the values are, and its range which have the faintest and the strongest colour. Layers of one
    /// pane that should be compared take the same range.
    pub fn new(values: Vec<f64>, heat: Axis) -> Result<Self, DataError> {
        let (extent, span, strengths) = strengths(&values, &heat)?;
        Ok(Self(Arc::new(Inner {
            values,
            heat,
            extent,
            span,
            strengths,
        })))
    }

    /// What its values are, and which of them have the faintest and the strongest colour.
    pub fn heat(&self) -> (&Axis, Span) {
        (&self.0.heat, self.0.span)
    }

    /// The value of a mark; NaN for one without.
    pub fn value(&self, row: usize) -> f64 {
        self.0.values.get(row).copied().unwrap_or(f64::NAN)
    }

    /// What its values reach.
    pub fn extent(&self) -> Extent {
        self.0.extent
    }

    /// The strength of a mark's colour from 1 to 255; 0 for one without.
    pub(crate) fn strength(&self, row: usize) -> u8 {
        self.0.strengths.get(row).copied().unwrap_or(0)
    }
}
