//! A panel's reads and commands, run from its frames.

use super::{Calls, Full, Refresh};
use std::future::Future;
use std::time::Duration;

/// What makes a [`Feed`]'s next read due: [`Refresh`], a timer, or the app's own (a change feed, a device event).
///
/// The feed calls [`start`](Self::start) once per frame and runs one read at a time.
pub trait Trigger {
    /// Whether a read starts now. After `true` no other read starts until [`done`](Self::done). Asks `ctx` for the
    /// frame in which the next read is due.
    fn start(&mut self, ctx: &egui::Context) -> bool;

    /// The read ended, with its answer or without.
    fn done(&mut self, ctx: &egui::Context);

    /// A command the feed sent finished. A trigger that learns of its effect some other way does nothing.
    fn answered(&mut self, ctx: &egui::Context);

    /// The next read is due `after` from now at the latest, for what ends at a time without anything else telling.
    fn read_within(&mut self, ctx: &egui::Context, after: Duration);
}

/// A panel's reads and commands, run from its frames without blocking; both give a `T`.
///
/// The reads run one at a time when the [`Trigger`] says so; the commands wait apart from them, so commands that
/// wait never keep a read from starting. A finished command tells the trigger, which with [`Refresh`] reads again
/// at once. See [the module](super) for an example.
pub struct Feed<T, G = Refresh> {
    trigger: G,
    /// The read on its way.
    reading: Calls<T>,
    commands: Calls<T>,
}

impl<T> Feed<T, Refresh> {
    /// A feed that reads in the first frame, then each `period`.
    pub fn new(period: Duration) -> Self {
        Self::with_trigger(Refresh::new(period))
    }
}

impl<T, G: Trigger> Feed<T, G> {
    /// A feed that reads when `trigger` says so; at most [`CALLS_MAX`](super::CALLS_MAX) commands wait at once.
    pub fn with_trigger(trigger: G) -> Self {
        Self {
            trigger,
            reading: Calls::with_max(1),
            commands: Calls::new(),
        }
    }

    /// At most `max` commands wait at once.
    #[must_use]
    pub fn with_commands_max(mut self, max: usize) -> Self {
        self.commands = Calls::with_max(max);
        self
    }

    /// The trigger, to ask it what it knows (why a change feed is not followed, ...).
    pub fn trigger(&self) -> &G {
        &self.trigger
    }

    /// The commands waiting for their answers: [`Calls::is_full`] says when one more would be refused.
    pub fn commands(&self) -> &Calls<T> {
        &self.commands
    }

    /// Has the next read start `after` from now at the latest, for what ends at a time without a change.
    pub fn read_within(&mut self, ctx: &egui::Context, after: Duration) {
        self.trigger.read_within(ctx, after);
    }

    /// Starts the read `read` makes when one is due, and returns what the finished reads and commands gave, the
    /// read first. Call it once per frame, before drawing.
    pub fn poll<R>(&mut self, ctx: &egui::Context, read: impl FnOnce() -> R) -> Vec<T>
    where
        R: Future<Output = T> + Send + 'static,
    {
        if self.trigger.start(ctx) && self.reading.start(read()).is_err() {
            self.trigger.done(ctx);
        }
        let mut done = self.reading.poll(ctx);
        if !done.is_empty() {
            self.trigger.done(ctx);
        }
        let answers = self.commands.poll(ctx);
        if !answers.is_empty() {
            self.trigger.answered(ctx);
        }
        done.extend(answers);
        done
    }

    /// Sends `command`; the next [`Self::poll`] runs it.
    ///
    /// # Errors
    ///
    /// [`Full`] when as many commands wait as may; this one is not sent.
    pub fn send(&mut self, command: impl Future<Output = T> + Send + 'static) -> Result<(), Full> {
        self.commands.start(command)
    }
}
