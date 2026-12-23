//! The PTY's thread: output to the sink, commands to the program.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};

use alacritty_terminal::event::OnResize as _;
use alacritty_terminal::tty::{self, ChildEvent, EventedPty as _, EventedReadWrite as _};
use polling::{Event, Events, PollMode, Poller};

use crate::end::{End, Ending};
use crate::start::PtySize;

/// Most bytes given to the sink at once.
pub const READ_MAX: usize = 64 * 1024;
/// Most bytes in one [`Pty::send`].
pub const SEND_MAX: usize = 1024 * 1024;
/// Most commands waiting for the PTY's thread.
pub const COMMANDS_MAX: usize = 256;

/// Takes what a program does, on the PTY's thread.
pub trait Sink: Send + 'static {
    /// The next bytes, at most [`READ_MAX`]. Gives back what the terminal answers, which goes to the program.
    fn output(&mut self, bytes: &[u8]) -> Vec<u8>;

    /// The program ended and all its output was given. The last call.
    fn ended(&mut self, end: End);
}

/// Why bytes were not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The program has ended.
    Ended,
    /// The program does not read, and [`COMMANDS_MAX`] commands wait already.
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

/// What the thread is asked to do.
pub(crate) enum Command {
    Send(Vec<u8>),
    Resize(PtySize),
    End,
}

/// A running program. Dropping it ends the program as [`Pty::end`] does.
#[derive(Debug)]
pub struct Pty {
    commands: SyncSender<Command>,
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
        self.command(Command::Send(bytes.to_vec()))
    }

    /// Tells the program its new size.
    ///
    /// # Errors
    /// As [`Pty::send`].
    pub fn resize(&self, size: PtySize) -> Result<(), SendError> {
        self.command(Command::Resize(size))
    }

    /// Hangs up, as closing a terminal does, and kills the program when it still runs after [`crate::GRACE`].
    /// [`Sink::ended`] says when it is over.
    ///
    /// # Errors
    /// As [`Pty::send`].
    pub fn end(&self) -> Result<(), SendError> {
        self.command(Command::End)
    }

    fn command(&self, command: Command) -> Result<(), SendError> {
        let sent = self.commands.try_send(command).map_err(|e| match e {
            TrySendError::Full(_) => SendError::Full,
            TrySendError::Disconnected(_) => SendError::Ended,
        });
        // A failed wake leaves the command for the next event of the PTY.
        self.poller.notify().ok();
        sent
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        // The channel closes right after this wake or a moment before it; the loop looks again on its own.
        self.end().ok();
    }
}

/// The PTY while the poller watches it.
struct Watched {
    pty: tty::Pty,
    poller: Arc<Poller>,
}

impl Watched {
    fn new(mut pty: tty::Pty, poller: Arc<Poller>) -> io::Result<Self> {
        #[expect(unsafe_code, reason = "polling takes sources by raw handle")]
        // SAFETY: the sources must be deleted from the poller before they are dropped. `Watched` owns both, and its
        // drop deregisters first; on an error here the poller is dropped by the caller, unused.
        unsafe {
            pty.register(&poller, Event::readable(0), PollMode::Level)?;
        }
        Ok(Self { pty, poller })
    }

    /// Watches also for room to write while `wants_write`.
    fn watch(&mut self, wants_write: bool) -> io::Result<()> {
        let interest = Event::new(0, true, wants_write);
        self.pty.reregister(&self.poller, interest, PollMode::Level)
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        // Nothing is left to do about an error: both go away now.
        self.pty.deregister(&self.poller).ok();
    }
}

/// Runs `pty` on a thread of its own.
pub(crate) fn run(pty: tty::Pty, sink: impl Sink) -> io::Result<Pty> {
    let poller = Arc::new(Poller::new()?);
    let (sender, commands) = sync_channel(COMMANDS_MAX);
    let watched = Watched::new(pty, Arc::clone(&poller))?;
    let worker = Loop {
        watched,
        commands,
        waiting: VecDeque::new(),
        ending: Ending::default(),
        sink,
    };
    std::thread::Builder::new()
        .name("ve_pty".to_owned())
        .spawn(move || worker.run())?;
    Ok(Pty {
        commands: sender,
        poller,
    })
}

struct Loop<S> {
    watched: Watched,
    commands: Receiver<Command>,
    /// Bytes the program has not taken.
    waiting: VecDeque<u8>,
    ending: Ending,
    sink: S,
}

impl<S: Sink> Loop<S> {
    fn run(mut self) {
        let end = self.turns().unwrap_or_else(End::Lost);
        let Self {
            watched,
            mut sink,
            commands,
            ..
        } = self;
        // Whoever hears of the end finds the PTY closed for commands.
        drop(commands);
        sink.ended(end);
        drop(watched);
    }

    /// Turns until the program ends.
    // TODO(TERM-5): a bound on `waiting`, and what a flood of output does to commands.
    fn turns(&mut self) -> Result<End, String> {
        let mut events = Events::new();
        let mut buffer = vec![0; READ_MAX];
        let said = |e: io::Error| e.to_string();
        loop {
            let was_writing = !self.waiting.is_empty();
            self.watched.watch(was_writing).map_err(said)?;
            events.clear();
            let wait = self.ending.wait();
            match self.watched.poller.wait(&mut events, wait) {
                Err(e) if e.kind() != ErrorKind::Interrupted => return Err(said(e)),
                _ => {}
            }
            self.obey();
            let event = self.watched.pty.next_child_event();
            self.read(&mut buffer, event.is_some());
            if let Some(ChildEvent::Exited(status)) = event {
                return Ok(End::of(status));
            }
            self.write().map_err(said)?;
            self.ending.press(&self.watched.pty);
        }
    }

    /// Does the commands that wait.
    fn obey(&mut self) {
        loop {
            match self.commands.try_recv() {
                Ok(Command::Send(bytes)) => self.waiting.extend(bytes),
                Ok(Command::Resize(size)) => self.watched.pty.on_resize(size.into()),
                Ok(Command::End) | Err(TryRecvError::Disconnected) => {
                    self.ending.begin();
                    return;
                }
                Err(TryRecvError::Empty) => return,
            }
        }
    }

    /// Reads what is there: one piece, or all of it when the program has ended (`is_last`).
    fn read(&mut self, buffer: &mut [u8], is_last: bool) {
        loop {
            match self.watched.pty.reader().read(buffer) {
                // The other side is closed; the program's end comes as an event of its own.
                Ok(0) => return,
                Ok(count) => {
                    let answer = self.sink.output(&buffer[..count]);
                    self.waiting.extend(answer);
                    if !is_last {
                        return;
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                // Nothing more now; on Linux also EIO, once the program closed its side.
                Err(_) => return,
            }
        }
    }

    /// Writes what the program takes now.
    fn write(&mut self) -> io::Result<()> {
        while !self.waiting.is_empty() {
            let (front, _) = self.waiting.as_slices();
            match self.watched.pty.writer().write(front) {
                Ok(0) => return Ok(()),
                Ok(count) => drop(self.waiting.drain(..count)),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}
