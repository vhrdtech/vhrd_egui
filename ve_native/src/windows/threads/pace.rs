//! When a window on a thread of its own draws, and whether anybody sees it (PLT-25).
//!
//! The rule of `crate::pace` for one window: winit holds a window's redraw until its last frame was shown, so a redraw
//! that does not come within [`ANSWER`] means hidden. The window draws only on a redraw; nothing here waits.

use std::time::Instant;

use crate::pace::{ANSWER, TICK, Wait};

/// What the window's thread has to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// Ask winit for a redraw.
    Ask,
    /// Run a frame and paint it.
    Draw,
    /// Run the app's logic: nobody sees the window.
    Tick,
}

#[derive(Debug)]
pub(super) struct Pace {
    /// When the window wants its next frame.
    due: Option<Instant>,
    /// The redraw is asked for and did not come yet.
    asked: Option<Wait>,
    /// The redraw came.
    redraw: bool,
    is_hidden: bool,
    /// The last frame or tick.
    ran: Option<Instant>,
}

impl Pace {
    /// A new window, which wants its first frame.
    pub(super) fn new(now: Instant) -> Self {
        Self {
            due: Some(now),
            asked: None,
            redraw: false,
            is_hidden: false,
            ran: None,
        }
    }

    pub(super) fn is_hidden(&self) -> bool {
        self.is_hidden
    }

    /// The window wants a frame at `when`.
    pub(super) fn want(&mut self, when: Instant) {
        self.due = Some(self.due.map_or(when, |due| due.min(when)));
    }

    /// The redraw came, asked for or not: the last frame was shown.
    pub(super) fn redraw(&mut self) {
        self.redraw = true;
        self.asked = None;
        self.is_hidden = false;
    }

    /// A redraw came that winit let go before it knew of the last frame, as a resize causes. A paint on it could wait
    /// for the compositor: it is asked for again.
    pub(super) fn redraw_too_early(&mut self, now: Instant) {
        self.asked = None;
        self.want(now);
    }

    /// A frame or a tick starts. What it wants comes after.
    pub(super) fn runs(&mut self, now: Instant) {
        self.due = None;
        self.redraw = false;
        self.ran = Some(now);
    }

    fn next_tick(&self, due: Instant) -> Instant {
        self.ran.map_or(due, |ran| due.max(ran + TICK))
    }

    /// What is due. Read every event first: the redraw may be among them.
    pub(super) fn due(&mut self, now: Instant) -> Option<Act> {
        if self.redraw {
            return Some(Act::Draw);
        }
        let is_due = self.due.is_some_and(|due| due <= now);
        let Some(wait) = &mut self.asked else {
            if is_due {
                self.asked = Some(Wait::new(now + ANSWER));
            }
            return is_due.then_some(Act::Ask);
        };
        if !self.is_hidden && wait.is_over(now) {
            self.is_hidden = true;
        }
        let tick = self.due.map(|due| self.next_tick(due));
        (self.is_hidden && tick.is_some_and(|tick| tick <= now)).then_some(Act::Tick)
    }

    /// When [`Self::due`] has to be asked again, if no event comes before.
    pub(super) fn wake(&self) -> Option<Instant> {
        match &self.asked {
            None => self.due,
            Some(wait) if !self.is_hidden => Some(wait.until),
            Some(_) => self.due.map(|due| self.next_tick(due)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::pace::GRACE;

    /// A window that has drawn its first frame.
    fn drawn() -> (Pace, Instant) {
        let now = Instant::now();
        let mut pace = Pace::new(now);
        assert_eq!(pace.due(now), Some(Act::Ask));
        pace.redraw();
        assert_eq!(pace.due(now), Some(Act::Draw));
        pace.runs(now);
        (pace, now)
    }

    /// One that wants a frame nobody shows.
    fn hidden() -> (Pace, Instant) {
        let (mut pace, now) = drawn();
        pace.want(now);
        assert_eq!(pace.due(now), Some(Act::Ask));
        assert_eq!(pace.due(now + ANSWER), None, "one grace period first");
        let now = now + ANSWER + GRACE;
        assert_eq!(pace.due(now), Some(Act::Tick));
        assert!(pace.is_hidden());
        pace.runs(now);
        (pace, now)
    }

    #[test]
    fn a_window_at_rest_never_wakes() {
        let (mut pace, now) = drawn();
        assert_eq!(pace.wake(), None);
        assert_eq!(pace.due(now + Duration::from_secs(60)), None);
        assert!(!pace.is_hidden());
    }

    #[test]
    fn a_frame_is_asked_for_once_and_drawn_on_the_redraw() {
        let (mut pace, now) = drawn();
        pace.want(now);
        assert_eq!(pace.due(now), Some(Act::Ask));
        pace.want(now);
        assert_eq!(pace.due(now), None);
        pace.redraw();
        assert_eq!(pace.due(now), Some(Act::Draw));
    }

    #[test]
    fn a_redraw_from_before_the_last_frame_is_asked_for_again() {
        let (mut pace, now) = drawn();
        pace.redraw_too_early(now);
        assert_eq!((pace.due(now), pace.due(now)), (Some(Act::Ask), None));
        pace.redraw();
        assert_eq!(pace.due(now), Some(Act::Draw));
    }

    #[test]
    fn a_later_frame_is_asked_for_when_it_is_due() {
        let (mut pace, now) = drawn();
        let later = now + Duration::from_secs(1);
        pace.want(later);
        assert_eq!((pace.due(now), pace.wake()), (None, Some(later)));
        assert_eq!(pace.due(later), Some(Act::Ask));
    }

    #[test]
    fn a_hidden_window_ticks_slowly() {
        let (mut pace, mut now) = hidden();
        let end = now + Duration::from_secs(1);
        let mut ticks = 0;
        pace.want(now);
        while let Some(wake) = pace.wake().filter(|wake| *wake <= end) {
            now = wake;
            assert_eq!(pace.due(now), Some(Act::Tick));
            pace.runs(now);
            pace.want(now); // the app moves without end
            ticks += 1;
        }
        assert_eq!(ticks, 10);
    }

    #[test]
    fn a_hidden_window_at_rest_never_wakes_and_draws_when_seen() {
        let (mut pace, now) = hidden();
        assert_eq!((pace.due(now), pace.wake()), (None, None));
        pace.redraw();
        assert!(!pace.is_hidden());
        assert_eq!(pace.due(now), Some(Act::Draw));
    }
}
