//! What the kinds take: measured numbers with a title and a unit, and what can be wrong with them.

use std::fmt;

use ve_chart::{Axis, DataError, Unit};

/// The most values a kind reads. A fit goes over all of them many times.
pub const VALUES_MAX: usize = 1_000_000;

/// Measured numbers: what they count, their unit, the values. One that is not finite is missing.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Quantity {
    /// What they count, without the unit.
    pub title: String,
    /// Their unit.
    pub unit: Unit,
    /// The values.
    pub values: Vec<f64>,
}

impl Quantity {
    /// `values` of `title` in `unit`.
    pub fn new(
        title: impl Into<String>,
        unit: impl Into<Unit>,
        values: impl Into<Vec<f64>>,
    ) -> Self {
        Self {
            title: title.into(),
            unit: unit.into(),
            values: values.into(),
        }
    }

    /// The axis of it.
    pub(crate) fn axis(&self) -> Axis {
        Axis::new(self.title.clone(), self.unit.clone())
    }
}

/// Why a kind cannot take its numbers.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum InputError {
    /// Nothing was given, or nothing finite.
    Empty {
        /// Of what.
        what: &'static str,
    },
    /// Two lists that belong together differ in length.
    Lengths {
        /// Which list.
        what: &'static str,
        /// How long it has to be.
        want: usize,
        /// How long it is.
        got: usize,
    },
    /// More than [`VALUES_MAX`] values.
    TooMany {
        /// How many.
        got: usize,
    },
    /// A value that cannot be, such as a negative count or an error of 0.
    Value {
        /// Of what.
        what: &'static str,
        /// Which one.
        at: usize,
        /// The value.
        value: f64,
    },
    /// The core refuses the data.
    Data(DataError),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty { what } => write!(f, "no {what} given"),
            Self::Lengths { what, want, got } => {
                write!(f, "{got} {what} given where {want} belong")
            }
            Self::TooMany { got } => write!(f, "{got} values given, at most {VALUES_MAX} are read"),
            Self::Value { what, at, value } => write!(f, "{what} {at} cannot be {value}"),
            Self::Data(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for InputError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(error) => Some(error),
            _ => None,
        }
    }
}

impl From<DataError> for InputError {
    fn from(error: DataError) -> Self {
        Self::Data(error)
    }
}

/// Checks that `values` are `want` long.
pub(crate) fn check_length(
    what: &'static str,
    want: usize,
    values: &[f64],
) -> Result<(), InputError> {
    if values.len() == want {
        Ok(())
    } else {
        Err(InputError::Lengths {
            what,
            want,
            got: values.len(),
        })
    }
}

/// Checks that there are some `values`, not too many, and that `is_good` holds for each.
pub(crate) fn check_values(
    what: &'static str,
    values: &[f64],
    is_good: impl Fn(f64) -> bool,
) -> Result<(), InputError> {
    if values.is_empty() {
        return Err(InputError::Empty { what });
    }
    if values.len() > VALUES_MAX {
        return Err(InputError::TooMany { got: values.len() });
    }
    match values.iter().position(|v| !is_good(*v)) {
        Some(at) => Err(InputError::Value {
            what,
            at,
            value: values[at],
        }),
        None => Ok(()),
    }
}

/// Whether `v` is a count: whole and from 0.
pub(crate) fn is_count(v: f64) -> bool {
    v.is_finite() && v >= 0.0 && v == v.floor()
}

/// Whether `v` is finite and above 0.
pub(crate) fn is_positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}
