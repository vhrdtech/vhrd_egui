//! The version of a nightly release, `X.Y.Z-nightly.YYYYMMDD.N`, and the serial that follows from it.

use std::time::{SystemTime, UNIX_EPOCH};

use semver::Version;

/// The first pre-release identifier of a nightly's version.
const NIGHTLY: &str = "nightly";

/// The digits of a day, `YYYYMMDD`.
const DAY_DIGITS: usize = 8;

/// One more than the most nightlies of a day: the factor between the day and the count in a serial.
const PER_DAY: u64 = 10_000;

/// The most days a nightly may be ahead of the clock of the PC that checks it: room for time zones and a clock that is
/// off, not for a day that would outrank every nightly to come.
const DAYS_AHEAD_MAX: u64 = 2;

/// The seconds of a day.
const DAY_SECS: u64 = 86_400;

/// Which nightly a version names: the day it was built and its count on that day.
///
/// ```
/// use ve_release::manifest::{Nightly, Version};
/// let nightly = Nightly::of(&Version::parse("0.37.0-nightly.20261227.1")?).expect("a nightly");
/// assert_eq!(nightly.serial(), 202_612_270_001);
/// # Ok::<(), semver::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Nightly {
    day: u64,
    count: u64,
}

impl Nightly {
    /// The nightly `version` names; `None` when it is not exactly `X.Y.Z-nightly.YYYYMMDD.N` with N from 1 to 9999
    /// and no build metadata.
    #[must_use]
    pub fn of(version: &Version) -> Option<Self> {
        let mut parts = version.pre.as_str().split('.');
        let (name, day, count) = (parts.next()?, parts.next()?, parts.next()?);
        if name != NIGHTLY || parts.next().is_some() || !version.build.is_empty() {
            return None;
        }
        // semver allows no leading zero in a number, so a day of 8 digits starts with 1 to 9
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if day.len() != DAY_DIGITS || !digits(day) || !digits(count) {
            return None;
        }
        let nightly = Self {
            day: day.parse().ok()?,
            count: count.parse().ok()?,
        };
        let (month, of_month) = (nightly.day / 100 % 100, nightly.day % 100);
        let is_day = (1..=12).contains(&month) && (1..=31).contains(&of_month);
        (is_day && (1..PER_DAY).contains(&nightly.count)).then_some(nightly)
    }

    /// The serial of the nightly's manifest: the day and the count as one number, `YYYYMMDDNNNN`. It rises with every
    /// nightly, and whoever signs one can check it without the manifest before.
    #[must_use]
    pub fn serial(self) -> u64 {
        self.day * PER_DAY + self.count
    }

    /// Whether the nightly's day is more than 2 days after the day of `now`, in UTC.
    #[must_use]
    pub fn is_ahead_of(self, now: SystemTime) -> bool {
        // a clock before 1970 is behind every nightly
        let today = now.duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs()) / DAY_SECS;
        self.days_since_1970() > today + DAYS_AHEAD_MAX
    }

    /// The days from 1 Jan 1970 to the nightly's day; 0 for a day before it.
    fn days_since_1970(self) -> u64 {
        let (year, month, day) = (self.day / 10_000, self.day / 100 % 100, self.day % 100);
        // a year that starts in March ends with the leap day
        let (year, month) = if month > 2 {
            (year, month - 3)
        } else {
            (year - 1, month + 9)
        };
        let days = year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day;
        // 1 Mar of year 0 to 1 Jan 1970, and `day` counts from 1
        days.saturating_sub(719_469)
    }

    /// Whether `version` calls itself a nightly, in the exact form or not: no other channel may carry it.
    #[must_use]
    pub fn is_named_by(version: &Version) -> bool {
        version.pre.as_str().split('.').next() == Some(NIGHTLY)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn nightly(day: u64) -> Nightly {
        Nightly { day, count: 1 }
    }

    #[test]
    fn days_count_from_1970_over_leap_years() {
        // `date -u -d DAY +%s` divided by 86400
        for (day, days) in [
            (19_700_101, 0),
            (20_000_229, 11_016),
            (20_000_301, 11_017),
            (20_261_227, 20_814),
            (20_261_231, 20_818),
            (20_270_101, 20_819),
            (21_000_301, 47_541),
        ] {
            assert_eq!(nightly(day).days_since_1970(), days, "{day}");
        }
    }

    #[test]
    fn a_nightly_is_ahead_from_the_third_day_on() {
        let last_second = UNIX_EPOCH + Duration::from_secs(20_815 * DAY_SECS - 1);
        assert!(!nightly(20_261_229).is_ahead_of(last_second));
        assert!(nightly(20_261_230).is_ahead_of(last_second));
        assert!(nightly(99_991_231).is_ahead_of(last_second));
        assert!(!nightly(20_261_230).is_ahead_of(last_second + Duration::from_secs(1)));
    }
}
