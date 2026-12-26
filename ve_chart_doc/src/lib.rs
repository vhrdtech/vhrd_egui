#![doc = include_str!("../README.md")]

mod axes;
mod data;
mod document;
mod error;
mod kinds;
pub mod limits;
mod look;
#[cfg(feature = "print")]
pub mod print;
mod read;
mod table;
mod take;
mod tree;
mod units;

pub use document::{Document, Drawing, Made, NoFiles, Schema, Sources, VERSION, kinds};
pub use error::{DocError, FileError, KindError, RadioError, Why};
pub use kinds::Kind;
pub use look::{PictureLook, Theme};
pub use read::{Fact, Read, ReadCell, ReadColumn, ReadTable};
