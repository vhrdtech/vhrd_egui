//! Why a reading cannot be made.

use std::fmt;

use ve_chart::DataError;

/// Why the data do not allow a reading.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TimingError {
    /// A value that must be a number is none.
    NotFinite {
        /// Which one.
        at: usize,
    },
    /// An edge that is not later than the one before.
    Order {
        /// Which edge.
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
    /// An edge that fits no place of the clock.
    OffGrid {
        /// Which edge.
        at: usize,
        /// How many periods it comes after the one before.
        periods: f64,
    },
    /// A setting outside of what makes sense.
    Setting(&'static str),
    /// The times have too few digits for the period, or too few different values.
    Resolution,
    /// Too few samples for the shape of a bit.
    Coarse {
        /// How many samples a bit has.
        samples: f64,
    },
    /// The samples do not lie about two levels.
    OneLevel,
    /// The ends of the distribution are not those of random jitter, so nothing beyond the counted part can be told.
    NotRandom,
    /// The numbers do not make a chart.
    Data(DataError),
}

impl fmt::Display for TimingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite { at } => write!(f, "value {at} is not a number"),
            Self::Order { at } => write!(f, "edge {at} is not later than the one before"),
            Self::TooFew { what, got, want } => write!(f, "{got} {what}, at least {want} needed"),
            Self::OffGrid { at, periods } => write!(
                f,
                "edge {at} comes {periods:.2} periods after the one before, which is no whole number"
            ),
            Self::Setting(what) => write!(f, "{what}"),
            Self::Resolution => write!(f, "the times have too few digits for the jitter"),
            Self::Coarse { samples } => {
                write!(f, "{samples:.1} samples a bit do not show its shape")
            }
            Self::OneLevel => write!(f, "the samples do not lie about two levels"),
            Self::NotRandom => write!(
                f,
                "not extrapolated: the ends of the distribution do not fall off as random jitter does"
            ),
            Self::Data(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for TimingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DataError> for TimingError {
    fn from(e: DataError) -> Self {
        Self::Data(e)
    }
}
