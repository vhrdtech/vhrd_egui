//! How a program ends, by itself or because it is told to.

use std::process::ExitStatus;
use std::time::{Duration, Instant};

use alacritty_terminal::tty;

/// How long a program may take to end after the hang-up before it is killed.
pub const GRACE: Duration = Duration::from_secs(3);

/// How a program ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// By itself, with this exit code; 0 is success.
    Code(i32),
    /// By this signal (Unix).
    Signal(i32),
    /// The system does not say how.
    Unknown,
    /// The PTY failed; why.
    Lost(String),
}

impl End {
    /// The end that `status` tells of.
    pub(crate) fn of(status: Option<ExitStatus>) -> Self {
        let Some(status) = status else {
            return Self::Unknown;
        };
        #[cfg(unix)]
        if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
            return Self::Signal(signal);
        }
        status.code().map_or(Self::Unknown, Self::Code)
    }
}

/// The steps that end a program: the hang-up, then after [`GRACE`] the kill.
#[derive(Debug, Default)]
pub(crate) struct Ending {
    /// When it was told to end.
    began: Option<Instant>,
    was_hung_up: bool,
}

impl Ending {
    /// Begins, unless it has.
    pub(crate) fn begin(&mut self) {
        self.began.get_or_insert_with(Instant::now);
    }

    /// How long the loop may wait until the next step; `None` without one.
    pub(crate) fn wait(&self) -> Option<Duration> {
        self.began
            .map(|began| (began + GRACE).saturating_duration_since(Instant::now()))
            .map(|left| left.max(Duration::from_millis(10)))
    }

    /// Takes the step that is due.
    // TODO(TERM-5): kill the process group once GRACE is over; on Windows close the console.
    pub(crate) fn press(&mut self, pty: &tty::Pty) {
        if self.began.is_none() || self.was_hung_up {
            return;
        }
        self.was_hung_up = true;
        #[cfg(unix)]
        if let Some(pid) = i32::try_from(pty.child().id())
            .ok()
            .and_then(rustix::process::Pid::from_raw)
        {
            // An error means that it is gone already, which the next event says.
            rustix::process::kill_process(pid, rustix::process::Signal::HUP).ok();
        }
        #[cfg(windows)]
        let _ = pty;
    }
}
