//! The errors of reading and parsing what procfs and cgroupfs say.

use std::io::Read as _;
use std::path::{Path, PathBuf};

/// A field procfs or cgroupfs gave that did not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The text ends before the field.
    Missing(&'static str),
    /// The field is not a number.
    Number {
        /// The field's name.
        field: &'static str,
        /// What the number parser said.
        source: std::num::ParseIntError,
    },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(field) => write!(f, "no {field} field"),
            Self::Number { field, source } => write!(f, "{field} is not a number: {source}"),
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Missing(_) => None,
            Self::Number { source, .. } => Some(source),
        }
    }
}

/// Parse a decimal field.
pub(crate) fn number(field: &'static str, text: Option<&str>) -> Result<u64, ParseError> {
    text.ok_or(ParseError::Missing(field))?
        .parse()
        .map_err(|source| ParseError::Number { field, source })
}

/// A file of procfs or cgroupfs that could not be read or did not parse.
#[derive(Debug)]
pub enum ReadError {
    /// Opening or reading it failed: no such process, no procfs (not Linux), no permission.
    Io {
        /// The file.
        path: PathBuf,
        /// What the OS said.
        source: std::io::Error,
    },
    /// It is longer than this crate reads of it.
    TooLarge {
        /// The file.
        path: PathBuf,
        /// The most read of it.
        max_bytes: u64,
    },
    /// Its text did not parse.
    Parse {
        /// The file.
        path: PathBuf,
        /// What did not parse.
        source: ParseError,
    },
}

impl ReadError {
    /// The OS error behind it, if it is one.
    pub fn io(&self) -> Option<&std::io::Error> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::TooLarge { .. } | Self::Parse { .. } => None,
        }
    }

    pub(crate) fn parse(path: &Path, source: ParseError) -> Self {
        Self::Parse {
            path: path.to_owned(),
            source,
        }
    }
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::TooLarge { path, max_bytes } => {
                write!(f, "{}: longer than {max_bytes} bytes", path.display())
            }
            Self::Parse { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::TooLarge { .. } => None,
            Self::Parse { source, .. } => Some(source),
        }
    }
}

/// Read a whole text file of at most `max_bytes`.
pub(crate) fn read_text(path: &Path, max_bytes: u64) -> Result<String, ReadError> {
    let io = |source| ReadError::Io {
        path: path.to_owned(),
        source,
    };
    let file = std::fs::File::open(path).map_err(io)?;
    let mut text = String::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_string(&mut text)
        .map_err(io)?;
    if text.len() as u64 > max_bytes {
        return Err(ReadError::TooLarge {
            path: path.to_owned(),
            max_bytes,
        });
    }
    Ok(text)
}
