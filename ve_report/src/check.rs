//! The limits of a report's values, checked in one place for the writer and the reader.

use std::collections::HashSet;
use std::{error, fmt, str};

use crate::limits::{
    ID_BYTES_MAX, OWN_BYTES_MAX, PARTS_MAX, ROWS_MAX, TEXT_BYTES_MAX, TITLE_BYTES_MAX,
    VERSION_BYTES_MAX,
};
use crate::png::{self, PngError};
use crate::{App, Body, Part, Report, UtcSeconds, visible_line};

/// What of a report is over a limit or not allowed.
#[derive(Debug)]
pub enum LimitError {
    /// The app's id is empty, too long, or has a letter that is not allowed.
    AppId,
    /// The app's version or commit is longer than [`VERSION_BYTES_MAX`].
    AppVersion,
    /// The time is past [`UtcSeconds::MAX`].
    Time,
    /// More than [`PARTS_MAX`] parts.
    Parts {
        /// How many.
        count: usize,
    },
    /// A part is refused.
    Part {
        /// The part's id, safe to show.
        id: String,
        /// Why.
        source: PartError,
    },
}

/// Why a part is refused.
#[derive(Debug)]
pub enum PartError {
    /// The id is empty, too long, or has a letter that is not allowed.
    Id,
    /// Another part has the id.
    SameId,
    /// The title is longer than [`TITLE_BYTES_MAX`].
    Title {
        /// Its bytes.
        bytes: usize,
    },
    /// The text is longer than [`TEXT_BYTES_MAX`].
    Text {
        /// Its bytes.
        bytes: usize,
    },
    /// More than [`ROWS_MAX`] lines or fields.
    Rows {
        /// How many.
        count: usize,
    },
    /// The app's own type is longer than [`OWN_BYTES_MAX`].
    Own {
        /// Its bytes.
        bytes: usize,
    },
    /// The picture is refused.
    Png(PngError),
    /// The text is not UTF-8. Only in a report that is read.
    Utf8(str::Utf8Error),
}

/// Checks everything of `report` but the parts that are off.
pub(crate) fn report(report: &Report) -> Result<(), LimitError> {
    app(&report.app)?;
    if report.time > UtcSeconds::MAX {
        return Err(LimitError::Time);
    }
    let count = report.parts.iter().filter(|part| part.on).count();
    if count > PARTS_MAX {
        return Err(LimitError::Parts { count });
    }
    let mut seen = HashSet::new();
    for one in report.parts.iter().filter(|part| part.on) {
        let checked = if seen.insert(one.id.as_str()) {
            part(one)
        } else {
            Err(PartError::SameId)
        };
        checked.map_err(|source| refused(&one.id, source))?;
    }
    Ok(())
}

/// The refusal of the part `id`, which itself may be what is wrong.
pub(crate) fn refused(id: &str, source: PartError) -> LimitError {
    let short: String = id.chars().take(ID_BYTES_MAX).collect();
    LimitError::Part {
        id: visible_line(&short).into_owned(),
        source,
    }
}

fn app(app: &App) -> Result<(), LimitError> {
    if !id_allowed(&app.id) {
        return Err(LimitError::AppId);
    }
    if app.version.len() > VERSION_BYTES_MAX || app.commit.len() > VERSION_BYTES_MAX {
        return Err(LimitError::AppVersion);
    }
    Ok(())
}

fn part(part: &Part) -> Result<(), PartError> {
    if !id_allowed(&part.id) {
        return Err(PartError::Id);
    }
    if part.title.len() > TITLE_BYTES_MAX {
        return Err(PartError::Title {
            bytes: part.title.len(),
        });
    }
    match &part.body {
        Body::Text(_) => {}
        Body::Lines(lines) => rows(lines.len())?,
        Body::Fields(fields) => rows(fields.len())?,
        Body::Png(bytes) => {
            png::size(bytes).map_err(PartError::Png)?;
        }
        Body::Own { bytes, .. } => {
            if bytes.len() > OWN_BYTES_MAX {
                return Err(PartError::Own { bytes: bytes.len() });
            }
        }
    }
    let bytes = part.body.text_bytes();
    if bytes > TEXT_BYTES_MAX {
        return Err(PartError::Text { bytes });
    }
    Ok(())
}

/// Refuses more than [`ROWS_MAX`] rows; the reader asks before it makes them.
pub(crate) fn rows(count: usize) -> Result<(), PartError> {
    if count > ROWS_MAX {
        return Err(PartError::Rows { count });
    }
    Ok(())
}

/// Whether `id` can be a file name's start on every system: no separators, no spaces, no leading dot or dash.
fn id_allowed(id: &str) -> bool {
    id.len() <= ID_BYTES_MAX
        && id.starts_with(|first: char| first.is_ascii_lowercase() || first.is_ascii_digit())
        && id
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.'))
}

impl fmt::Display for LimitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AppId => write!(
                f,
                "the app's id is not 1 to {ID_BYTES_MAX} of a-z, 0-9, '-', '_' and '.'"
            ),
            Self::AppVersion => write!(
                f,
                "the app's version or commit is longer than {VERSION_BYTES_MAX} bytes"
            ),
            Self::Time => f.write_str("the time is after the year 9999"),
            Self::Parts { count } => write!(f, "{count} parts, at most {PARTS_MAX} are allowed"),
            Self::Part { id, source } => write!(f, "part {id}: {source}"),
        }
    }
}

impl error::Error for LimitError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Part { source, .. } => Some(source),
            Self::AppId | Self::AppVersion | Self::Time | Self::Parts { .. } => None,
        }
    }
}

impl fmt::Display for PartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Id => write!(
                f,
                "its id is not 1 to {ID_BYTES_MAX} of a-z, 0-9, '-', '_' and '.'"
            ),
            Self::SameId => f.write_str("another part has the same id"),
            Self::Title { bytes } => {
                write!(f, "its title has {bytes} bytes, at most {TITLE_BYTES_MAX}")
            }
            Self::Text { bytes } => {
                write!(f, "its text has {bytes} bytes, at most {TEXT_BYTES_MAX}")
            }
            Self::Rows { count } => write!(f, "it has {count} rows, at most {ROWS_MAX}"),
            Self::Own { bytes } => write!(f, "its data has {bytes} bytes, at most {OWN_BYTES_MAX}"),
            Self::Png(e) => write!(f, "{e}"),
            Self::Utf8(e) => write!(f, "its text is not UTF-8: {e}"),
        }
    }
}

impl error::Error for PartError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Png(e) => Some(e),
            Self::Utf8(e) => Some(e),
            Self::Id
            | Self::SameId
            | Self::Title { .. }
            | Self::Text { .. }
            | Self::Rows { .. }
            | Self::Own { .. } => None,
        }
    }
}
