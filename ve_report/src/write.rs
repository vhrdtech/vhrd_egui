//! The writer: the parts that are on, as one zip.

use std::io::{Cursor, Write};
use std::{error, fmt};

use shrink_wrap::SerializeShrinkWrapOwned;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::limits::{UNPACKED_BYTES_MAX, ZIPPED_BYTES_MAX};
use crate::wire::{
    Entry, FieldsOwned, LinesOwned, MANIFEST, ManifestOwned, PartHeadOwned, REPORT, Shape,
    WireFieldOwned,
};
use crate::{Body, FORMAT_VERSION, LimitError, Part, PartError, Report, check, markdown, png};

/// A report as the file it is saved and sent as; [`pack`] makes it, so every limit holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    bytes: Vec<u8>,
    file_name: String,
}

/// Why a report could not be packed.
#[derive(Debug)]
pub enum WriteError {
    /// Something is over its limit.
    Limit(LimitError),
    /// All entries together are over [`UNPACKED_BYTES_MAX`].
    Unpacked {
        /// The id of the part that crossed the limit.
        part: String,
    },
    /// The zip is over [`ZIPPED_BYTES_MAX`].
    Zipped {
        /// Its bytes.
        bytes: usize,
        /// The id of the part that takes the most of it.
        part: String,
    },
    /// The manifest or a part's rows could not be encoded.
    Encode(shrink_wrap::Error),
    /// The zip could not be made.
    Zip(ZipError),
}

/// Packs the parts of `report` that are on.
///
/// A picture with more in it than its pixels, such as a text chunk, is refused: no window shows that.
pub fn pack(report: &Report) -> Result<Packed, WriteError> {
    check::report(report).map_err(WriteError::Limit)?;
    let on: Vec<&Part> = report.parts.iter().filter(|part| part.on).collect();
    for part in &on {
        if let Body::Png(bytes) = &part.body {
            png::only_pixels(bytes)
                .map_err(|e| WriteError::Limit(check::refused(&part.id, PartError::Png(e))))?;
        }
    }
    let manifest = manifest(report, &on).map_err(WriteError::Encode)?;
    let mut readable = markdown::head(report);
    let mut unpacked = manifest.len() + readable.len();
    let mut entries = Vec::new();
    for (index, part) in on.iter().enumerate() {
        let section = markdown::section(index, part);
        unpacked += section.len();
        readable.push_str(&section);
        for (entry, bytes) in body(&part.body).map_err(WriteError::Encode)? {
            unpacked += bytes.len();
            entries.push((entry.name(index), bytes));
        }
        if unpacked > UNPACKED_BYTES_MAX {
            return Err(WriteError::Unpacked {
                part: part.id.clone(),
            });
        }
    }
    entries.insert(0, (MANIFEST.to_owned(), manifest));
    entries.insert(1, (REPORT.to_owned(), readable.into_bytes()));
    let bytes = zipped(&entries).map_err(WriteError::Zip)?;
    if bytes.len() > ZIPPED_BYTES_MAX {
        return Err(WriteError::Zipped {
            bytes: bytes.len(),
            part: heaviest(&bytes, &on).map_err(WriteError::Zip)?,
        });
    }
    Ok(Packed {
        bytes,
        file_name: report.file_name(),
    })
}

fn manifest(report: &Report, on: &[&Part]) -> Result<Vec<u8>, shrink_wrap::Error> {
    ManifestOwned {
        format: FORMAT_VERSION,
        app_id: report.app.id.clone(),
        app_version: report.app.version.clone(),
        app_commit: report.app.commit.clone(),
        time: report.time.0,
        parts: on
            .iter()
            .map(|part| PartHeadOwned {
                id: part.id.clone(),
                title: part.title.clone(),
                kind: part.kind.into(),
                shape: match part.body {
                    Body::Text(_) => Shape::Text,
                    Body::Lines(_) => Shape::Lines,
                    Body::Fields(_) => Shape::Fields,
                    Body::Png(_) => Shape::Png,
                    Body::Own { .. } => Shape::Own,
                },
            })
            .collect(),
    }
    .to_ww_bytes_owned()
}

/// The entries of a body, in the order the reader expects them.
fn body(body: &Body) -> Result<Vec<(Entry, Vec<u8>)>, shrink_wrap::Error> {
    Ok(match body {
        Body::Text(text) => vec![(Entry::TEXT, text.clone().into_bytes())],
        Body::Lines(lines) => {
            let lines = LinesOwned {
                lines: lines.clone(),
            };
            vec![(Entry::ROWS, lines.to_ww_bytes_owned()?)]
        }
        Body::Fields(fields) => {
            let fields = FieldsOwned {
                fields: fields
                    .iter()
                    .map(|field| WireFieldOwned {
                        name: field.name.clone(),
                        value: field.value.clone(),
                    })
                    .collect(),
            };
            vec![(Entry::ROWS, fields.to_ww_bytes_owned()?)]
        }
        Body::Png(bytes) => vec![(Entry::PNG, bytes.clone())],
        Body::Own { bytes, text } => vec![
            (Entry::OWN, bytes.clone()),
            (Entry::TEXT, text.clone().into_bytes()),
        ],
    })
}

fn zipped(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, ZipError> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        // no clock: the same report gives the same file, and its time is in the manifest
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(DateTime::default());
        zip.start_file(name, options)?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// The id of the part whose entries take the most of the zip in `bytes`.
fn heaviest(bytes: &[u8], on: &[&Part]) -> Result<String, ZipError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut heaviest = (0, String::new());
    for (index, part) in on.iter().enumerate() {
        let mut weight = 0;
        for entry in [Entry::TEXT, Entry::ROWS, Entry::PNG, Entry::OWN] {
            match archive.by_name(&entry.name(index)) {
                Ok(file) => weight += file.compressed_size(),
                Err(ZipError::FileNotFound) => {}
                Err(e) => return Err(e),
            }
        }
        if weight > heaviest.0 {
            heaviest = (weight, part.id.clone());
        }
    }
    Ok(heaviest.1)
}

impl Packed {
    /// The zip.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// `APP-report-DATE-TIME.zip`.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Limit(e) => write!(f, "{e}"),
            Self::Unpacked { part } => write!(
                f,
                "with part {part} the report is over {UNPACKED_BYTES_MAX} bytes unpacked"
            ),
            Self::Zipped { bytes, part } => write!(
                f,
                "the report has {bytes} bytes, at most {ZIPPED_BYTES_MAX}; part {part} takes the most"
            ),
            Self::Encode(e) => write!(f, "the report could not be encoded: {e}"),
            Self::Zip(e) => write!(f, "the report could not be zipped: {e}"),
        }
    }
}

impl error::Error for WriteError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Limit(e) => Some(e),
            Self::Encode(e) => Some(e),
            Self::Zip(e) => Some(e),
            Self::Unpacked { .. } | Self::Zipped { .. } => None,
        }
    }
}
