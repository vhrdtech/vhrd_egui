//! Reports as files.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use tempfile::NamedTempFile;

use crate::limits::ZIPPED_BYTES_MAX;
use crate::{Packed, ReadError, Report, read};

impl Packed {
    /// Writes the report to `path`, whole or not at all: beside it first, then renamed over it.
    ///
    /// Replaces a file that is there. On Unix only the user can read the file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let folder = match path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => Path::new("."),
        };
        let mut file = NamedTempFile::new_in(folder)?;
        file.write_all(self.bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}

/// [`read`] of the file at `path`, of which at most [`ZIPPED_BYTES_MAX`] and one byte are read.
pub fn read_file(path: &Path) -> Result<Report, ReadError> {
    #[expect(
        clippy::disallowed_methods,
        reason = "native only: this module is not in a web build"
    )]
    let file = File::open(path).map_err(ReadError::File)?;
    let mut bytes = Vec::new();
    let take = u64::try_from(ZIPPED_BYTES_MAX)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    file.take(take)
        .read_to_end(&mut bytes)
        .map_err(ReadError::File)?;
    read(&bytes)
}
