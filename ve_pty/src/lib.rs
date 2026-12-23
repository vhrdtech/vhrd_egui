//! A program in a pseudoterminal (PTY) on a thread of its own (TERM-5): [`start`] it, take its output in a [`Sink`],
//! and send, resize or end it through [`Pty`]. Nothing here waits on the caller's thread.
//!
//! ```no_run
//! use ve_pty::{End, PtySize, Sink, Start};
//!
//! struct Print;
//! impl Sink for Print {
//!     fn output(&mut self, bytes: &[u8]) -> Vec<u8> {
//!         println!("{}", String::from_utf8_lossy(bytes));
//!         Vec::new()
//!     }
//!     fn ended(&mut self, end: End) {
//!         println!("{end:?}");
//!     }
//! }
//!
//! let size = PtySize { columns: 80, rows: 24 };
//! let pty = ve_pty::start(Start::new("/bin/sh", size), Print)?;
//! pty.send(b"ls\r")?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod end;
mod reader;
#[cfg(unix)]
mod session;
mod start;

pub use end::{End, GRACE};
pub use reader::{COMMANDS_MAX, Pty, READ_MAX, SEND_MAX, SendError, Sink};
pub use start::{PtySize, Start, StartError, start};
