//! When the next automatic check is due.

use std::time::{Duration, Instant};

/// The automatic checks: the first `start_delay` after the start, then `interval` after the end of the last check,
/// a manual one included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Schedule {
    /// When the next check is due; `None`: no automatic check, as with updates off.
    next: Option<Instant>,
    interval: Duration,
}

impl Schedule {
    /// The schedule of a start at `start`; `on` false: no automatic checks.
    pub(crate) fn new(start: Instant, start_delay: Duration, interval: Duration, on: bool) -> Self {
        Self {
            next: start.checked_add(start_delay).filter(|_| on),
            interval,
        }
    }

    /// How long until the next check is due at `now`, zero when it is due; `None` when none is planned.
    pub(crate) fn wait(&self, now: Instant) -> Option<Duration> {
        self.next.map(|next| next.saturating_duration_since(now))
    }

    /// A check ended at `now`: the next one is `interval` later.
    pub(crate) fn checked(&mut self, now: Instant) {
        if self.next.is_some() {
            self.next = now.checked_add(self.interval);
        }
    }

    /// New settings at `now`: the next check moves to `interval` after the last one planned, and stops or starts
    /// with `on`.
    pub(crate) fn set(&mut self, now: Instant, interval: Duration, on: bool) {
        let last = self.next.and_then(|n| n.checked_sub(self.interval));
        self.interval = interval;
        self.next = match (on, last) {
            (false, _) => None,
            (true, Some(last)) => last.checked_add(interval),
            (true, None) => now.checked_add(interval),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);
    const H: Duration = Duration::from_secs(3600);

    #[test]
    fn first_check_after_the_delay_then_every_interval_after_the_last() {
        let t0 = Instant::now();
        let mut s = Schedule::new(t0, 30 * S, 24 * H, true);
        assert_eq!(s.wait(t0), Some(30 * S), "never at the start itself");
        assert_eq!(s.wait(t0 + 10 * S), Some(20 * S));
        assert_eq!(s.wait(t0 + 40 * S), Some(Duration::ZERO), "due");
        let ended = t0 + 45 * S;
        s.checked(ended);
        assert_eq!(s.wait(ended), Some(24 * H));
        let manual = ended + 5 * H;
        s.checked(manual);
        assert_eq!(
            s.wait(manual),
            Some(24 * H),
            "a manual check moves the next one"
        );
    }

    #[test]
    fn off_plans_nothing_and_on_again_plans_from_now() {
        let t0 = Instant::now();
        let mut s = Schedule::new(t0, 30 * S, 24 * H, false);
        assert_eq!(s.wait(t0), None);
        s.checked(t0 + S);
        assert_eq!(
            s.wait(t0 + S),
            None,
            "a manual check plans nothing while off"
        );
        s.set(t0 + 2 * S, 6 * H, true);
        assert_eq!(s.wait(t0 + 2 * S), Some(6 * H));
        s.set(t0 + 3 * S, H, false);
        assert_eq!(s.wait(t0 + 3 * S), None);
    }

    #[test]
    fn a_shorter_interval_counts_from_the_last_check() {
        let t0 = Instant::now();
        let mut s = Schedule::new(t0, Duration::ZERO, 24 * H, true);
        s.checked(t0);
        s.set(t0 + 2 * H, 6 * H, true);
        assert_eq!(s.wait(t0 + 2 * H), Some(4 * H));
        s.set(t0 + 3 * H, H, true);
        assert_eq!(s.wait(t0 + 3 * H), Some(Duration::ZERO), "overdue: at once");
    }
}
