//! The files that a document names.

use crate::error::{FileError, shown};

/// Where the files that a document names come from. The crate itself opens none.
pub trait Sources {
    /// The text of the file `name`, whatever the caller lets a document read. It is asked for once per use; a file
    /// longer than [`FILE_BYTES_MAX`](crate::limits::FILE_BYTES_MAX) should be refused before it is read.
    fn text(&self, name: &str) -> Result<String, FileError>;

    /// The table `name` that the caller keeps, for `"data": {"table": name}` and for a column of another table,
    /// `{"column": "gain", "table": name}`. Without a method of its own there is none.
    fn table(&self, name: &str) -> Result<Box<dyn SourceTable>, FileError> {
        let name = shown(name);
        Err(FileError(format!(
            "no tables are kept here, so not `{name}`"
        )))
    }
}

/// A table that a caller keeps. Its columns are read one by one, only those that the chart takes.
pub trait SourceTable {
    /// Its columns of numbers, in their order; at most [`TABLE_COLUMNS_MAX`](crate::limits::TABLE_COLUMNS_MAX).
    fn columns(&self) -> Vec<SourceColumn>;

    /// How many rows it has, the same for as long as it is open.
    fn row_count(&self) -> usize;

    /// The numbers of the column at `column` of [`Self::columns`], one a row, NaN for a missing one.
    fn values(&self, column: usize) -> Result<Vec<f64>, FileError>;
}

/// What a column of a [`SourceTable`] is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceColumn {
    /// Its name, without its unit.
    pub name: String,
    /// Its unit; empty where nothing is known of one.
    pub unit: String,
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
