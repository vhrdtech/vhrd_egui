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
    /// Its cause still lasts: it counts, seen or not.
    lasting: bool,
    pub(super) at: f32,
}

impl Message {
    /// A message in `tone`.
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            tone,
            text: text.into(),
            action: None,
            lasting: false,
            at: 0.0,
        }
    }

    /// Its cause still lasts, such as a question that waits for an answer: the bar counts it, seen or not, until its
    /// [`MessageHandle`] changes or withdraws it.
    pub fn lasting(mut self) -> Self {
        self.lasting = true;
        self
    }

    /// A warning or an error: what the bar counts.
    fn is_trouble(&self) -> bool {
        matches!(self.tone, Tone::Warn | Tone::Crit)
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
    /// The errors that count: not seen yet, or lasting.
    pub errors: usize,
    /// The warnings that count.
    pub warnings: usize,
    pub newest: Option<Newest>,
}

/// The newest message, as the bar shows it beside the counts.
pub(super) struct Newest {
    pub text: String,
    /// Its tone; neutral for a warning or an error that no longer counts.
    pub tone: Tone,
}

/// One text of one message: a change of the message makes a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Version {
    /// The message, in the order they came.
    pub id: u64,
    text: u64,
}

/// A message as the list shows it.
pub(super) struct Row {
    pub version: Version,
    pub message: Message,
    /// Its age in seconds.
    pub age: f32,
    /// A warning or an error whose row was not on screen yet.
    pub unseen: bool,
}

struct Entry {
    version: Version,
    message: Message,
    seen: bool,
}

impl Entry {
    fn is_unseen(&self) -> bool {
        self.message.is_trouble() && !self.seen
    }

    fn counts(&self) -> bool {
        self.message.is_trouble() && (self.message.lasting || !self.seen)
    }
}

/// The messages by rising id, and the last number given to a message or a text of one.
#[derive(Default)]
struct Log {
    entries: Vec<Entry>,
    last: u64,
}

impl Log {
    fn number(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    fn place(&self, id: u64) -> Option<usize> {
        self.entries
            .binary_search_by_key(&id, |e| e.version.id)
            .ok()
    }

    /// Lets the oldest go down to `limit`; a lasting one only when nothing else is left.
    fn trim(&mut self, limit: usize) {
        while self.entries.len() > limit {
            let oldest = self.entries.iter().position(|e| !e.message.lasting);
            self.entries.remove(oldest.unwrap_or(0));
        }
    }
}

/// The session's messages; any thread may push. Cloning shares. Keeps the newest [`MESSAGES_MAX`].
///
/// The bar counts the warnings and errors the person has not seen: a message is seen once its row was on screen in
/// the open list. A [`Message::lasting`] one counts until its [`MessageHandle`] ends it.
#[derive(Clone)]
pub struct Messages {
    log: Arc<Mutex<Log>>,
    pub(super) notify: Arc<Notifier>,
    clock: Clock,
    limit: usize,
}

/// One message pushed to [`Messages`], to change or withdraw it. Dropping the handle leaves the message as it is.
#[derive(Clone)]
pub struct MessageHandle {
    id: u64,
    log: Arc<Mutex<Log>>,
    notify: Arc<Notifier>,
}

impl MessageHandle {
    /// Puts `message` in its place, with the age it had: how its cause ended, for one. As a warning or an error it
    /// is new to the person, so it counts again. Nothing happens when the history no longer holds it.
    pub fn change(&self, mut message: Message) {
        let mut log = lock(&self.log);
        let Some(place) = log.place(self.id) else {
            return;
        };
        let text = log.number();
        let entry = &mut log.entries[place];
        message.at = entry.message.at;
        entry.message = message;
        entry.version.text = text;
        entry.seen = false;
        drop(log);
        self.notify.wake();
    }

    /// Takes the message out of the history.
    pub fn withdraw(self) {
        let mut log = lock(&self.log);
        let Some(place) = log.place(self.id) else {
            return;
        };
        log.entries.remove(place);
        drop(log);
        self.notify.wake();
    }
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
            log: Arc::default(),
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

    /// Add a message, stamped now; the oldest go when the limit is reached. The answer changes or withdraws it later;
    /// one that stays as it is needs none.
    pub fn push(&self, mut message: Message) -> MessageHandle {
        message.at = (self.clock)();
        let mut log = lock(&self.log);
        let id = log.number();
        log.entries.push(Entry {
            version: Version { id, text: id },
            message,
            seen: false,
        });
        log.trim(self.limit);
        drop(log);
        self.notify.wake();
        MessageHandle {
            id,
            log: self.log.clone(),
            notify: self.notify.clone(),
        }
    }

    /// Forget every message.
    pub fn clear(&self) {
        lock(&self.log).entries.clear();
        self.notify.wake();
    }

    /// How many messages.
    pub fn len(&self) -> usize {
        lock(&self.log).entries.len()
    }

    /// No message yet.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(super) fn summary(&self) -> Summary {
        let log = lock(&self.log);
        let count = |tone: Tone| {
            let of_tone = log.entries.iter().filter(|e| e.message.tone == tone);
            of_tone.filter(|e| e.counts()).count()
        };
        Summary {
            errors: count(Tone::Crit),
            warnings: count(Tone::Warn),
            newest: log.entries.last().map(|e| Newest {
                text: e.message.text.clone(),
                tone: if e.message.is_trouble() && !e.counts() {
                    Tone::Neutral
                } else {
                    e.message.tone
                },
            }),
        }
    }

    /// Whether a warning or an error was not on screen in the list yet.
    pub(super) fn has_unseen(&self) -> bool {
        lock(&self.log).entries.iter().any(Entry::is_unseen)
    }

    /// The rows of `versions` were on screen: each counts as seen, unless it changed meanwhile.
    pub(super) fn mark_seen(&self, versions: &[Version]) {
        let mut log = lock(&self.log);
        for version in versions {
            if let Some(place) = log.place(version.id)
                && log.entries[place].version == *version
            {
                log.entries[place].seen = true;
            }
        }
    }

    /// The history, newest first.
    pub(super) fn history(&self) -> Vec<Row> {
        let now = (self.clock)();
        let log = lock(&self.log);
        let rows = log.entries.iter().rev().map(|e| Row {
            version: e.version,
            message: e.message.clone(),
            age: (now - e.message.at).max(0.0),
            unseen: e.is_unseen(),
        });
        rows.collect()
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
        assert_eq!(msgs.history()[0].age, 15.0);
    }

    #[test]
    fn messages_are_bounded_and_the_oldest_go() {
        let msgs = Messages::default().limit(3);
        for i in 0..10 {
            msgs.push(Message::new(Tone::Neutral, format!("m{i}")));
        }
        assert_eq!(msgs.len(), 3);
        assert_eq!(msgs.summary().newest.unwrap().text, "m9");
        assert_eq!(msgs.history()[2].message.text, "m7");
    }

    /// The errors and warnings that count.
    fn counts(msgs: &Messages) -> (usize, usize) {
        let summary = msgs.summary();
        (summary.errors, summary.warnings)
    }

    #[test]
    fn a_seen_message_stops_counting_and_stays() {
        let msgs = Messages::default();
        msgs.push(Message::new(Tone::Crit, "e"));
        msgs.push(Message::new(Tone::Warn, "w"));
        msgs.push(Message::new(Tone::Neutral, "n"));
        assert_eq!(counts(&msgs), (1, 1));
        let warning = msgs.history()[1].version;
        msgs.mark_seen(&[warning]);
        assert_eq!(counts(&msgs), (1, 0));
        assert_eq!(msgs.len(), 3);
    }

    #[test]
    fn a_lasting_message_counts_until_its_handle_ends_it() {
        let msgs = Messages::default();
        let waits = msgs.push(Message::new(Tone::Warn, "waits").lasting());
        msgs.mark_seen(&[msgs.history()[0].version]);
        assert!(!msgs.has_unseen());
        assert_eq!(counts(&msgs), (0, 1));
        waits.change(Message::new(Tone::Neutral, "approved"));
        assert_eq!(counts(&msgs), (0, 0));
        assert_eq!(msgs.history()[0].message.text, "approved");
        waits.withdraw();
        assert!(msgs.is_empty());
    }

    #[test]
    fn a_change_keeps_the_age_and_counts_again() {
        let (t, clock) = manual();
        let msgs = Messages::with_clock(clock);
        let handle = msgs.push(Message::new(Tone::Warn, "one"));
        let shown = msgs.history()[0].version;
        t.store(20f32.to_bits(), Ordering::Relaxed);
        handle.change(Message::new(Tone::Warn, "two"));
        assert_eq!(msgs.history()[0].age, 20.0);
        msgs.mark_seen(&[shown]);
        assert_eq!(counts(&msgs), (0, 1), "only the old text was on screen");
        msgs.mark_seen(&[msgs.history()[0].version]);
        assert_eq!(counts(&msgs), (0, 0));
    }

    #[test]
    fn the_limit_spares_a_lasting_message_and_a_late_handle_does_nothing() {
        let msgs = Messages::default().limit(2);
        let gone = msgs.push(Message::new(Tone::Warn, "gone"));
        msgs.push(Message::new(Tone::Warn, "waits").lasting());
        msgs.push(Message::new(Tone::Neutral, "a"));
        msgs.push(Message::new(Tone::Neutral, "b"));
        gone.change(Message::new(Tone::Crit, "back"));
        let texts: Vec<String> = msgs.history().into_iter().map(|r| r.message.text).collect();
        assert_eq!(texts, ["b", "waits"]);
        gone.withdraw();
        assert_eq!(msgs.len(), 2);
    }

    #[test]
    fn eta_reads_in_words() {
        assert_eq!(eta_text(0.2), "under 1 s left");
        assert_eq!(eta_text(12.0), "12 s left");
        assert_eq!(eta_text(61.0), "2 min left");
        assert_eq!(eta_text(3700.0), "1 h 2 min left");
    }
}
