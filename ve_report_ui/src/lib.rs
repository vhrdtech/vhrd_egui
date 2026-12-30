//! The window of a bug report (PLT-27), on [`vhrd_report`]: what would leave, whole, and three ways out.
//!
//! - [`Draft`]: the report while the person looks at it. Every part has its switch and is shown to its last line; a click
//!   takes a log line out. [`Draft::show`] gives a [`Request`] when the person presses a button, and what it carries is
//!   packed from the very data on the screen.
//! - [`Draft::fill`]: words an agent wrote, marked as its own until the person changes them. It presses no button.
//! - [`Draft::ask`]: a button pressed by a key or a command of the person.
//! - `Draft::send` and `Draft::send_ended`: the private send on a thread of its own, and how it ended, for the app.
//! - [`Ways`]: the issue, the private send and the file, each on or [`Off`] with its reason.
//! - [`Outside`]: a report somebody else made, read only and as plain text.
//!
//! The window opens no browser, no file dialog and no connection by itself. The app carries a [`Request`] out:
//!
//! ```ignore
//! match self.draft.show(ui, &self.ways) {
//!     // draw the app's picture with what `wanted` leaves on, then:
//!     Some(Request::Picture(wanted)) => self.draft.picture_drawn(&wanted, png),
//!     // save the file, show it in its folder, open the address in the browser
//!     Some(Request::Issue { report, address }) => ..,
//!     // ask where to, save, then `draft.saved(path)` or `draft.not_saved(why)`
//!     Some(Request::Save(report)) => ..,
//!     Some(Request::Send(report)) => self.draft.send(report, self.inbox.clone(), self.repainter.clone()),
//!     None => {}
//! }
//! ```
//!
//! A web crate (PLT-9). In a browser the private send is off and says why.

ve_i18n::locales!();

mod body;
mod draft;
mod outside;
mod picture;
mod rows;
mod sending;
mod ways;
mod words;

pub use draft::{CONTACT, Draft, PICTURE, PictureSwitch, PictureWanted, VERSIONS, WORDS};
pub use outside::Outside;
#[cfg(not(target_arch = "wasm32"))]
pub use sending::SendFailure;
pub use ways::{Off, Request, Way, Ways};
pub use words::{Filled, FilledBox};
