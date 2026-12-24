//! The reader: a report from a stranger.
//!
//! It walks the entries from the front of the file and never looks at the zip's directory at the end, so an entry can
//! neither hide nor overlap another. Each name must be the one this place in the file has; none is used as a path.
//! Sizes are counted from the bytes that come out, never taken from the file.

use std::io::{self, Read};
use std::{error, fmt, str};

use shrink_wrap::{DeserializeShrinkWrap, RefVec};
use zip::CompressionMethod;
use zip::read::{ZipFile, read_zipfile_from_stream};
use zip::result::ZipError;

use crate::limits::{MANIFEST_BYTES_MAX, PARTS_MAX, UNPACKED_BYTES_MAX, ZIPPED_BYTES_MAX};
use crate::wire::{Entry, Fields, Head, Lines, MANIFEST, Manifest, PartHead, REPORT, Shape};
use crate::{
    App, Body, FORMAT_VERSION, Field, LimitError, Part, PartError, Report, UtcSeconds, check,
    visible_line, visible_text,
};

/// Why a file is not shown as a report.
#[derive(Debug)]
pub enum ReadError {
    /// The file could not be read.
    File(io::Error),
    /// The file is over [`ZIPPED_BYTES_MAX`].
    Zipped,
    /// All entries together are over [`UNPACKED_BYTES_MAX`].
    Unpacked,
    /// One entry is over its own limit.
    Entry {
        /// The name it must have.
        name: String,
    },
    /// The report is of a newer format; none of it is shown.
    Newer {
        /// Its format version.
        format: u16,
    },
    /// The first entry is not `manifest.ww`.
    NoManifest,
    /// There is a second `manifest.ww`.
    SecondManifest,
    /// Another entry than the one that belongs at its place: missing, left over, encrypted, or packed in another way.
    Unexpected {
        /// The name that belongs there; `None` after the last one.
        expected: Option<String>,
    },
    /// The file is not a zip, or a broken one.
    Zip(ZipError),
    /// An entry does not unpack, or its checksum is wrong.
    Unpack(io::Error),
    /// The manifest or a part's rows cannot be decoded.
    Decode(shrink_wrap::Error),
    /// Something is over its limit.
    Limit(LimitError),
}

/// Reads the report in `zip`.
///
/// Its control characters are made visible as [`visible_text`] and [`visible_line`] do; the bytes of
/// [`Body::Png`] and [`Body::Own`] are as they came. A picture's size is checked, its pixels are not decoded:
/// a broken one fails in [`png::rgba`](crate::png::rgba) and the rest of the report can still be read.
pub fn read(zip: &[u8]) -> Result<Report, ReadError> {
    if zip.len() > ZIPPED_BYTES_MAX {
        return Err(ReadError::Zipped);
    }
    let mut entries = Entries {
        zip,
        unpacked_left: UNPACKED_BYTES_MAX,
    };
    let bytes = entries.next(MANIFEST, MANIFEST_BYTES_MAX)?;
    let head = Head::from_ww_bytes(&bytes).map_err(ReadError::Decode)?;
    if head.format > FORMAT_VERSION {
        return Err(ReadError::Newer {
            format: head.format,
        });
    }
    let manifest = Manifest::from_ww_bytes(&bytes).map_err(ReadError::Decode)?;
    let count = manifest.parts.len();
    if count > PARTS_MAX {
        return Err(ReadError::Limit(LimitError::Parts { count }));
    }
    entries.next(REPORT, UNPACKED_BYTES_MAX)?;
    let mut parts = Vec::with_capacity(count);
    for (index, part) in manifest.parts.iter().enumerate() {
        let part = part.map_err(ReadError::Decode)?;
        parts.push(Part {
            id: part.id.to_owned(),
            title: part.title.to_owned(),
            kind: part.kind.into(),
            on: true,
            body: entries.body(index, &part)?,
        });
    }
    entries.end()?;
    let mut report = Report {
        app: App {
            id: manifest.app_id.to_owned(),
            version: manifest.app_version.to_owned(),
            commit: manifest.app_commit.to_owned(),
        },
        time: UtcSeconds(manifest.time),
        parts,
    };
    check::report(&report).map_err(ReadError::Limit)?;
    show_hidden(&mut report);
    Ok(report)
}

/// The entries not read yet, and how much they may still unpack to.
struct Entries<'z> {
    zip: &'z [u8],
    unpacked_left: usize,
}

impl Entries<'_> {
    /// The bytes of the next entry, which must be called `name` and unpack to at most `bytes_max`.
    fn next(&mut self, name: &str, bytes_max: usize) -> Result<Vec<u8>, ReadError> {
        let unexpected = || ReadError::Unexpected {
            expected: Some(name.to_owned()),
        };
        let Some(entry) = read_zipfile_from_stream(&mut self.zip).map_err(ReadError::Zip)? else {
            return Err(if name == MANIFEST {
                ReadError::NoManifest
            } else {
                unexpected()
            });
        };
        if entry.name_raw() != name.as_bytes() {
            return Err(match (name, entry.name_raw()) {
                (MANIFEST, _) => ReadError::NoManifest,
                (_, other) if other == MANIFEST.as_bytes() => ReadError::SecondManifest,
                _ => unexpected(),
            });
        }
        let known = matches!(
            entry.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        );
        if entry.encrypted() || !known {
            return Err(unexpected());
        }
        let bytes = unpacked(entry, bytes_max.min(self.unpacked_left))?;
        if bytes.len() > self.unpacked_left {
            return Err(ReadError::Unpacked);
        }
        if bytes.len() > bytes_max {
            return Err(ReadError::Entry {
                name: name.to_owned(),
            });
        }
        self.unpacked_left -= bytes.len();
        Ok(bytes)
    }

    /// The body of `part`, the one at `index`.
    fn body(&mut self, index: usize, part: &PartHead<'_>) -> Result<Body, ReadError> {
        let refused = |source| ReadError::Limit(check::refused(part.id, source));
        let mut entry = |entry: Entry| self.next(&entry.name(index), entry.bytes_max);
        Ok(match part.shape {
            Shape::Text => Body::Text(text(entry(Entry::TEXT)?).map_err(refused)?),
            Shape::Lines => {
                let bytes = entry(Entry::ROWS)?;
                let Lines { lines } = Lines::from_ww_bytes(&bytes).map_err(ReadError::Decode)?;
                check::rows(lines.len()).map_err(refused)?;
                Body::Lines(rows(&lines, str::to_owned)?)
            }
            Shape::Fields => {
                let bytes = entry(Entry::ROWS)?;
                let Fields { fields } = Fields::from_ww_bytes(&bytes).map_err(ReadError::Decode)?;
                check::rows(fields.len()).map_err(refused)?;
                Body::Fields(rows(&fields, |field| Field {
                    name: field.name.to_owned(),
                    value: field.value.to_owned(),
                })?)
            }
            Shape::Png => Body::Png(entry(Entry::PNG)?),
            Shape::Own => Body::Own {
                bytes: entry(Entry::OWN)?,
                text: text(entry(Entry::TEXT)?).map_err(refused)?,
            },
        })
    }

    /// Nothing but the zip's directory may follow.
    fn end(&mut self) -> Result<(), ReadError> {
        match read_zipfile_from_stream(&mut self.zip).map_err(ReadError::Zip)? {
            None => Ok(()),
            Some(entry) if entry.name_raw() == MANIFEST.as_bytes() => {
                Err(ReadError::SecondManifest)
            }
            Some(_) => Err(ReadError::Unexpected { expected: None }),
        }
    }
}

/// What `entry` unpacks to, cut one byte past `bytes_max`. The entry's checksum is checked at its end.
fn unpacked(entry: ZipFile<'_, &[u8]>, bytes_max: usize) -> Result<Vec<u8>, ReadError> {
    let mut bytes = Vec::new();
    let take = u64::try_from(bytes_max)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    entry
        .take(take)
        .read_to_end(&mut bytes)
        .map_err(ReadError::Unpack)?;
    Ok(bytes)
}

fn text(bytes: Vec<u8>) -> Result<String, PartError> {
    String::from_utf8(bytes).map_err(|e| PartError::Utf8(e.utf8_error()))
}

/// Every row of `wire`, whose count is checked.
fn rows<'i, W, R>(wire: &RefVec<'i, W>, row: impl Fn(W) -> R) -> Result<Vec<R>, ReadError>
where
    W: DeserializeShrinkWrap<'i> + Clone,
{
    wire.iter()
        .map(|one| one.map(&row).map_err(ReadError::Decode))
        .collect()
}

/// Makes the hidden characters of everything a window shows visible.
fn show_hidden(report: &mut Report) {
    let line = |text: &mut String| *text = visible_line(text).into_owned();
    let block = |text: &mut String| *text = visible_text(text).into_owned();
    line(&mut report.app.version);
    line(&mut report.app.commit);
    for part in &mut report.parts {
        line(&mut part.title);
        match &mut part.body {
            Body::Text(text) | Body::Own { text, .. } => block(text),
            Body::Lines(lines) => lines.iter_mut().for_each(block),
            Body::Fields(fields) => {
                for field in fields {
                    line(&mut field.name);
                    block(&mut field.value);
                }
            }
            Body::Png(_) => {}
        }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(e) => write!(f, "the file could not be read: {e}"),
            Self::Zipped => write!(f, "the file is larger than {ZIPPED_BYTES_MAX} bytes"),
            Self::Unpacked => write!(
                f,
                "the file unpacks to more than {UNPACKED_BYTES_MAX} bytes"
            ),
            Self::Entry { name } => write!(f, "{name} is larger than allowed"),
            Self::Newer { format } => write!(
                f,
                "the report has format {format}, this version reads up to {FORMAT_VERSION}"
            ),
            Self::NoManifest => write!(f, "not a report: its first entry is not {MANIFEST}"),
            Self::SecondManifest => write!(f, "the file has more than one {MANIFEST}"),
            Self::Unexpected {
                expected: Some(name),
            } => {
                write!(f, "{name} is missing, or packed in an unknown way")
            }
            Self::Unexpected { expected: None } => {
                f.write_str("the file has more entries than its manifest names")
            }
            Self::Zip(e) => write!(f, "not a readable zip: {e}"),
            Self::Unpack(e) => write!(f, "the file is damaged: {e}"),
            Self::Decode(e) => write!(f, "the report cannot be decoded: {e}"),
            Self::Limit(e) => write!(f, "{e}"),
        }
    }
}

impl error::Error for ReadError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::File(e) | Self::Unpack(e) => Some(e),
            Self::Zip(e) => Some(e),
            Self::Decode(e) => Some(e),
            Self::Limit(e) => Some(e),
            Self::Zipped
            | Self::Unpacked
            | Self::Entry { .. }
            | Self::Newer { .. }
            | Self::NoManifest
            | Self::SecondManifest
            | Self::Unexpected { .. } => None,
        }
    }
}
