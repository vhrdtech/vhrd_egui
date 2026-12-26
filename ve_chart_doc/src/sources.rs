//! The files that a document names.

use crate::error::{FileError, shown};

/// Where the files that a document names come from. The crate itself opens none.
pub trait Sources {
    /// The text of the file `name`, whatever the caller lets a document read. It is asked for once per use; a file
    /// longer than [`FILE_BYTES_MAX`](crate::limits::FILE_BYTES_MAX) should be refused before it is read.
    fn text(&self, name: &str) -> Result<String, FileError>;
}

/// No files: a document has to bring its numbers itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoFiles;

impl Sources for NoFiles {
    fn text(&self, name: &str) -> Result<String, FileError> {
        let name = shown(name);
        Err(FileError(format!(
            "no files can be read here, so not `{name}`"
        )))
    }
}
