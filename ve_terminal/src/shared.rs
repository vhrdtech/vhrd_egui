//! One terminal that a reader thread feeds and the UI paints.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};

use crate::model::{self, Access, Report, Size, Terminal};
use crate::snapshot::Snapshot;

/// Most bytes parsed while the terminal is held, so that the UI gets its turn in a flood of output.
const HOLD_MAX: usize = 16 * 1024;

/// A [`Terminal`] shared by the thread that reads the program and the UI. Clones are the same terminal.
#[derive(Clone, Debug)]
pub struct SharedTerminal {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    terminal: Mutex<Terminal>,
    /// The UI came while the terminal was held. In a flood the reader takes it again at once, so the UI would hardly
    /// ever find it free: the reader leaves a snapshot in `ready` instead.
    is_wanted: AtomicBool,
    /// Written only with `terminal` held, so it is never older than a snapshot the UI already has.
    ready: Mutex<Option<Snapshot>>,
    /// How many calls of [`SharedTerminal::with`] wait for the terminal. A mutex is not fair: without this the reader
    /// takes it again and again before them.
    waiting: Mutex<usize>,
    /// Told when nobody waits any more.
    is_served: Condvar,
}

impl Shared {
    /// Holds the terminal, before the reader's next piece.
    fn hold_first(&self) -> MutexGuard<'_, Terminal> {
        *hold(&self.waiting) += 1;
        let terminal = hold(&self.terminal);
        let mut waiting = hold(&self.waiting);
        *waiting = waiting.saturating_sub(1);
        if *waiting == 0 {
            self.is_served.notify_all();
        }
        terminal
    }

    /// Lets those who wait take the terminal. Where there is one thread nobody waits, so this never blocks there.
    fn give_way(&self) {
        let waiting = hold(&self.waiting);
        let served = self.is_served.wait_while(waiting, |waiting| *waiting > 0);
        drop(served.unwrap_or_else(PoisonError::into_inner));
    }
}

/// The value of `mutex`. A panic inside the parser may leave a wrong screen, never an unsafe one; a clear brings it
/// back.
fn hold<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SharedTerminal {
    /// An empty terminal of `size` whose program may do what `access` says.
    #[must_use]
    pub fn new(size: Size, access: Access) -> Self {
        Self {
            shared: Arc::new(Shared {
                terminal: Mutex::new(Terminal::new(size, access)),
                is_wanted: AtomicBool::new(false),
                ready: Mutex::new(None),
                waiting: Mutex::new(0),
                is_served: Condvar::new(),
            }),
        }
    }

    /// Whether `other` is a clone of this one.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }

    /// Takes bytes of the program, from any thread. Send every [`Report::Answer`] back to the program, hand the
    /// others to the app, and ask for a frame. Gives at most as many reports of a kind as [`crate::ANSWERS_MAX`]
    /// says.
    #[must_use = "the program waits for the answers in it"]
    pub fn feed(&self, bytes: &[u8]) -> Vec<Report> {
        let mut reports = Vec::new();
        for chunk in bytes.chunks(HOLD_MAX) {
            let mut rest = chunk;
            while !rest.is_empty() {
                self.shared.give_way();
                let mut terminal = hold(&self.shared.terminal);
                rest = terminal.feed_some(rest, &mut reports);
                if self.shared.is_wanted.swap(false, Ordering::Relaxed) {
                    *hold(&self.shared.ready) = Some(terminal.snapshot());
                    model::add_all(&mut reports, terminal.take_late());
                }
            }
        }
        reports
    }

    /// Takes the reports that came up without a feed: from an update that [`Self::try_snapshot`] ended, and the
    /// answers that waited for the first view. Call it in each frame, after the snapshot, and treat them like those of
    /// [`Self::feed`]. Empty while the reader thread holds the terminal: its feed gives them, or the next frame.
    #[must_use = "the program waits for the answers in it"]
    pub fn take_late(&self) -> Vec<Report> {
        match self.shared.terminal.try_lock() {
            Ok(mut terminal) => terminal.take_late(),
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().take_late(),
            Err(TryLockError::WouldBlock) => Vec::new(),
        }
    }

    /// Does `act` with the terminal held; a reader thread waits meanwhile, and lets this go before its next piece.
    pub fn with<R>(&self, act: impl FnOnce(&mut Terminal) -> R) -> R {
        let mut terminal = self.shared.hold_first();
        let result = act(&mut terminal);
        // What the reader left may be older than the change.
        *hold(&self.shared.ready) = None;
        result
    }

    /// The visible rows, or `None` while the reader thread holds the terminal: paint the last ones again and ask
    /// for another frame, which gets them even when the thread never pauses.
    #[must_use]
    pub fn try_snapshot(&self) -> Option<Snapshot> {
        let mut terminal = match self.shared.terminal.try_lock() {
            Ok(terminal) => terminal,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                let ready = hold(&self.shared.ready).take();
                self.shared.is_wanted.store(true, Ordering::Relaxed);
                return ready;
            }
        };
        self.shared.is_wanted.store(false, Ordering::Relaxed);
        *hold(&self.shared.ready) = None;
        Some(terminal.snapshot())
    }

    /// Whether the program is in the middle of a synchronized update: ask for another frame, as
    /// [`Terminal::is_updating`] says. `false` while the reader thread holds the terminal, which asks for one itself.
    #[must_use]
    pub fn is_updating(&self) -> bool {
        match self.shared.terminal.try_lock() {
            Ok(terminal) => terminal.is_updating(),
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().is_updating(),
            Err(TryLockError::WouldBlock) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ANSWERS_MAX;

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

    #[test]
    fn a_reader_that_never_pauses_leaves_the_ui_a_snapshot() {
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
        let held = hold(&terminal.shared.terminal);
        assert_eq!(terminal.try_snapshot(), None);
        drop(held);
        assert_eq!(terminal.feed(b"flood"), []);
        let held = hold(&terminal.shared.terminal);
        let shot = terminal.try_snapshot().expect("the reader left one");
        assert_eq!(shot.rows[0].text(), "flood");
        assert_eq!(terminal.try_snapshot(), None, "it is given once");
        drop(held);
    }

    #[test]
    fn a_flood_of_queries_gets_few_answers_and_all_text() {
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
        let mut bytes = b"\x1b[6n".repeat(HOLD_MAX);
        bytes.extend_from_slice(b"end");
        assert_eq!(terminal.feed(&bytes).len(), ANSWERS_MAX);
        let shot = terminal.try_snapshot().expect("nobody holds it");
        assert_eq!(shot.rows[0].text(), "end");
    }
    #[test]
    fn the_ui_gets_its_turn_before_the_next_piece_of_a_flood() {
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
        let ui = terminal.clone();
        let held = hold(&terminal.shared.terminal);
        #[expect(
            clippy::disallowed_methods,
            reason = "a test, which never runs on the web"
        )]
        let thread =
            std::thread::spawn(move || ui.with(|terminal| terminal.snapshot().scrolled.history));
        while *hold(&terminal.shared.waiting) == 0 {
            std::thread::yield_now();
        }
        drop(held);
        let _none = terminal.feed(&b"line\r\n".repeat(HOLD_MAX / 2));
        let history = thread.join().expect("the UI is served");
        assert_eq!(history, 0, "it came before the flood");
    }

    #[test]
    fn a_status_after_a_flood_of_bells_and_queries_arrives() {
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
        let mut bytes = b"\x07\x1b[6n".repeat(HOLD_MAX);
        bytes.extend_from_slice(b"\x1b]7501;state=blocked\x07");
        let reports = terminal.feed(&bytes);
        assert!(matches!(reports.last(), Some(Report::Status(_))));
        assert_eq!(reports.len(), ANSWERS_MAX + 2, "one bell, one status");
    }

    #[test]
    fn a_clone_is_the_same_terminal() {
        let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
        assert!(terminal.is_same(&terminal.clone()));
        assert!(!terminal.is_same(&SharedTerminal::new(Size::CONSOLE, Access::PROGRAM)));
    }
}
