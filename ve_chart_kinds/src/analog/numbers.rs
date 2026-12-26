//! What the analog kinds share: their error, the check of an axis, and numbers as a person reads them.

use std::fmt;

use ve_chart::{Column, DataError, Unit};

/// Why an analog chart cannot be made.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum AnalogError {
    /// The data do not fit together.
    Data(DataError),
    /// A frequency or a time that is missing, or not above the one before.
    NotRising {
        /// Its row.
        row: usize,
    },
    /// A frequency that is not above 0.
    NotPositive {
        /// Its row.
        row: usize,
    },
    /// A setting out of its range.
    Setting(&'static str),
}

impl fmt::Display for AnalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data(error) => write!(f, "{error}"),
            Self::NotRising { row } => write!(f, "row {row} is not above the row before"),
            Self::NotPositive { row } => write!(f, "the frequency of row {row} is not above 0"),
            Self::Setting(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for AnalogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(error) => Some(error),
            _ => None,
        }
    }
}

impl From<DataError> for AnalogError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}

/// The values of `column`, missing past its end.
pub(super) fn at(column: &Column, row: usize) -> f64 {
    column.get(row).unwrap_or(f64::NAN)
}

/// That `other` is as long as `first`.
pub(super) fn same_length(first: &Column, other: &Column) -> Result<(), DataError> {
    if first.len() == other.len() {
        Ok(())
    } else {
        Err(DataError::Lengths {
            want: first.len(),
            got: other.len(),
        })
    }
}

/// That every value of `column` is finite and above the one before.
pub(super) fn rising(column: &Column) -> Result<(), AnalogError> {
    let mut before = f64::NEG_INFINITY;
    for row in 0..column.len() {
        let value = at(column, row);
        if !(value > before && value.is_finite()) {
            return Err(AnalogError::NotRising { row });
        }
        before = value;
    }
    Ok(())
}

/// `value` with three digits and its unit: `1.23 kHz`.
pub(super) fn short(value: f64, unit: &str) -> String {
    let rounded = format!("{value:.2e}").parse().unwrap_or(value);
    Unit::new(unit).text(rounded)
}

/// `value` with one decimal and its unit: `52.3°`, `−6 dB`.
pub(super) fn tenths(value: f64, unit: &str) -> String {
    let text = Unit::new(unit).text((value * 10.0).round() / 10.0);
    // the one unit that stands right at its number
    text.replace(" °", "°")
}
