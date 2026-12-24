//! The time of a report, without a date crate.

use std::fmt;
use std::time::Duration;

const DAY_SECONDS: u64 = 86_400;

/// Seconds since 1970, UTC.
///
/// [`Display`](fmt::Display) gives `2026-12-24 18:20:05 UTC`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UtcSeconds(pub u64);

impl UtcSeconds {
    /// The last second of the year 9999, the highest a report may carry.
    pub const MAX: Self = Self(253_402_300_799);

    /// Year, month and day (Howard Hinnant's civil date).
    fn date(self) -> (u64, u64, u64) {
        let days = self.0 / DAY_SECONDS + 719_468;
        let era = days / 146_097;
        let day_of_era = days % 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = year_of_era + era * 400 + u64::from(month <= 2);
        (year, month, day)
    }

    /// `2026-12-24-182005`, for a file name.
    pub(crate) fn stamp(self) -> String {
        let (year, month, day) = self.date();
        let (hour, minute, second) = self.clock();
        format!("{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}")
    }

    fn clock(self) -> (u64, u64, u64) {
        let second = self.0 % DAY_SECONDS;
        (second / 3600, second / 60 % 60, second % 60)
    }
}

/// The time since 1970, as a `SystemTime` gives it; parts of a second are dropped.
impl From<Duration> for UtcSeconds {
    fn from(since_1970: Duration) -> Self {
        Self(since_1970.as_secs())
    }
}

impl fmt::Display for UtcSeconds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.date();
        let (hour, minute, second) = self.clock();
        write!(
            f,
            "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::UtcSeconds;

    #[test]
    fn dates_are_civil() {
        for (seconds, shown) in [
            (0, "1970-01-01 00:00:00 UTC"),
            (951_782_400, "2000-02-29 00:00:00 UTC"),
            (1_798_136_405, "2026-12-24 18:20:05 UTC"),
            (UtcSeconds::MAX.0, "9999-12-31 23:59:59 UTC"),
        ] {
            assert_eq!(UtcSeconds(seconds).to_string(), shown);
        }
        assert_eq!(UtcSeconds(1_798_136_405).stamp(), "2026-12-24-182005");
    }
}
