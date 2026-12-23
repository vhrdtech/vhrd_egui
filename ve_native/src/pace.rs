//! Which windows nobody sees, and when the main one runs all the same (PLT-24).
//!
//! winit on Wayland holds a window's redraw until the compositor's frame callback, and a window on a hidden
//! workspace gets none. So a redraw that was asked for and does not come within [`ANSWER`] means hidden, and the
//! first one that comes means seen. [`Pace`] holds these rules without winit or eframe: the handler in `run.rs`
//! tells it the events and carries out its [`Act`]s.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How long a redraw may take to come before its window counts as hidden: some frames of a slow display.
const ANSWER: Duration = Duration::from_millis(150);
/// Granted once more when [`ANSWER`] is over: after a long frame of the app the redraw may be waiting unread.
const GRACE: Duration = Duration::from_millis(20);
/// Between two runs of the app's logic with every window hidden, as eframe has it for minimized windows.
const TICK: Duration = Duration::from_millis(100);
/// The other windows are asked at most this often whether they are seen.
const ASK_EVERY: Duration = Duration::from_millis(500);

/// What the handler has to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act<W> {
    /// Tell eframe whether this window is hidden.
    Occlude(W, bool),
    /// Ask for a redraw of every other window that is seen.
    AskOthers,
    /// Run the main window's frame now: winit holds its redraw.
    DrawMain,
}

/// A deadline that is extended once by [`GRACE`].
#[derive(Clone, Copy, Debug)]
struct Wait {
    until: Instant,
    extended: bool,
}

impl Wait {
    fn new(until: Instant) -> Self {
        Self {
            until,
            extended: false,
        }
    }

    fn is_over(&mut self, now: Instant) -> bool {
        if now < self.until {
            return false;
        }
        if self.extended {
            return true;
        }
        self.until = now + GRACE;
        self.extended = true;
        false
    }
}

/// Another window than the main one.
#[derive(Clone, Copy, Debug, Default)]
struct Other {
    hidden: bool,
    /// Its redraw came since the windows were asked last.
    answered: bool,
}

/// The windows of an app and what is due next; `W` names a window.
#[derive(Debug)]
pub(crate) struct Pace<W> {
    main: W,
    main_hidden: bool,
    /// When the main window wants its next frame.
    main_due: Option<Instant>,
    /// The main window's redraw is waited for.
    main_wait: Option<Wait>,
    main_drawn: Instant,
    others: BTreeMap<W, Other>,
    /// The others were asked and not all of them have answered.
    asked: Option<Wait>,
    asked_last: Instant,
    /// The others were asked in order to pace the hidden main window's next frame.
    pacing: bool,
    /// One of the others was redrawn: its frame is made inside the main window's.
    other_redrawn: bool,
    /// Frames of the main window since the others were asked.
    frames: usize,
}

impl<W: Copy + Ord> Pace<W> {
    pub(crate) fn new(main: W, now: Instant) -> Self {
        Self {
            main,
            main_hidden: false,
            main_due: None,
            main_wait: None,
            main_drawn: now,
            others: BTreeMap::new(),
            asked: None,
            asked_last: now,
            pacing: false,
            other_redrawn: false,
            frames: 0,
        }
    }

    pub(crate) fn main(&self) -> W {
        self.main
    }

    pub(crate) fn is_main_hidden(&self) -> bool {
        self.main_hidden
    }

    /// An event of `window` came: it exists.
    pub(crate) fn seen(&mut self, window: W) {
        if window != self.main {
            self.others.entry(window).or_default();
        }
    }

    pub(crate) fn gone(&mut self, window: W) {
        self.others.remove(&window);
    }

    /// The main window asked for a frame at `when`.
    pub(crate) fn main_wants(&mut self, when: Instant) {
        if self.main_due.is_none_or(|due| when < due) {
            self.main_due = Some(when);
            self.main_wait = Some(Wait::new(when + ANSWER));
        }
    }

    /// The redraw of `window` came, so it is seen; whether it was hidden until now.
    pub(crate) fn redraw(&mut self, window: W) -> bool {
        if window == self.main {
            return std::mem::take(&mut self.main_hidden);
        }
        let other = self.others.entry(window).or_default();
        other.answered = true;
        self.other_redrawn = true;
        std::mem::take(&mut other.hidden)
    }

    /// eframe left the redraw of another window to the main window's frame, which it asked winit for by itself: so
    /// the main window is waited for even when nothing of the app wants its frame.
    pub(crate) fn left_to_main(&mut self, now: Instant) {
        self.other_redrawn = true;
        self.main_wants(now);
    }

    /// `window` is told to close, so its ui has to run even if nobody sees it; whether it was hidden.
    pub(crate) fn close(&mut self, window: W) -> bool {
        if window == self.main {
            return std::mem::take(&mut self.main_hidden);
        }
        let other = self.others.get_mut(&window);
        other.is_some_and(|o| std::mem::take(&mut o.hidden))
    }

    /// The main window's frame ran, with what the other windows draw inside it.
    pub(crate) fn main_drew(&mut self, now: Instant) {
        self.main_due = None;
        self.main_wait = None;
        self.main_drawn = now;
        self.pacing = false;
        self.other_redrawn = false;
        self.frames = self.frames.saturating_add(1);
    }

    /// What is due, in order. Ask again after the acts are carried out.
    pub(crate) fn due(&mut self, now: Instant) -> Vec<Act<W>> {
        let mut acts = Vec::new();
        if !self.main_hidden && self.main_wait.as_mut().is_some_and(|w| w.is_over(now)) {
            self.main_hidden = true;
            acts.push(Act::Occlude(self.main, true));
        }
        self.close_round(now, &mut acts);
        let seen = self.others.values().filter(|o| !o.hidden).count();
        if self.main_hidden {
            let due = self.main_due.is_some_and(|due| due <= now);
            if self.other_redrawn {
                acts.push(Act::DrawMain);
            } else if due && seen == 0 {
                if self.main_drawn + TICK <= now {
                    acts.push(Act::DrawMain);
                }
            } else if due && !self.pacing {
                self.pacing = true;
                self.ask(now, &mut acts);
            }
        }
        // An answer draws the main window once or twice itself: more frames than that mean something moves. So
        // an app at rest is never asked again and stays at rest.
        let moving = self.frames > 4 + 2 * self.others.len();
        if seen > 0 && moving && self.asked.is_none() && self.asked_last + ASK_EVERY <= now {
            self.ask(now, &mut acts);
        }
        acts
    }

    fn ask(&mut self, now: Instant, acts: &mut Vec<Act<W>>) {
        acts.push(Act::AskOthers);
        if self.asked.is_some() {
            return; // the windows that owe an answer keep their deadline
        }
        for other in self.others.values_mut() {
            other.answered = false;
        }
        self.asked = Some(Wait::new(now + ANSWER));
        self.asked_last = now;
        self.frames = 0;
    }

    fn close_round(&mut self, now: Instant, acts: &mut Vec<Act<W>>) {
        let Some(wait) = &mut self.asked else {
            return;
        };
        let owes = |o: &Other| !o.hidden && !o.answered;
        if self.others.values().any(owes) {
            if !wait.is_over(now) {
                return;
            }
            for (window, other) in self.others.iter_mut().filter(|(_, o)| owes(o)) {
                other.hidden = true;
                acts.push(Act::Occlude(*window, true));
            }
        }
        self.asked = None;
        // nobody is left to answer for the main window's frame: `due` asks again, or ticks with all hidden
        self.pacing = false;
    }

    /// When [`Pace::due`] has to be asked again, if no event comes before.
    pub(crate) fn wake(&self) -> Option<Instant> {
        let main = if !self.main_hidden {
            self.main_wait.map(|w| w.until)
        } else if self.others.values().any(|o| !o.hidden) {
            // once asked, the answer or its deadline is what counts
            self.main_due.filter(|_| !self.pacing)
        } else {
            self.main_due.map(|due| due.max(self.main_drawn + TICK))
        };
        main.into_iter().chain(self.asked.map(|w| w.until)).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: u8 = 0;
    const A: u8 = 1;
    const B: u8 = 2;

    /// Lets the time run to each wake until `for_` is over; what was due, with no redraw coming.
    fn run(pace: &mut Pace<u8>, now: &mut Instant, for_: Duration) -> Vec<Act<u8>> {
        let end = *now + for_;
        let mut all = Vec::new();
        loop {
            let acts = pace.due(*now);
            for act in &acts {
                if *act == Act::DrawMain {
                    pace.main_drew(*now);
                    pace.main_wants(*now); // the app moves without end
                }
            }
            let idle = acts.is_empty();
            all.extend(acts);
            if idle {
                match pace.wake().filter(|w| *w <= end) {
                    Some(wake) => *now = wake.max(*now),
                    None => break,
                }
            }
        }
        *now = end;
        all
    }

    fn hidden_main(others: &[u8]) -> (Pace<u8>, Instant) {
        let mut now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        for w in others {
            pace.seen(*w);
        }
        pace.main_wants(now);
        now += ANSWER;
        assert!(pace.due(now).is_empty(), "one grace period first");
        now += GRACE;
        let acts = pace.due(now);
        assert_eq!(acts.first(), Some(&Act::Occlude(MAIN, true)));
        (pace, now)
    }

    #[test]
    fn an_app_at_rest_is_left_alone() {
        let now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.seen(A);
        assert!(pace.due(now + Duration::from_secs(60)).is_empty());
        assert_eq!(pace.wake(), None);
    }

    #[test]
    fn a_redraw_that_comes_keeps_the_main_window_seen() {
        let now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.main_wants(now);
        assert!(!pace.redraw(MAIN));
        pace.main_drew(now);
        assert!(pace.due(now + ANSWER * 3).is_empty());
    }

    #[test]
    fn with_every_window_hidden_the_logic_ticks_slowly() {
        let (mut pace, mut now) = hidden_main(&[]);
        let acts = run(&mut pace, &mut now, Duration::from_secs(1));
        let draws = acts.iter().filter(|a| **a == Act::DrawMain).count();
        assert!((9..=11).contains(&draws), "{draws} ticks in a second");
    }

    #[test]
    fn a_seen_window_paces_the_hidden_main_one() {
        let (mut pace, now) = hidden_main(&[A]);
        assert!(!pace.redraw(A), "seen all along");
        assert_eq!(pace.due(now), [Act::DrawMain]);
        pace.main_drew(now);
        assert!(pace.due(now).is_empty(), "nothing wants a frame");
        pace.main_wants(now);
        assert_eq!(pace.due(now), [Act::AskOthers]);
        assert!(pace.due(now).is_empty(), "asked once a frame");
        pace.redraw(A);
        assert_eq!(pace.due(now), [Act::DrawMain]);
    }

    #[test]
    fn a_window_seen_finds_the_main_one_hidden_at_rest() {
        let mut now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.main_drew(now);
        assert!(!pace.redraw(A));
        pace.left_to_main(now);
        let acts = run(&mut pace, &mut now, ANSWER + GRACE);
        assert_eq!(acts[..2], [Act::Occlude(MAIN, true), Act::DrawMain]);
    }

    /// The round that finds B hidden was also to pace the main window, and A, which had answered it before, is
    /// hidden by now.
    #[test]
    fn the_logic_goes_on_when_the_last_windows_hide_one_after_the_other() {
        let (mut pace, mut now) = hidden_main(&[A, B]);
        pace.redraw(A);
        assert_eq!(pace.due(now), [Act::DrawMain]);
        pace.main_drew(now);
        pace.main_wants(now);
        let acts = run(&mut pace, &mut now, Duration::from_secs(2));
        assert!(acts.contains(&Act::Occlude(A, true)), "{acts:?}");
        assert!(acts.contains(&Act::Occlude(B, true)), "{acts:?}");
        let draws = acts.iter().filter(|a| **a == Act::DrawMain).count();
        assert!((10..=20).contains(&draws), "{draws} ticks in two seconds");
    }

    #[test]
    fn a_window_that_does_not_answer_is_hidden_and_comes_back() {
        let (mut pace, mut now) = hidden_main(&[A, B]);
        pace.redraw(A);
        let acts = run(&mut pace, &mut now, ANSWER + GRACE);
        assert!(acts.contains(&Act::Occlude(B, true)), "{acts:?}");
        assert!(!acts.contains(&Act::Occlude(A, true)), "{acts:?}");
        assert!(pace.redraw(B), "it was hidden and is seen again");
        assert!(!pace.redraw(B));
    }

    #[test]
    fn windows_are_asked_only_while_the_main_one_moves() {
        let mut now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.seen(A);
        now += ASK_EVERY;
        for _ in 0..6 {
            pace.main_drew(now);
        }
        assert!(pace.due(now).is_empty(), "as many as an answer makes");
        pace.main_drew(now);
        assert_eq!(pace.due(now), [Act::AskOthers]);
    }

    #[test]
    fn a_hidden_window_told_to_close_counts_as_seen() {
        let (mut pace, _) = hidden_main(&[]);
        assert!(pace.close(MAIN));
        assert!(!pace.is_main_hidden());
        assert!(!pace.close(MAIN));
    }
}
