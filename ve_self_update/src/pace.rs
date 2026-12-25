//! How fast a download goes, in numbers that hold still: an average over the last seconds, changed once a second.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The span the speed is averaged over.
const WINDOW: Duration = Duration::from_secs(10);

/// The least time between two samples, and between two changes of the numbers.
const STEP: Duration = Duration::from_secs(1);

/// The least time measured before a speed is told.
const FIRST: Duration = Duration::from_secs(3);

/// How long nothing may arrive before the download counts as stalled.
const STALLED: Duration = Duration::from_secs(5);

/// Most samples kept: one per [`STEP`] over [`WINDOW`], and the one before.
const SAMPLES_MAX: usize = 12;

/// How much the time left must grow, in percent, before a longer one is told: a small dip in speed is no news.
const LONGER_PERCENT: u64 = 115;

/// A speed and the time left at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Told {
    pub bytes_per_s: u64,
    pub left_s: u64,
}

/// The arrivals of one download.
#[derive(Clone, Debug)]
pub(crate) struct Pace {
    total: u64,
    done: u64,
    /// When the last byte arrived.
    last: Instant,
    /// Bytes received by a time, oldest first.
    samples: VecDeque<(Instant, u64)>,
    told: Option<(Instant, Told)>,
}

impl Pace {
    /// A download of `total` bytes that starts or goes on at `now` with `done` of them.
    pub(crate) fn new(now: Instant, done: u64, total: u64) -> Self {
        Self {
            total,
            done,
            last: now,
            samples: VecDeque::from([(now, done)]),
            told: None,
        }
    }

    /// Bytes received.
    pub(crate) fn done(&self) -> u64 {
        self.done
    }

    /// `done` bytes have arrived by `now`. Fewer than before: the download began again.
    pub(crate) fn arrived(&mut self, now: Instant, done: u64) {
        if done == self.done {
            return;
        }
        if done < self.done || self.stalled(now) {
            // the time before says nothing about the speed from here on
            *self = Self::new(now, done, self.total);
            return;
        }
        self.done = done;
        self.last = now;
        let due = self
            .samples
            .back()
            .is_none_or(|(at, _)| now.saturating_duration_since(*at) >= STEP);
        if !due {
            return;
        }
        self.samples.push_back((now, done));
        while self.samples.len() > SAMPLES_MAX
            || self
                .samples
                .get(1)
                .is_some_and(|(at, _)| now.saturating_duration_since(*at) >= WINDOW)
        {
            self.samples.pop_front();
        }
        self.tell(now);
    }

    fn tell(&mut self, now: Instant) {
        let Some((from, before)) = self.samples.front().copied() else {
            return;
        };
        let span = now.saturating_duration_since(from);
        if span < FIRST {
            return;
        }
        let ms = u64::try_from(span.as_millis()).unwrap_or(u64::MAX).max(1);
        let bytes_per_s = (self.done.saturating_sub(before))
            .saturating_mul(1000)
            .checked_div(ms)
            .unwrap_or(0)
            .max(1);
        let mut left_s = self.total.saturating_sub(self.done).div_ceil(bytes_per_s);
        if let Some((at, told)) = self.told {
            let passed = now.saturating_duration_since(at).as_secs();
            let expected = told.left_s.saturating_sub(passed);
            if left_s > expected
                && left_s.saturating_mul(100) < expected.saturating_mul(LONGER_PERCENT)
            {
                left_s = expected;
            }
        }
        self.told = Some((
            now,
            Told {
                bytes_per_s,
                left_s,
            },
        ));
    }

    /// The speed and time left; `None` while it is too early to tell.
    pub(crate) fn told(&self) -> Option<Told> {
        self.told.map(|(_, told)| told)
    }

    /// Whether nothing has arrived for [`STALLED`] at `now`.
    pub(crate) fn stalled(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) >= STALLED
    }

    /// How long nothing has arrived at `now`.
    pub(crate) fn quiet(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.last)
    }

    /// How long until the download counts as stalled at `now` if nothing arrives.
    pub(crate) fn stalls_in(&self, now: Instant) -> Duration {
        STALLED.saturating_sub(self.quiet(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn a_steady_line_tells_its_speed_after_a_few_seconds() {
        let t0 = Instant::now();
        let mut p = Pace::new(t0, 1000, 26_000);
        p.arrived(t0 + S, 1100);
        assert_eq!(p.told(), None, "too early");
        for s in 2..=5 {
            p.arrived(t0 + s * S, 1000 + 100 * u64::from(s));
        }
        assert_eq!(
            p.told(),
            Some(Told {
                bytes_per_s: 100,
                left_s: 245
            }),
            "the kept bytes are no speed"
        );
    }

    #[test]
    fn uneven_arrivals_do_not_shake_the_time_left() {
        let t0 = Instant::now();
        let mut p = Pace::new(t0, 0, 1_000_000);
        let mut done = 0;
        let mut lefts = Vec::new();
        for s in 1..=40u32 {
            done += if s % 2 == 0 { 1100 } else { 900 };
            p.arrived(t0 + s * S, done);
            if s > 10 {
                lefts.push(p.told().expect("told").left_s);
            }
        }
        assert!(
            lefts.windows(2).all(|w| w[1] <= w[0]),
            "the time left only falls: {lefts:?}"
        );
    }

    #[test]
    fn many_arrivals_in_a_second_change_the_numbers_once() {
        let t0 = Instant::now();
        let mut p = Pace::new(t0, 0, 1_000_000);
        for s in 1..=4u32 {
            p.arrived(t0 + s * S, 1000 * u64::from(s));
        }
        let told = p.told();
        p.arrived(t0 + 4 * S + S / 2, 90_000);
        assert_eq!(p.told(), told);
        assert_eq!(p.done(), 90_000, "the bytes are always the newest");
    }

    #[test]
    fn a_quiet_line_stalls_and_starts_over_when_bytes_come() {
        let t0 = Instant::now();
        let mut p = Pace::new(t0, 0, 10_000);
        for s in 1..=4u32 {
            p.arrived(t0 + s * S, 100 * u64::from(s));
        }
        assert!(!p.stalled(t0 + 8 * S));
        assert_eq!(p.stalls_in(t0 + 8 * S), S);
        assert!(p.stalled(t0 + 9 * S));
        assert_eq!(p.quiet(t0 + 9 * S), 5 * S);
        p.arrived(t0 + 20 * S, 500);
        assert!(!p.stalled(t0 + 20 * S));
        assert_eq!(p.told(), None, "the wait is no speed");
    }
}
