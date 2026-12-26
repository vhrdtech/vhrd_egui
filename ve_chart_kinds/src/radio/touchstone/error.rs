//! Why a file is not read.

use std::fmt;

use super::{FILE_BYTES_MAX, NUMBERS_MAX, PORTS_MAX};

/// A word of a file as an error shows it: at most 32 characters of plain text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word(String);

impl Word {
    pub(super) fn new(word: &str) -> Self {
        const CHARS_MAX: usize = 32;
        let mut short: String = word.chars().take(CHARS_MAX).collect();
        if short.len() < word.len() {
            short.push('…');
        }
        Self(short)
    }
}

impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why a file is not read. Lines count from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TouchstoneError {
    /// It is over [`FILE_BYTES_MAX`].
    TooLong,
    /// Its data have more numbers than [`NUMBERS_MAX`].
    TooManyNumbers,
    /// No port, more than [`PORTS_MAX`], or another count than the name of the file gives.
    Ports {
        /// How many.
        count: usize,
    },
    /// A line outside a comment has bytes that are no plain text.
    NotText {
        /// Which line.
        line: usize,
    },
    /// A keyword that is unknown, there twice, or at a place where it must not be.
    Keyword {
        /// Its line.
        line: usize,
        /// The keyword.
        word: Word,
    },
    /// A word of the option line or after a keyword that has no meaning there.
    Argument {
        /// Its line.
        line: usize,
        /// The word.
        word: Word,
    },
    /// Something that a file must have.
    Missing(&'static str),
    /// A word that is no number, or a number that cannot be.
    Number {
        /// Its line.
        line: usize,
        /// The word.
        word: Word,
    },
    /// A line ends in the middle of a value, or goes on after a matrix.
    Row {
        /// The line.
        line: usize,
    },
    /// A frequency that is not above the one before.
    Order {
        /// Its line.
        line: usize,
    },
    /// Another count of frequencies than the file says.
    Count {
        /// How many it says.
        said: usize,
        /// How many it has.
        got: usize,
    },
    /// Impedances or admittances in parts of a reference that differs from port to port, for which there is no rule.
    Normalised,
}

impl fmt::Display for TouchstoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(f, "the file is over {FILE_BYTES_MAX} bytes"),
            Self::TooManyNumbers => write!(f, "the file has more than {NUMBERS_MAX} numbers"),
            Self::Ports { count } => write!(
                f,
                "{count} ports: none, over {PORTS_MAX}, or not as the name of the file says"
            ),
            Self::NotText { line } => write!(f, "line {line} is no plain text"),
            Self::Keyword { line, word } => {
                write!(
                    f,
                    "line {line}: \"{word}\" is unknown, there twice or out of place"
                )
            }
            Self::Argument { line, word } => {
                write!(f, "line {line}: \"{word}\" has no meaning here")
            }
            Self::Missing(what) => write!(f, "the file has no {what}"),
            Self::Number { line, word } => {
                write!(f, "line {line}: \"{word}\" is no number that fits here")
            }
            Self::Row { line } => write!(
                f,
                "line {line} ends within a matrix's value or goes on after its last one"
            ),
            Self::Order { line } => {
                write!(
                    f,
                    "line {line}: the frequency is not above the one before it"
                )
            }
            Self::Count { said, got } => {
                write!(f, "the file says {said} frequencies and has {got}")
            }
            Self::Normalised => write!(
                f,
                "the values are in parts of a resistance that differs from port to port"
            ),
        }
    }
}

impl std::error::Error for TouchstoneError {}
