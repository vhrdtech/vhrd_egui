//! Charts from documents: every example drawn and looked at, every error with its field, any bytes refused or drawn.

mod errors;
mod examples;
mod fields;
mod print;
mod tables;

use ve_chart_doc::{DocError, Document, Made, NoFiles};

/// The chart of a document without files.
fn make(json: &str) -> Result<Made, DocError> {
    Document::read(json)?.make(&NoFiles)
}
