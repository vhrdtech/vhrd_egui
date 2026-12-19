//! A panel's reads and commands as promises.

use super::{COMMANDS_MAX, Full, Refresh};
use im_promise::{Failure, Promise};
use std::time::Duration;

/// What makes a [`Feed`]'s next read due: [`Refresh`], a timer, or the app's own (a change feed, a device event).
///
/// The feed asks [`start`](Self::start) once per frame while no read runs, and runs one read at a time.
pub trait Trigger {
    /// Whether a read starts now. After `true` no other read starts until [`done`](Self::done). Asks `ctx` for the
    /// frame in which the next read is due.
    fn start(&mut self, ctx: &egui::Context) -> bool;

    /// The read ended, with its answer or without. A read that Retry runs again ends once more.
    fn done(&mut self, ctx: &egui::Context);

    /// A command the feed sent finished. A trigger that learns of its effect some other way does nothing.
    fn answered(&mut self, ctx: &egui::Context);

    /// The next read is due `after` from now at the latest, for what ends at a time without anything else telling.
    fn read_within(&mut self, ctx: &egui::Context, after: Duration);
}

/// The read a feed made last: the promise, and whether its trigger heard that it failed.
struct Reading<T, E> {
    promise: Promise<T, E>,
    told: bool,
}

/// A panel's reads and commands, each a [`Promise`] of a `T` or a failure with an `E`.
///
/// The reads run one at a time when the [`Trigger`] says so; the commands wait apart from them, so commands that
/// wait never keep a read from starting. A finished command tells the trigger, which with [`Refresh`] reads again
/// at once. A failed read stays on the feed with its failure ([`Self::read_failure`]) until the next read or a
/// Retry ([`super::status`] on [`Self::reading_mut`]). See [the module](super) for an example.
pub struct Feed<T, E, G = Refresh> {
    trigger: G,
    reading: Option<Reading<T, E>>,
    commands: Vec<Promise<T, E>>,
    commands_max: usize,
}

impl<T, E> Feed<T, E, Refresh> {
    /// A feed that reads in the first frame, then each `period`.
    pub fn new(period: Duration) -> Self {
        Self::with_trigger(Refresh::new(period))
    }
}

impl<T, E, G: Trigger> Feed<T, E, G> {
    /// A feed that reads when `trigger` says so; at most [`COMMANDS_MAX`] commands wait at once.
    pub fn with_trigger(trigger: G) -> Self {
        Self {
            trigger,
            reading: None,
            commands: Vec::new(),
            commands_max: COMMANDS_MAX,
        }
    }

    /// At most `max` commands wait at once.
    #[must_use]
    pub fn with_commands_max(mut self, max: usize) -> Self {
        self.commands_max = max;
        self
    }

    /// The trigger, to ask it what it knows (why a change feed is not followed, ...).
    pub fn trigger(&self) -> &G {
        &self.trigger
    }

    /// Has the next read start `after` from now at the latest, for what ends at a time without a change.
    pub fn read_within(&mut self, ctx: &egui::Context, after: Duration) {
        self.trigger.read_within(ctx, after);
    }

    /// The last read's promise: running, failed, or empty once its value was given out. For [`super::status`].
    pub fn reading_mut(&mut self) -> Option<&mut Promise<T, E>> {
        self.reading.as_mut().map(|reading| &mut reading.promise)
    }

    /// Why the last read failed; kept until the next read starts or a Retry runs it again.
    pub fn read_failure(&self) -> Option<&Failure<E>> {
        self.reading.as_ref()?.promise.peek_error()
    }

    /// The commands waiting for their answers, oldest first.
    pub fn commands_mut(&mut self) -> &mut [Promise<T, E>] {
        &mut self.commands
    }

    /// How many commands wait for their answers.
    pub fn commands_waiting(&self) -> usize {
        self.commands.len()
    }

    /// Whether one more command would be refused; say why beside the control that would send it.
    pub fn is_full(&self) -> bool {
        self.commands.len() >= self.commands_max
    }

    /// Starts the read `read` makes when one is due and none runs, and returns what the finished reads gave and
    /// how the finished commands ended, the read first, then the commands in the order they were sent. A failed
    /// read is not among them: it stays on [`Self::read_failure`]. Call it once per frame, before drawing.
    pub fn poll(
        &mut self,
        ctx: &egui::Context,
        read: impl FnOnce() -> Promise<T, E>,
    ) -> Vec<Result<T, Failure<E>>> {
        let running = self
            .reading
            .as_mut()
            .is_some_and(|reading| reading.promise.is_waiting());
        if !running && self.trigger.start(ctx) {
            self.reading = Some(Reading {
                promise: read(),
                told: false,
            });
        }
        let mut done = Vec::new();
        if let Some(reading) = &mut self.reading {
            // A Retry can run the read again and answer between two polls: an answer is told whenever it is there.
            if let Some(value) = reading.promise.take_ready() {
                self.trigger.done(ctx);
                done.push(Ok(value));
            } else if reading.promise.is_waiting() {
                reading.told = false;
            } else if reading.promise.is_err() && !reading.told {
                reading.told = true;
                self.trigger.done(ctx);
            }
        }
        let before = done.len();
        self.commands.retain_mut(|command| {
            if command.is_waiting() {
                return true;
            }
            done.extend(command.take());
            false
        });
        if done.len() > before {
            self.trigger.answered(ctx);
        }
        done
    }

    /// Sends the command `make` makes; the next [`Self::poll`] gives how it ended.
    ///
    /// # Errors
    ///
    /// [`Full`] when as many commands wait as may; `make` is not called, so nothing is sent.
    pub fn send(&mut self, make: impl FnOnce() -> Promise<T, E>) -> Result<(), Full> {
        if self.is_full() {
            return Err(Full {
                max: self.commands_max,
            });
        }
        self.commands.push(make());
        Ok(())
    }
}
