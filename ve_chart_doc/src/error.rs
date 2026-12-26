//! Why a document gives no chart: which field, and what is wrong with it.

use std::fmt;

use ve_chart::{ChartError, DataError};
use ve_chart_kinds::analog::AnalogError;
use ve_chart_kinds::protocol::ProtocolError;
use ve_chart_kinds::radio::network::NetworkError;
use ve_chart_kinds::radio::touchstone::TouchstoneError;
use ve_chart_kinds::radio::{
    ConstellationError, MaskError, SmithError, SweepError, WaterfallError,
};
use ve_chart_kinds::science::InputError;
use ve_chart_kinds::timing::TimingError;

/// The field of a document that is wrong, and why.
#[derive(Debug)]
#[non_exhaustive]
pub struct DocError {
    /// The field, as `input.curves[2].y`; empty for the document as a whole. Entries count from 0.
    pub field: String,
    /// What is wrong with it.
    pub why: Why,
}

/// What is wrong with a field.
#[derive(Debug)]
#[non_exhaustive]
pub enum Why {
    /// The document is no JSON, with the line and column.
    Json(serde_json::Error),
    /// It takes more than a limit of [`limits`](crate::limits).
    TooMuch {
        /// Of what.
        what: &'static str,
        /// The limit.
        most: usize,
    },
    /// The document is of a newer version than this program reads.
    Version(f64),
    /// A name that nobody knows here.
    Unknown {
        /// The name, cut where it is long.
        got: String,
        /// The names there are.
        known: Vec<String>,
    },
    /// A field that has to be there.
    Missing {
        /// The columns of the table of the document, one of which could have given it.
        columns: Vec<String>,
    },
    /// Another type of value.
    Type {
        /// What belongs there.
        want: &'static str,
        /// What is there.
        got: &'static str,
    },
    /// A value that cannot be.
    Value(&'static str),
    /// Columns that belong together differ in length.
    Lengths {
        /// How long it has to be.
        want: usize,
        /// How long it is.
        got: usize,
    },
    /// A unit that cannot be turned into the one of the field.
    Unit {
        /// The unit given.
        got: String,
        /// That of the field.
        want: String,
    },
    /// A cell of a table that is no number.
    Cell {
        /// Its line in the file, from 1.
        line: usize,
        /// Its text, cut where it is long.
        text: String,
    },
    /// A file that cannot be had.
    File(FileError),
    /// The numbers do not make a chart of this kind.
    Kind(KindError),
}

/// Why a file that a document names cannot be had, in the words of whoever looked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileError(pub String);

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FileError {}

/// Why numbers make no chart of a kind.
#[derive(Debug)]
#[non_exhaustive]
pub enum KindError {
    /// Loops and steps.
    Analog(AnalogError),
    /// Edges, eyes and bathtubs.
    Timing(TimingError),
    /// The sciences.
    Input(InputError),
    /// Messages and buses.
    Protocol(ProtocolError),
    /// Radio.
    Radio(RadioError),
    /// Points that do not fit together.
    Data(DataError),
    /// The chart cannot be laid out.
    Chart(ChartError),
}

/// Why numbers make no chart of radio.
#[derive(Debug)]
#[non_exhaustive]
pub enum RadioError {
    /// A Smith chart.
    Smith(SmithError),
    /// S-parameters.
    Sweep(SweepError),
    /// A constellation.
    Constellation(ConstellationError),
    /// A spectral mask.
    Mask(MaskError),
    /// A network.
    Network(NetworkError),
    /// A Touchstone file.
    Touchstone(TouchstoneError),
    /// A waterfall.
    Waterfall(WaterfallError),
}

macro_rules! wrapped {
    ($of:ident { $($name:ident($error:ty)),+ $(,)? }) => {
        impl fmt::Display for $of {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self { $(Self::$name(e) => write!(f, "{e}"),)+ }
            }
        }

        impl std::error::Error for $of {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                match self { $(Self::$name(e) => Some(e),)+ }
            }
        }

        $(impl From<$error> for $of {
            fn from(error: $error) -> Self {
                Self::$name(error)
            }
        })+
    };
}

wrapped! {
    KindError {
        Analog(AnalogError),
        Timing(TimingError),
        Input(InputError),
        Protocol(ProtocolError),
        Radio(RadioError),
        Data(DataError),
        Chart(ChartError),
    }
}

wrapped! {
    RadioError {
        Smith(SmithError),
        Sweep(SweepError),
        Constellation(ConstellationError),
        Mask(MaskError),
        Network(NetworkError),
        Touchstone(TouchstoneError),
        Waterfall(WaterfallError),
    }
}

impl DocError {
    pub(crate) fn new(field: impl Into<String>, why: Why) -> Self {
        Self {
            field: field.into(),
            why,
        }
    }
}

impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.field.is_empty() {
            write!(f, "{}", self.why)
        } else {
            write!(f, "{}: {}", self.field, self.why)
        }
    }
}

impl std::error::Error for DocError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.why {
            Why::Json(e) => Some(e),
            Why::File(e) => Some(e),
            Why::Kind(e) => Some(e),
            _ => None,
        }
    }
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "no JSON: {e}"),
            Self::TooMuch { what, most } => write!(f, "too much: at most {most} {what}"),
            Self::Version(v) => write!(
                f,
                "version {v} is not read here, only version {}",
                crate::limits::VERSION
            ),
            Self::Unknown { got, known } => {
                write!(f, "`{got}` is not known; there is {}", known.join(", "))
            }
            Self::Missing { columns } if columns.is_empty() => write!(f, "missing"),
            Self::Missing { columns } => write!(
                f,
                "missing, and no column of the data has this name; they are {}",
                columns.join(", ")
            ),
            Self::Type { want, got } => write!(f, "{want} belongs here, not {got}"),
            Self::Value(what) => f.write_str(what),
            Self::Lengths { want, got } => write!(f, "{got} values where {want} belong"),
            Self::Unit { got, want } if want.is_empty() => {
                write!(f, "a plain number belongs here, not one in `{got}`")
            }
            Self::Unit { got, want } => write!(f, "`{got}` cannot be turned into {want}"),
            Self::Cell { line, text } => write!(f, "`{text}` in line {line} is no number"),
            Self::File(e) => write!(f, "{e}"),
            Self::Kind(e) => write!(f, "{e}"),
        }
    }
}

/// `text` as an error shows it: short, without control characters.
pub(crate) fn shown(text: &str) -> String {
    const CHARS: usize = 40;
    let mut out: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(CHARS)
        .collect();
    if text.chars().nth(CHARS).is_some() {
        out.push('…');
    }
    out
}
