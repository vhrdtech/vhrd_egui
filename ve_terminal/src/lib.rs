//! A terminal for egui (TERM): bytes go in, the screen is painted in the theme's colours, and what the person types
//! comes out as bytes. It starts no program and opens no port.
//!
//! - [`SharedTerminal`] (TERM-1): the grid with its scrollback. A reader thread feeds it; the UI takes a
//!   [`Snapshot`] of the visible rows and never waits for the thread.
//! - [`Access`]: what the program behind the bytes may do. Bytes from outside get [`Access::DEVICE`].
//! - [`Report`]: what the program said beside its text, such as its title, a bell or its [`Status`].
//! - [`TerminalView`] (TERM-2): the widget. [`TerminalAnswer`] holds the bytes to send, the new size, the reports and
//!   the link under the pointer.
//! - [`Links`] (TERM-4): the app's names for its own links, drawn as chips.
//!
//! ```no_run
//! # fn ui(ui: &mut egui::Ui, view: &mut ve_terminal::TerminalView, terminal: &ve_terminal::SharedTerminal) {
//! use ve_terminal::NoLinks;
//! let answer = view.show(ui, terminal, &NoLinks);
//! let to_send: Vec<u8> = answer.bytes;
//! # }
//! ```
//!
//! A web crate: no clock, and natively one short thread that finds and reads the system's font for wide characters. Run the demo: `cargo run -p ve_demo -- --page terminal`.

mod boxes;
mod fonts;
mod input;
mod keys;
mod kitty;
mod links;
mod model;
mod mouse;
mod paint;
mod paste;
mod pointer;
mod search;
mod select;
mod shared;
mod snapshot;
mod status;
mod symbols;
mod view;

ve_i18n::locales!();

pub use input::paste_bytes;
pub use keys::{Press, PressKind};
pub use links::{Chip, LinkSpan, LinkUse, Links, NAME_MAX, NoLinks, Target, URI_MAX};
pub use model::{
    ANSWERS_MAX, Access, AppLinks, CLIPBOARD_MAX, Report, SCROLLBACK_MAX, Size, Terminal, ViewFacts,
};
pub use mouse::{MouseAct, MouseKind};
pub use search::{Found, PATTERN_MAX, Toward};
pub use select::{SelectBy, SelectStep};
pub use shared::SharedTerminal;
pub use snapshot::{At, Cell, Cursor, CursorShape, Ink, Look, Modes, Row, Scrolled, Snapshot};
pub use status::{Phase, SCAN_MAX, Status, TEXT_MAX};
pub use view::{TerminalAnswer, TerminalView};
