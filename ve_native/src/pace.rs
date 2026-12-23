//! Which windows nobody sees, which may be painted, and when the main one runs all the same (PLT-24).
//!
//! A painted window gets a frame callback from the compositor once the frame is on the display; a hidden one gets
//! none. Until it comes the window is not painted again: taking its next image or presenting it may block the event
//! loop, on OpenGL for as long as the window stays hidden. winit holds a window's redraw until the callback, so the
//! redraw is the sign. One that does not come within [`ANSWER`] means hidden, and the first one that comes means
//! seen. [`Pace`] holds these rules without winit or eframe: the handler in `run.rs` tells it the events and carries
//! out its [`Act`]s.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How long a redraw may take to come before its window counts as hidden: some frames of a slow display.
pub(crate) const ANSWER: Duration = Duration::from_millis(150);
/// Granted once more when [`ANSWER`] is over: after a long frame of the app the redraw may be waiting unread.
pub(crate) const GRACE: Duration = Duration::from_millis(20);
/// Between two runs of the app's logic with every window hidden, as eframe has it for minimized windows.
pub(crate) const TICK: Duration = Duration::from_millis(100);

/// What the handler has to do with the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// Tell eframe that it is hidden.
    Hide,
    /// Ask winit for its redraw: another window waits to be drawn inside its frame.
    Ask,
    /// Run its frame now.
    Draw,
}

/// A deadline that is extended once by [`GRACE`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wait {
    pub(crate) until: Instant,
    extended: bool,
}

impl Wait {
    pub(crate) fn new(until: Instant) -> Self {
        Self {
            until,
            extended: false,
        }
    }

    pub(crate) fn is_over(&mut self, now: Instant) -> bool {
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

/// Another window than the main one, drawn inside the main one's frame.
#[derive(Clone, Copy, Debug)]
enum Other {
    /// Its last frame was shown: it may be painted.
    Ready,
    /// Painted, and the frame callback is still out.
    Out(Wait),
    /// The callback did not come.
    Hidden,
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
    /// The main window's redraw came: it is drawn once every event that came with it is read, so that the windows
    /// redrawn along with it are painted in the same frame.
    main_redraw: bool,
    main_asked: bool,
    main_drawn: Instant,
    others: BTreeMap<W, Other>,
    /// When one of the others wants its next frame.
    others_due: Option<Instant>,
}

fn sooner(due: &mut Option<Instant>, when: Instant) -> bool {
    let is_sooner = due.is_none_or(|due| when < due);
    if is_sooner {
        *due = Some(when);
    }
    is_sooner
}

impl<W: Copy + Ord> Pace<W> {
    pub(crate) fn new(main: W, now: Instant) -> Self {
        Self {
            main,
            main_hidden: false,
            main_due: None,
            main_wait: None,
            main_redraw: false,
            main_asked: false,
            main_drawn: now,
            others: BTreeMap::new(),
            others_due: None,
        }
    }

    pub(crate) fn main(&self) -> W {
        self.main
    }

    pub(crate) fn is_main_hidden(&self) -> bool {
        self.main_hidden
    }

    /// An event of `window` came: it exists, and eframe paints a window when it makes it.
    pub(crate) fn seen(&mut self, window: W, now: Instant) {
        if window != self.main {
            let out = Other::Out(Wait::new(now + ANSWER));
            self.others.entry(window).or_insert(out);
        }
    }

    pub(crate) fn gone(&mut self, window: W) {
        self.others.remove(&window);
    }

    /// The main window asked for a frame at `when`.
    pub(crate) fn main_wants(&mut self, when: Instant) {
        if sooner(&mut self.main_due, when) {
            self.main_wait = Some(Wait::new(when + ANSWER));
        }
    }

    /// One of the others asked for a frame at `when`, or has input to handle.
    pub(crate) fn others_want(&mut self, when: Instant) {
        sooner(&mut self.others_due, when);
    }

    /// The redraw of `window` came, so its last frame was shown; whether eframe took it for hidden until now.
    pub(crate) fn redraw(&mut self, window: W, now: Instant) -> bool {
        if window == self.main {
            self.main_redraw = true;
            return std::mem::take(&mut self.main_hidden);
        }
        match self.others.insert(window, Other::Ready) {
            Some(Other::Ready) => return false,
            Some(Other::Hidden) => self.others_want(now),
            Some(Other::Out(_)) | None => {}
        }
        true
    }

    /// The main window is told to close, so its ui has to run even if nobody sees it; whether it was hidden.
    pub(crate) fn close_main(&mut self) -> bool {
        std::mem::take(&mut self.main_hidden)
    }

    /// The main window's frame ran; the windows painted inside it, which now wait for their callback.
    pub(crate) fn main_drew(&mut self, now: Instant) -> Vec<W> {
        self.main_due = None;
        self.main_wait = None;
        self.main_redraw = false;
        self.main_asked = false;
        self.main_drawn = now;
        // one that was left out is still to be drawn
        if !self.others.values().any(|o| matches!(o, Other::Out(_))) {
            self.others_due = None;
        }
        let mut painted = Vec::new();
        for (window, other) in &mut self.others {
            if matches!(other, Other::Ready) {
                *other = Other::Out(Wait::new(now + ANSWER));
                painted.push(*window);
            }
        }
        painted
    }

    fn is_any_ready(&self) -> bool {
        self.others.values().any(|o| matches!(o, Other::Ready))
    }

    fn are_all_hidden(&self) -> bool {
        self.others.values().all(|o| matches!(o, Other::Hidden))
    }

    /// What is due, in order. Ask again after the acts are carried out.
    pub(crate) fn due(&mut self, now: Instant) -> Vec<Act> {
        let mut acts = Vec::new();
        for other in self.others.values_mut() {
            if let Other::Out(wait) = other
                && wait.is_over(now)
            {
                *other = Other::Hidden;
            }
        }
        if self.main_redraw {
            acts.push(Act::Draw);
            return acts;
        }
        if !self.main_hidden && self.main_wait.as_mut().is_some_and(|w| w.is_over(now)) {
            self.main_hidden = true;
            acts.push(Act::Hide);
        }
        let ready = self.is_any_ready();
        let other_due = ready && self.others_due.is_some_and(|due| due <= now);
        if self.main_hidden {
            // a window that is ready was shown since its last frame: that paces the main one
            let due = other_due || self.main_due.is_some_and(|due| due <= now);
            let tick = self.are_all_hidden() && self.main_drawn + TICK <= now;
            if due && (ready || tick) {
                acts.push(Act::Draw);
            }
        } else if other_due && !self.main_asked {
            self.main_asked = true;
            self.main_wants(now);
            acts.push(Act::Ask);
        }
        acts
    }

    /// When [`Pace::due`] has to be asked again, if no event comes before.
    pub(crate) fn wake(&self) -> Option<Instant> {
        let outs = self.others.values().filter_map(|o| match o {
            Other::Out(wait) => Some(wait.until),
            Other::Ready | Other::Hidden => None,
        });
        let ready = self.is_any_ready();
        let main = if !self.main_hidden {
            self.main_wait.map(|w| w.until)
        } else if ready {
            self.main_due
        } else if self.are_all_hidden() {
            self.main_due.map(|due| due.max(self.main_drawn + TICK))
        } else {
            None // the callback that is out, or its deadline, is what counts
        };
        let other = self.others_due.filter(|_| ready && !self.main_asked);
        outs.chain(main).chain(other).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: u8 = 0;
    const A: u8 = 1;
    const B: u8 = 2;
    const FRAME: Duration = Duration::from_millis(16);

    /// Lets the time run to each wake until `for_` is over; what was due, with no redraw coming.
    fn run(pace: &mut Pace<u8>, now: &mut Instant, for_: Duration) -> Vec<Act> {
        let end = *now + for_;
        let mut all = Vec::new();
        loop {
            let acts = pace.due(*now);
            for act in &acts {
                if *act == Act::Draw {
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

    /// The main window asked for a frame that did not come; the others are ready.
    fn hidden_main(others: &[u8]) -> (Pace<u8>, Instant) {
        let mut now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        for w in others {
            pace.seen(*w, now);
            assert!(pace.redraw(*w, now), "painted when it was made");
        }
        pace.main_wants(now);
        now += ANSWER;
        assert!(pace.due(now).is_empty(), "one grace period first");
        now += GRACE;
        assert_eq!(pace.due(now).first(), Some(&Act::Hide));
        (pace, now)
    }

    #[test]
    fn an_app_at_rest_is_left_alone() {
        let mut now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.seen(A, now);
        pace.redraw(A, now);
        pace.redraw(MAIN, now);
        assert_eq!(pace.due(now), [Act::Draw]);
        assert_eq!(pace.main_drew(now), [A]);
        now += FRAME;
        assert!(pace.redraw(A, now), "its frame was shown");
        assert!(pace.due(now).is_empty(), "and nothing is new");
        assert_eq!(pace.wake(), None);
    }

    #[test]
    fn a_redraw_that_comes_keeps_the_main_window_seen() {
        let now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.main_wants(now);
        assert!(!pace.redraw(MAIN, now));
        pace.main_drew(now);
        assert!(pace.due(now + ANSWER * 3).is_empty());
    }

    #[test]
    fn a_window_is_painted_once_per_callback() {
        let mut now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.seen(A, now);
        pace.redraw(A, now);
        assert_eq!(pace.main_drew(now), [A]);
        now += FRAME;
        pace.redraw(MAIN, now);
        assert!(pace.main_drew(now).is_empty(), "A's callback is out");
        pace.redraw(A, now);
        assert_eq!(pace.main_drew(now), [A]);
    }

    /// Both redraws come together, in either order: one frame paints both.
    #[test]
    fn windows_redrawn_together_are_painted_together() {
        let now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.seen(A, now);
        pace.redraw(MAIN, now);
        pace.redraw(A, now);
        assert_eq!(pace.due(now), [Act::Draw]);
        assert_eq!(pace.main_drew(now), [A]);
        assert!(pace.due(now).is_empty());
    }

    #[test]
    fn a_window_with_something_new_asks_for_the_main_one() {
        let now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.seen(A, now);
        pace.others_want(now);
        assert!(pace.due(now).is_empty(), "its callback is out");
        pace.redraw(A, now);
        assert_eq!(pace.due(now), [Act::Ask]);
        assert!(pace.due(now).is_empty(), "asked once");
        pace.redraw(MAIN, now);
        assert_eq!(pace.main_drew(now), [A]);
        assert!(!pace.redraw(MAIN, now), "seen all along");
    }

    #[test]
    fn with_every_window_hidden_the_logic_ticks_slowly() {
        let (mut pace, mut now) = hidden_main(&[]);
        let acts = run(&mut pace, &mut now, Duration::from_secs(1));
        let draws = acts.iter().filter(|a| **a == Act::Draw).count();
        assert!((9..=11).contains(&draws), "{draws} ticks in a second");
    }

    #[test]
    fn a_seen_window_paces_the_hidden_main_one() {
        let (mut pace, now) = hidden_main(&[A]);
        assert_eq!(pace.due(now), [Act::Draw]);
        assert_eq!(pace.main_drew(now), [A]);
        pace.main_wants(now);
        assert!(pace.due(now).is_empty(), "not before A's frame is shown");
        pace.redraw(A, now);
        assert_eq!(pace.due(now), [Act::Draw]);
    }

    #[test]
    fn a_window_seen_finds_the_main_one_hidden_at_rest() {
        let mut now = Instant::now();
        let mut pace = Pace::new(MAIN, now);
        pace.main_drew(now);
        pace.seen(A, now);
        pace.redraw(A, now);
        pace.others_want(now);
        let acts = run(&mut pace, &mut now, ANSWER + GRACE);
        assert_eq!(acts[..3], [Act::Ask, Act::Hide, Act::Draw]);
    }

    #[test]
    fn the_logic_goes_on_when_the_last_windows_hide_one_after_the_other() {
        let (mut pace, mut now) = hidden_main(&[A, B]);
        assert_eq!(pace.main_drew(now), [A, B]);
        pace.main_wants(now);
        pace.redraw(A, now + FRAME);
        let acts = run(&mut pace, &mut now, Duration::from_secs(2));
        assert!(pace.are_all_hidden());
        let draws = acts.iter().filter(|a| **a == Act::Draw).count();
        assert!((10..=20).contains(&draws), "{draws} ticks in two seconds");
    }

    #[test]
    fn a_hidden_window_is_drawn_when_it_is_seen_again() {
        let (mut pace, mut now) = hidden_main(&[A]);
        pace.main_drew(now);
        assert!(run(&mut pace, &mut now, ANSWER + GRACE).is_empty());
        assert!(pace.are_all_hidden());
        assert!(pace.redraw(A, now));
        assert_eq!(pace.due(now), [Act::Draw]);
    }

    #[test]
    fn a_hidden_window_does_not_keep_the_others_busy() {
        let (mut pace, mut now) = hidden_main(&[A, B]);
        pace.main_drew(now);
        pace.redraw(A, now);
        run(&mut pace, &mut now, ANSWER + GRACE); // B is hidden from here on
        pace.others_want(now);
        pace.redraw(A, now);
        pace.main_drew(now);
        pace.main_due = None;
        pace.redraw(A, now);
        assert!(pace.due(now).is_empty(), "nothing is new");
    }

    #[test]
    fn the_hidden_main_window_told_to_close_counts_as_seen() {
        let (mut pace, _) = hidden_main(&[]);
        assert!(pace.close_main());
        assert!(!pace.is_main_hidden());
        assert!(!pace.close_main());
    }
}
