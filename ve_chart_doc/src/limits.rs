//! What a document may take: it can come from anybody.

/// The version of documents that this crate reads and describes.
pub const VERSION: u32 = 1;
/// The longest document in bytes.
pub const DOCUMENT_BYTES_MAX: usize = 32 * 1024 * 1024;
/// The most values of a document that are no number of a list: names, objects, cells of a table.
pub const NODES_MAX: usize = 1_000_000;
/// The longest file that a document names, in bytes.
pub const FILE_BYTES_MAX: usize = 64 * 1024 * 1024;
/// The most files that a document names.
pub const FILES_MAX: usize = 16;
/// The most tables of the app that the columns of a document name, beside the one of `data`.
pub const TABLES_MAX: usize = 64;
/// The most numbers in all columns that a chart is made of.
pub const NUMBERS_MAX: usize = 2_000_000;
/// The most numbers in all tables of a document.
pub const TABLE_NUMBERS_MAX: usize = 8_000_000;
/// The most columns of a table.
pub const TABLE_COLUMNS_MAX: usize = 1_000;
/// The most entries of a list that holds no plain numbers: curves, groups, names.
pub const ENTRIES_MAX: usize = 1_000;
/// The longest name or title in bytes.
pub const TEXT_BYTES_MAX: usize = 400;
/// The most rows of a table that was read from a chart; more are counted.
pub const READ_ROWS_MAX: usize = 200;
/// The least and the largest side of a picture in millimetres.
pub const SIDE_MM: [f32; 2] = [20.0, 1_000.0];
/// The least and the largest font of a picture in points.
pub const FONT_PT: [f32; 2] = [3.0, 48.0];
