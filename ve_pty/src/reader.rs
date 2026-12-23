//! The PTY's thread: output to the sink, bytes and sizes to the program.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[cfg(windows)]
use alacritty_terminal::event::OnResize as _;
use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{self, ChildEvent, EventedPty as _, EventedReadWrite as _};
use polling::{Event, Events, PollMode, Poller};

use crate::end::{End, Ending, Programs};
use crate::start::PtySize;

/// Most bytes given to the sink at once.
pub const READ_MAX: usize = 64 * 1024;
/// Most bytes in one [`Pty::send`].
pub const SEND_MAX: usize = 1024 * 1024;
/// Most sends waiting for the PTY's thread.
pub const COMMANDS_MAX: usize = 256;
/// Most bytes that wait for the program to take them, a few of the largest sends.
const WAITING_MAX: usize = 4 * SEND_MAX;
/// Most bytes read after the program's end. More than any PTY holds, so only a child that goes on writing meets it.
const LAST_MAX: usize = 4 * 1024 * 1024;
/// How often a PTY that no program holds open is looked at: a program may open its terminal again by name.
const REOPEN_LOOK: Duration = Duration::from_millis(100);

/// Takes what a program does, on the PTY's thread.
///
/// It is dropped once the children in the program's process group are gone too, up to [`crate::GRACE`] after
/// [`Sink::ended`]. An app that quits waits for the drop, so that it leaves nobody behind.
pub trait Sink: Send + 'static {
    /// The next bytes, at most [`READ_MAX`]. Gives back what the terminal answers, which goes to the program; it is
    /// dropped when the program asks on and never reads.
    fn output(&mut self, bytes: &[u8]) -> Vec<u8>;

    /// The program ended and all its output was given. The last call; what a child writes later is dropped. A panic in
    /// [`Sink::output`] ends the program, and comes here as [`End::Lost`].
    fn ended(&mut self, end: End);
}

/// Why bytes were not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The program has ended.
    Ended,
    /// The program does not read: 4 MiB of bytes or [`COMMANDS_MAX`] sends wait already.
    Full,
    /// More than [`SEND_MAX`] bytes at once.
    TooLong,
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ended => "the program has ended",
            Self::Full => "the program does not read its input",
            Self::TooLong => "too many bytes at once",
        })
    }
}

impl std::error::Error for SendError {}

/// What both sides see at once.
#[derive(Debug, Default)]
struct Shared {
    /// The program shall end. No command, as a full queue must not stop it.
    is_told_to_end: AtomicBool,
    has_ended: AtomicBool,
    /// The size to tell next. Only the latest counts, and a full queue must not lose it.
    size: Mutex<Option<PtySize>>,
    waiting: Waiting,
}

impl Shared {
    /// Notes `size` in place of one not told yet.
    fn set_size(&self, size: PtySize) {
        *self.size.lock().unwrap_or_else(PoisonError::into_inner) = Some(size);
    }

    fn take_size(&self) -> Option<PtySize> {
        let mut size = self.size.lock().unwrap_or_else(PoisonError::into_inner);
        size.take()
    }
}

/// Counts the bytes that the program has not taken, in the queue and past it: at most [`WAITING_MAX`].
#[derive(Debug, Default)]
struct Waiting(AtomicUsize);

impl Waiting {
    /// Counts `count` more bytes; `false` when there is no room for all of them.
    fn add(&self, count: usize) -> bool {
        let mut waiting = self.0.load(Ordering::Relaxed);
        loop {
            let Some(grown) = waiting.checked_add(count).filter(|sum| *sum <= WAITING_MAX) else {
                return false;
            };
            match self
                .0
                .compare_exchange_weak(waiting, grown, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => return true,
                Err(now) => waiting = now,
            }
        }
    }

    /// `count` bytes are gone.
    fn remove(&self, count: usize) {
        self.0.fetch_sub(count, Ordering::Relaxed);
    }
}

/// A running program. Dropping it ends the program as [`Pty::end`] does, and does not wait for it.
///
/// Children that the program leaves in its process group end with it, whoever ended it: they get the same hang-up and
/// the same time. The PTY's thread does all this, so an app that exits earlier leaves them with the hang-up alone.
#[derive(Debug)]
pub struct Pty {
    sends: SyncSender<Vec<u8>>,
    shared: Arc<Shared>,
    poller: Arc<Poller>,
}

impl Pty {
    /// Sends `bytes` to the program, as typed.
    ///
    /// # Errors
    /// When the program has ended or does not read, or for more than [`SEND_MAX`] bytes.
    pub fn send(&self, bytes: &[u8]) -> Result<(), SendError> {
        if bytes.len() > SEND_MAX {
            return Err(SendError::TooLong);
        }
        if self.shared.has_ended.load(Ordering::Acquire) {
            return Err(SendError::Ended);
        }
        if !self.shared.waiting.add(bytes.len()) {
            return Err(SendError::Full);
        }
        let sent = self.sends.try_send(bytes.to_vec()).map_err(|e| match e {
            TrySendError::Full(_) => SendError::Full,
            TrySendError::Disconnected(_) => SendError::Ended,
        });
        if sent.is_err() {
            self.shared.waiting.remove(bytes.len());
        }
        self.wake();
        sent
    }

    /// Tells the program its new size, also while it does not read. Of several sizes in a row it may hear the last
    /// one only.
    ///
    /// # Errors
    /// When the program has ended.
    pub fn resize(&self, size: PtySize) -> Result<(), SendError> {
        if self.shared.has_ended.load(Ordering::Acquire) {
            return Err(SendError::Ended);
        }
        self.shared.set_size(size);
        self.wake();
        Ok(())
    }

    /// Hangs up, as closing a terminal does, and kills the program and its process group when they still run after
    /// [`crate::GRACE`]. On Windows the console closes, and the system ends its programs. [`Sink::ended`] says when it
    /// is over.
    ///
    /// # Errors
    /// When the program has ended already.
    pub fn end(&self) -> Result<(), SendError> {
        if self.shared.has_ended.load(Ordering::Acquire) {
            return Err(SendError::Ended);
        }
        self.shared.is_told_to_end.store(true, Ordering::Release);
        self.wake();
        Ok(())
    }

    /// Wakes the PTY's thread.
    fn wake(&self) {
        // It fails only when the poller itself is broken, and then the loop ends on its own.
        self.poller.notify().ok();
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        // An error means that it has ended.
        self.end().ok();
    }
}

/// What the poller watches the PTY for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interest {
    Read,
    /// Also room for what the program has to take.
    ReadAndWrite,
    /// Nothing, as no program holds the PTY open: its hang-up would wake the loop without a pause.
    Closed,
}

/// The PTY while the poller watches it.
struct Watched {
    pty: tty::Pty,
    poller: Arc<Poller>,
    interest: Interest,
}

impl Watched {
    fn new(mut pty: tty::Pty, poller: Arc<Poller>) -> io::Result<Self> {
        #[expect(unsafe_code, reason = "polling takes sources by raw handle")]
        // SAFETY: the sources must be deleted from the poller before they are dropped. `Watched` owns both, and its
        // drop deregisters first; on an error the lines below do.
        let registered = unsafe { pty.register(&poller, Event::readable(0), PollMode::Level) };
        if let Err(e) = registered {
            pty.deregister(&poller).ok();
            // The drop of `pty` waits for the program.
            Programs::of(&pty).kill();
            return Err(e);
        }
        Ok(Self {
            pty,
            poller,
            interest: Interest::Read,
        })
    }

    fn watch(&mut self, interest: Interest) -> io::Result<()> {
        // On Windows each call also asks whether something is there already.
        if cfg!(unix) && self.interest == interest {
            return Ok(());
        }
        let (event, mode) = match interest {
            Interest::Read => (Event::readable(0), PollMode::Level),
            Interest::ReadAndWrite => (Event::all(0), PollMode::Level),
            // A hang-up is told even to who asks for nothing; this way once.
            Interest::Closed => (Event::none(0), PollMode::Oneshot),
        };
        self.pty.reregister(&self.poller, event, mode)?;
        self.interest = interest;
        Ok(())
    }

    /// Tells the kernel the new size. An error is no matter: nobody is left to see the size. alacritty_terminal would
    /// end the whole app on one.
    #[cfg(unix)]
    fn resize(&self, size: WindowSize) {
        let size = rustix::termios::Winsize {
            ws_row: size.num_lines,
            ws_col: size.num_cols,
            ws_xpixel: size.num_cols.saturating_mul(size.cell_width),
            ws_ypixel: size.num_lines.saturating_mul(size.cell_height),
        };
        rustix::termios::tcsetwinsize(self.pty.file(), size).ok();
    }

    #[cfg(windows)]
    fn resize(&mut self, size: WindowSize) {
        self.pty.on_resize(size);
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        // Nothing is left to do about an error: both go away now.
        self.pty.deregister(&self.poller).ok();
    }
}

/// Opens a PTY on a thread of its own and runs it there. The thread opens it because dropping one waits for its
/// program, which the caller must never do.
pub(crate) fn run(
    open: impl FnOnce() -> io::Result<tty::Pty> + Send + 'static,
    sink: impl Sink,
) -> io::Result<Pty> {
    let poller = Arc::new(Poller::new()?);
    let shared = Arc::new(Shared::default());
    let (sends, taken) = sync_channel(COMMANDS_MAX);
    let (opened, answer) = sync_channel(1);
    let theirs = (Arc::clone(&poller), Arc::clone(&shared));
    std::thread::Builder::new()
        .name("ve_pty".to_owned())
        .spawn(move || {
            let (poller, shared) = theirs;
            match open().and_then(|pty| Watched::new(pty, poller)) {
                Ok(watched) => {
                    opened.send(Ok(())).ok();
                    Loop::new(watched, taken, shared, sink).run();
                }
                Err(e) => {
                    opened.send(Err(e)).ok();
                }
            }
        })?;
    answer
        .recv()
        .map_err(|e| io::Error::other(format!("the PTY's thread stopped: {e}")))??;
    Ok(Pty {
        sends,
        shared,
        poller,
    })
}

struct Loop<S> {
    watched: Watched,
    sends: Receiver<Vec<u8>>,
    shared: Arc<Shared>,
    /// Bytes the program has not taken; counted in `shared`.
    waiting: VecDeque<u8>,
    /// No program holds the PTY open now.
    is_closed: bool,
    ending: Ending,
    sink: S,
}

impl<S: Sink> Loop<S> {
    fn new(watched: Watched, sends: Receiver<Vec<u8>>, shared: Arc<Shared>, sink: S) -> Self {
        Self {
            ending: Ending::new(Programs::of(&watched.pty)),
            watched,
            sends,
            shared,
            waiting: VecDeque::new(),
            is_closed: false,
            sink,
        }
    }

    fn run(mut self) {
        // After a panic only the parts below are used again, and none of them is left half changed.
        let turned = catch_unwind(AssertUnwindSafe(|| self.turns()));
        let end = match turned {
            Ok(Ok(end)) => end,
            Ok(Err(e)) => self.lost(e.to_string()),
            // The panic hook has told what it was.
            Err(_) => self.lost("its thread panicked".to_owned()),
        };
        let Self {
            watched,
            sends,
            shared,
            ending,
            mut sink,
            ..
        } = self;
        // Whoever hears of the end finds the PTY closed for bytes.
        shared.has_ended.store(true, Ordering::Release);
        drop(sends);
        // Closes the console on Windows, which ends its programs.
        drop(watched);
        // A panic here must not spare the children that are left.
        catch_unwind(AssertUnwindSafe(|| sink.ended(end))).ok();
        ending.clear();
        // Last: a quitting app waits for this, and the kill above needs the app.
        drop(sink);
    }

    /// The end of a program that this thread can serve no more. Kills it: nobody can reach it now, and the drop of
    /// the PTY waits for it.
    fn lost(&self, why: String) -> End {
        Programs::of(&self.watched.pty).kill();
        End::Lost(why)
    }

    /// Turns until the program ends. Each turn takes all that is asked but reads one piece only, so a send passes in a
    /// flood of output.
    fn turns(&mut self) -> io::Result<End> {
        let mut events = Events::new();
        let mut buffer = vec![0; READ_MAX];
        loop {
            self.wait(&mut events)?;
            self.obey();
            let event = self.watched.pty.next_child_event();
            let count = self.read(&mut buffer);
            if let Some(ChildEvent::Exited(status)) = event {
                self.read_last(&mut buffer, count);
                return Ok(End::of(status));
            }
            self.write();
            if self.ending.press(Instant::now()) {
                return Ok(End::Unknown);
            }
        }
    }

    /// Waits until the PTY, a command or the clock has something to do.
    fn wait(&mut self, events: &mut Events) -> io::Result<()> {
        let interest = match (self.is_closed, self.waiting.is_empty()) {
            (true, _) => Interest::Closed,
            (false, true) => Interest::Read,
            (false, false) => Interest::ReadAndWrite,
        };
        self.watched.watch(interest)?;
        let step = self.ending.wait(Instant::now());
        let look = self.is_closed.then_some(REOPEN_LOOK);
        let wait = step.into_iter().chain(look).min();
        events.clear();
        match self.watched.poller.wait(events, wait) {
            Err(e) if e.kind() != ErrorKind::Interrupted => Err(e),
            _ => Ok(()),
        }
    }

    /// Does what was asked since the last turn.
    fn obey(&mut self) {
        if let Some(size) = self.shared.take_size() {
            self.watched.resize(size.into());
        }
        while let Ok(bytes) = self.sends.try_recv() {
            self.waiting.extend(bytes);
        }
        if self.shared.is_told_to_end.load(Ordering::Acquire) {
            self.ending.begin();
        }
    }

    /// Reads one piece: what is there, up to the length of `buffer`. Gives back its length.
    fn read(&mut self, buffer: &mut [u8]) -> usize {
        let mut count = 0;
        while let Some(room) = buffer.get_mut(count..).filter(|room| !room.is_empty()) {
            match self.watched.pty.reader().read(room) {
                // On Windows this says only that nothing is there now.
                Ok(0) => {
                    self.is_closed = cfg!(unix);
                    break;
                }
                Ok(more) => {
                    self.is_closed = false;
                    count += more;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                // Anything but "nothing now" means that the other side is closed, on Linux EIO. The program's end comes
                // as an event of its own.
                Err(e) => {
                    self.is_closed = e.kind() != ErrorKind::WouldBlock;
                    break;
                }
            }
        }
        if let Some(bytes) = buffer.get(..count).filter(|bytes| !bytes.is_empty()) {
            let answer = self.sink.output(bytes);
            if self.shared.waiting.add(answer.len()) {
                self.waiting.extend(answer);
            }
        }
        count
    }

    /// Reads what the program left behind, after a last piece of `count` bytes.
    fn read_last(&mut self, buffer: &mut [u8], mut count: usize) {
        let mut total = count;
        while count > 0 && total < LAST_MAX {
            count = self.read(buffer);
            total += count;
        }
    }

    /// Writes what the program takes now.
    fn write(&mut self) {
        while !self.waiting.is_empty() {
            let (front, _) = self.waiting.as_slices();
            match self.watched.pty.writer().write(front) {
                Ok(0) => return,
                Ok(count) => self.forget(count),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                // No program holds the PTY open, so nobody will take them.
                Err(_) => self.forget(self.waiting.len()),
            }
        }
    }

    /// Drops the first `count` waiting bytes.
    fn forget(&mut self, count: usize) {
        drop(self.waiting.drain(..count));
        self.shared.waiting.remove(count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_bytes_have_a_limit() {
        let waiting = Waiting::default();
        assert!(waiting.add(WAITING_MAX - 1));
        assert!(!waiting.add(2));
        assert!(waiting.add(1));
        assert!(!waiting.add(1));
        assert!(!waiting.add(usize::MAX));
        waiting.remove(SEND_MAX);
        assert!(waiting.add(SEND_MAX));
    }
}
