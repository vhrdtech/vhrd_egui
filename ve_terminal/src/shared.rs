//! One terminal that a reader thread feeds and the UI paints.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use crate::model::{Access, Report, Size, Terminal};
use crate::snapshot::Snapshot;

/// Most bytes parsed while the terminal is held, so that the UI gets its turn in a flood of output.
const HOLD_MAX: usize = 16 * 1024;

/// A [`Terminal`] shared by the thread that reads the program and the UI. Clones are the same terminal.
#[derive(Clone, Debug)]
pub struct SharedTerminal {
    terminal: Arc<Mutex<Terminal>>,
}

impl SharedTerminal {
    /// An empty terminal of `size` whose program may do what `access` says.
    #[must_use]
    pub fn new(size: Size, access: Access) -> Self {
        Self {
            terminal: Arc::new(Mutex::new(Terminal::new(size, access))),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Terminal> {
        // A panic inside the parser may leave a wrong screen, never an unsafe one; a clear brings it back.
        self.terminal.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes bytes of the program, from any thread. Send every [`Report::Answer`] back to the program, hand the
    /// others to the app, and ask for a frame.
    #[must_use = "the program waits for the answers in it"]
    pub fn feed(&self, bytes: &[u8]) -> Vec<Report> {
        let chunks = bytes.chunks(HOLD_MAX);
        chunks.flat_map(|chunk| self.lock().feed(chunk)).collect()
    }

    /// Does `act` with the terminal held; a reader thread waits meanwhile.
    pub fn with<R>(&self, act: impl FnOnce(&mut Terminal) -> R) -> R {
        act(&mut self.lock())
    }

    /// The visible rows, or `None` while the reader thread holds the terminal: paint the last ones again and ask
    /// for another frame.
    #[must_use]
    pub fn try_snapshot(&self) -> Option<Snapshot> {
        match self.terminal.try_lock() {
            Ok(mut terminal) => Some(terminal.snapshot()),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner().snapshot()),
            Err(TryLockError::WouldBlock) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_feeds_what_the_ui_reads() {
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
        let feeder = terminal.clone();
        #[expect(
            clippy::disallowed_methods,
            reason = "a test, which never runs on the web"
        )]
        let thread = std::thread::spawn(move || feeder.feed(&b"line\r\n".repeat(10_000)));
        assert_eq!(thread.join().expect("the feeder ends"), []);
        let shot = terminal.try_snapshot().expect("nobody holds it");
        assert_eq!(shot.rows[0].text(), "line");
        assert_eq!(shot.scrolled.back, 0);
    }

    #[test]
    fn a_held_terminal_does_not_stop_the_ui() {
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
        let other = terminal.clone();
        terminal.with(|_| assert_eq!(other.try_snapshot(), None));
    }
}
