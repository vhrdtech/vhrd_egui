//! Why there is no chart.

use std::fmt;

use ve_chart::DataError;

/// Why the data do not allow a chart or a reading.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ProtocolError {
    /// A number that is not finite.
    NotFinite {
        /// Of what.
        what: &'static str,
        /// Which one.
        at: usize,
    },
    /// Something that ends before it starts, or starts before the one before it does.
    Order {
        /// What.
        what: &'static str,
        /// Which one.
        at: usize,
    },
    /// Something that names a partner, an owner or an earlier message that is not there.
    Unknown {
        /// What.
        what: &'static str,
        /// Which one.
        at: usize,
    },
    /// Too little of something.
    TooFew {
        /// Of what.
        what: &'static str,
        /// How many there are.
        got: usize,
        /// How many it takes.
        want: usize,
    },
    /// Too much of something.
    TooMany {
        /// Of what.
        what: &'static str,
        /// How many there are.
        got: usize,
        /// The most that is drawn.
        max: usize,
    },
    /// A setting outside of what makes sense.
    Setting(&'static str),
    /// The core refuses the data.
    Data(DataError),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite { what, at } => write!(f, "{what} {at} has a time that is no number"),
            Self::Order { what, at } => write!(f, "{what} {at} is not in the order of time"),
            Self::Unknown { what, at } => {
                write!(f, "{what} {at} names something that is not there")
            }
            Self::TooFew { what, got, want } => write!(f, "{got} {what}, at least {want} needed"),
            Self::TooMany { what, got, max } => write!(f, "{got} {what}, at most {max} are drawn"),
            Self::Setting(what) => write!(f, "{what}"),
            Self::Data(_) => write!(f, "the numbers do not make a chart"),
        }
    }
}

impl std::error::Error for ProtocolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DataError> for ProtocolError {
    fn from(e: DataError) -> Self {
        Self::Data(e)
    }
}

/// Whether there are from `want` to `max` of `what`.
pub(super) fn count(
    what: &'static str,
    got: usize,
    [want, max]: [usize; 2],
) -> Result<(), ProtocolError> {
    if got < want {
        return Err(ProtocolError::TooFew { what, got, want });
    }
    if got > max {
        return Err(ProtocolError::TooMany { what, got, max });
    }
    Ok(())
}

/// Whether the stretches of `what` are finite, end no earlier than they start, and start in order.
pub(super) fn stretches(
    what: &'static str,
    all: impl Iterator<Item = [f64; 2]>,
) -> Result<(), ProtocolError> {
    let mut last = f64::NEG_INFINITY;
    for (at, [start, end]) in all.enumerate() {
        if !start.is_finite() || !end.is_finite() {
            return Err(ProtocolError::NotFinite { what, at });
        }
        if end < start || start < last {
            return Err(ProtocolError::Order { what, at });
        }
        last = start;
    }
    Ok(())
}
