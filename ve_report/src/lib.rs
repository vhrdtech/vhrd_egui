//! Bug reports of an egui app: the file, its limits, its writer and reader, and sending it.
//!
//! A [`Report`] is a list of [`Part`]s that a window can show whole and switch on or off. [`pack`] puts the parts that
//! are on into one zip, `manifest.ww` first, or says which part is over a limit. [`Packed::save`] writes the file,
//! [`Sender::send`] posts it once. [`read`] opens a report from a stranger: every limit of [`limits`] holds while it
//! unpacks, and what it returns has its control characters made visible. [`Issue::address`] opens a prefilled GitHub
//! issue without any part of the report.
//!
//! The crate names no app and no server. No egui in it. On the web it packs and reads; saving and sending are native.

mod check;
mod issue;
pub mod limits;
mod markdown;
pub mod png;
mod read;
mod report;
#[cfg(not(target_arch = "wasm32"))]
mod save;
#[cfg(not(target_arch = "wasm32"))]
mod send;
mod time;
mod visible;
mod wire;
mod write;

pub use check::{LimitError, PartError};
pub use issue::{Issue, RepoError};
pub use markdown::{code, fenced};
pub use read::{ReadError, read};
pub use report::{App, Body, Field, Kind, Part, Report};
#[cfg(not(target_arch = "wasm32"))]
pub use save::read_file;
#[cfg(not(target_arch = "wasm32"))]
pub use send::{Address, AddressError, Receipt, SendError, Sender};
pub use time::UtcSeconds;
pub use visible::{visible_line, visible_text};
pub use write::{Packed, WriteError, pack};

/// The version of the format this crate writes, and the highest it reads.
pub const FORMAT_VERSION: u16 = 1;
