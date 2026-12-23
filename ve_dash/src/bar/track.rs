//! Jobs and messages: handles any thread can use, with an injectable clock so time left and message age
//! can be tested without the wall clock.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use egui::Context;
use ve_basics::Repainter;
use ve_theme::Tone;

/// Seconds since some fixed start, from any thread. The default is a monotonic wall clock; tests pass their own.
pub type Clock = Arc<dyn Fn() -> f32 + Send + Sync>;

/// How many messages [`Messages`] keeps by default; the oldest go first.
pub const MESSAGES_MAX: usize = 1000;

/// The monotonic wall clock, in seconds since its creation.
pub fn wall_clock() -> Clock {
    // web_time::Instant is std's on native and Performance.now() on the web, but clippy sees std's path.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(
            clippy::disallowed_methods,
            reason = "web_time::Instant::now is the sanctioned clock; clippy sees std's path on native only"
        )
    )]
    let start = web_time::Instant::now();
    Arc::new(move || start.elapsed().as_secs_f32())
}

/// Wakes the UI when a handle changes: the bar hands a repainter of its context over on every frame.
#[derive(Default)]
pub(super) struct Notifier(Mutex<Option<Repainter>>);

impl Notifier {
    pub(super) fn attach(&self, ctx: &Context) {
        *lock(&self.0) = Some(Repainter::new(ctx.clone()));
    }
    fn wake(&self) {
        if let Some(repainter) = lock(&self.0).as_ref() {
            repainter.repaint();
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct JobShared {
    name: String,
    /// `f32` bits; NaN: no end known.
    fraction: AtomicU32,
    cancel: AtomicBool,
    /// `Some(reason)`: the job cannot be cancelled, and why; `None`: it can (the default).
    no_cancel: Mutex<Option<String>>,
    done: AtomicBool,
    started: f32,
    notify: Arc<Notifier>,
}

/// Background jobs, shared between the threads that run them and the bar that shows them. Cloning shares.
///
/// A change wakes the window while a [`ve_basics::RepaintOwner`] of its context lives: a shell has one, a host that
/// draws the bar without a shell keeps its own.
#[derive(Clone)]
pub struct Jobs {
    list: Arc<Mutex<Vec<Arc<JobShared>>>>,
    pub(super) notify: Arc<Notifier>,
    clock: Clock,
}

impl Default for Jobs {
    fn default() -> Self {
        Self::with_clock(wall_clock())
    }
}

/// One running job. Dropping it finishes it.
pub struct Job {
    shared: Arc<JobShared>,
}

/// A running job as the bar sees it.
pub(super) struct JobView {
    pub name: String,
    pub fraction: Option<f32>,
    pub elapsed: f32,
    /// `Some(reason)`: it cannot be cancelled, and why.
    pub no_cancel: Option<String>,
    job: Arc<JobShared>,
}

/// Below this progress no time left is shown: the estimate would be noise.
const ETA_MIN_FRACTION: f32 = 0.02;

impl JobView {
    pub(super) fn cancel(&self) {
        self.job.cancel.store(true, Ordering::Relaxed);
    }

    /// Time left, in words, when the fraction and the elapsed time make it worth a guess.
    pub(super) fn eta(&self) -> Option<String> {
        match self.fraction {
            Some(f) if f > ETA_MIN_FRACTION && self.elapsed > 0.0 => {
                Some(eta_text(self.elapsed * (1.0 - f) / f))
            }
            _ => None,
        }
    }
}

impl Jobs {
    /// Jobs timed by `clock`.
    pub fn with_clock(clock: Clock) -> Self {
        Self {
            list: Arc::default(),
            notify: Arc::default(),
            clock,
        }
    }

    /// Start a job with no end known yet; [`Job::set`] gives it a fraction.
    pub fn start(&self, name: impl Into<String>) -> Job {
        let shared = Arc::new(JobShared {
            name: name.into(),
            fraction: AtomicU32::new(f32::NAN.to_bits()),
            cancel: AtomicBool::new(false),
            no_cancel: Mutex::new(None),
            done: AtomicBool::new(false),
            started: (self.clock)(),
            notify: self.notify.clone(),
        });
        lock(&self.list).push(shared.clone());
        self.notify.wake();
        Job { shared }
    }

    /// How many jobs run.
    pub fn len(&self) -> usize {
        lock(&self.list)
            .iter()
            .filter(|j| !j.done.load(Ordering::Relaxed))
            .count()
    }

    /// No job runs.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(super) fn views(&self) -> Vec<JobView> {
        let now = (self.clock)();
        let mut list = lock(&self.list);
        list.retain(|j| !j.done.load(Ordering::Relaxed));
        list.iter()
            .map(|j| {
                let f = f32::from_bits(j.fraction.load(Ordering::Relaxed));
                JobView {
                    name: j.name.clone(),
                    fraction: (!f.is_nan()).then_some(f.clamp(0.0, 1.0)),
                    elapsed: now - j.started,
                    no_cancel: lock(&j.no_cancel).clone(),
                    job: j.clone(),
                }
            })
            .collect()
    }
}

impl Job {
    /// Progress, 0 to 1.
    pub fn set(&self, fraction: f32) {
        self.shared
            .fraction
            .store(fraction.to_bits(), Ordering::Relaxed);
        self.shared.notify.wake();
    }

    /// Whether the person asked to cancel (the popover's button); the job stops itself and drops the handle.
    pub fn cancelled(&self) -> bool {
        self.shared.cancel.load(Ordering::Relaxed)
    }

    /// This job cannot be stopped once started: the popover shows its progress with no Cancel, `reason` in its
    /// tooltip instead.
    pub fn uncancellable(self, reason: impl Into<String>) -> Self {
        *lock(&self.shared.no_cancel) = Some(reason.into());
        self.shared.notify.wake();
        self
    }

    /// Done: the item goes. Dropping the handle does the same.
    pub fn finish(self) {}
}

impl Drop for Job {
    fn drop(&mut self) {
        self.shared.done.store(true, Ordering::Relaxed);
        self.shared.notify.wake();
    }
}

/// An action offered on a message ("Go to item"): `id` comes back as `BarOutput::action`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageAction {
    /// The button's words.
    pub label: String,
    /// What the app gets back.
    pub id: String,
}

/// One entry of the session's message history.
#[derive(Clone, Debug)]
pub struct Message {
    /// [`Tone::Crit`] counts as an error, [`Tone::Warn`] as a warning.
    pub tone: Tone,
    /// The message.
    pub text: String,
    /// An action on offer.
    pub action: Option<MessageAction>,
    pub(super) at: f32,
}

impl Message {
    /// A message in `tone`.
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            tone,
            text: text.into(),
            action: None,
            at: 0.0,
        }
    }

    /// The action on offer: a label and the id handed back when it is clicked.
    pub fn action(mut self, label: impl Into<String>, id: impl Into<String>) -> Self {
        self.action = Some(MessageAction {
            label: label.into(),
            id: id.into(),
        });
        self
    }
}

/// What the bar shows of the history without copying it.
pub(super) struct Summary {
    pub errors: usize,
    pub warnings: usize,
    pub newest: Option<Message>,
}

/// The session's messages; any thread may push. Cloning shares. Keeps the newest [`MESSAGES_MAX`].
#[derive(Clone)]
pub struct Messages {
    list: Arc<Mutex<Vec<Message>>>,
    pub(super) notify: Arc<Notifier>,
    clock: Clock,
    limit: usize,
}

impl Default for Messages {
    fn default() -> Self {
        Self::with_clock(wall_clock())
    }
}

impl Messages {
    /// Messages stamped by `clock`.
    pub fn with_clock(clock: Clock) -> Self {
        Self {
            list: Arc::default(),
            notify: Arc::default(),
            clock,
            limit: MESSAGES_MAX,
        }
    }

    /// Keep at most `limit` messages (at least one).
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    /// Add a message, stamped now; the oldest go when the limit is reached.
    pub fn push(&self, mut message: Message) {
        message.at = (self.clock)();
        let mut list = lock(&self.list);
        list.push(message);
        let over = list.len().saturating_sub(self.limit);
        list.drain(..over);
        drop(list);
        self.notify.wake();
    }

    /// Forget every message.
    pub fn clear(&self) {
        lock(&self.list).clear();
        self.notify.wake();
    }

    /// How many messages.
    pub fn len(&self) -> usize {
        lock(&self.list).len()
    }

    /// No message yet.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(super) fn summary(&self) -> Summary {
        let list = lock(&self.list);
        Summary {
            errors: list.iter().filter(|m| m.tone == Tone::Crit).count(),
            warnings: list.iter().filter(|m| m.tone == Tone::Warn).count(),
            newest: list.last().cloned(),
        }
    }

    /// The history, newest first, with each message's age in seconds.
    pub(super) fn history(&self) -> Vec<(Message, f32)> {
        let now = (self.clock)();
        lock(&self.list)
            .iter()
            .rev()
            .map(|m| (m.clone(), (now - m.at).max(0.0)))
            .collect()
    }
}

/// "12 s left", "3 min left", "1 h 5 min left"; under a second "under 1 s left".
pub(super) fn eta_text(secs: f32) -> String {
    let s = secs.max(0.0).round() as u64;
    match s {
        0 => "under 1 s left".to_owned(),
        1..=59 => format!("{s} s left"),
        60..=3599 => format!("{} min left", s.div_ceil(60)),
        _ => format!("{} h {} min left", s / 3600, (s % 3600).div_ceil(60)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manual() -> (Arc<AtomicU32>, Clock) {
        let t = Arc::new(AtomicU32::new(0f32.to_bits()));
        let t2 = t.clone();
        (
            t,
            Arc::new(move || f32::from_bits(t2.load(Ordering::Relaxed))),
        )
    }

    #[test]
    fn jobs_come_and_go_with_their_handles() {
        let jobs = Jobs::default();
        let a = jobs.start("a");
        let b = jobs.start("b");
        assert_eq!(jobs.len(), 2);
        a.set(0.5);
        drop(b);
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs.views()[0].fraction, Some(0.5));
        a.finish();
        assert!(jobs.is_empty());
    }

    #[test]
    fn uncancellable_keeps_the_reason() {
        let jobs = Jobs::default();
        let a = jobs.start("a");
        let b = jobs.start("b").uncancellable("cannot be interrupted");
        assert_eq!(jobs.views()[0].no_cancel, None);
        assert_eq!(
            jobs.views()[1].no_cancel.as_deref(),
            Some("cannot be interrupted")
        );
        drop((a, b));
    }

    #[test]
    fn elapsed_follows_the_injected_clock() {
        let (t, clock) = manual();
        let jobs = Jobs::with_clock(clock.clone());
        let _j = jobs.start("a");
        t.store(30f32.to_bits(), Ordering::Relaxed);
        assert_eq!(jobs.views()[0].elapsed, 30.0);
        let msgs = Messages::with_clock(clock);
        msgs.push(Message::new(Tone::Warn, "w"));
        t.store(45f32.to_bits(), Ordering::Relaxed);
        assert_eq!(msgs.history()[0].1, 15.0);
    }

    #[test]
    fn messages_are_bounded_and_the_oldest_go() {
        let msgs = Messages::default().limit(3);
        for i in 0..10 {
            msgs.push(Message::new(Tone::Neutral, format!("m{i}")));
        }
        assert_eq!(msgs.len(), 3);
        assert_eq!(msgs.summary().newest.unwrap().text, "m9");
        assert_eq!(msgs.history()[2].0.text, "m7");
    }

    #[test]
    fn eta_reads_in_words() {
        assert_eq!(eta_text(0.2), "under 1 s left");
        assert_eq!(eta_text(12.0), "12 s left");
        assert_eq!(eta_text(61.0), "2 min left");
        assert_eq!(eta_text(3700.0), "1 h 2 min left");
    }
}
