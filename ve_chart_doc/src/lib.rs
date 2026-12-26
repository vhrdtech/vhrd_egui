#![doc = include_str!("../README.md")]

mod axes;
mod data;
mod document;
mod error;
mod field;
mod kinds;
pub mod limits;
mod look;
#[cfg(feature = "print")]
pub mod print;
mod read;
mod sources;
mod table;
mod take;
mod tree;
mod units;

pub use document::{Document, Drawing, Made, Schema, kinds};
pub use error::{DocError, FileError, KindError, RadioError, Why};
pub use field::{Field, FieldChoice, FieldUnit, Takes};
pub use kinds::Kind;
pub use limits::VERSION;
pub use look::{PictureLook, Theme};
pub use read::{Fact, Read, ReadCell, ReadColumn, ReadTable};
pub use sources::{NoFiles, SourceColumn, SourceTable, Sources};
