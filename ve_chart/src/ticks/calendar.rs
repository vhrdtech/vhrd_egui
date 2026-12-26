//! Times of day and dates, UTC with days of 86 400 s: the calendar rungs of the timeline's ruler, on whole seconds.

use std::fmt::Write as _;

use super::even::{SECONDS, Step, fine_of, ladder};
use super::time::{decimals_of, put_seconds};
use super::{FINE, Line, Room, Ticks, Weight};
use crate::math::decimal;
use crate::text::Words;

const DAY: i64 = 86_400;
/// The mean lengths of a month and a year in seconds, for how far apart their lines are.
const MONTH_MEAN: f64 = 30.436_875 * 86_400.0;
const YEAR_MEAN: f64 = 365.242_5 * 86_400.0;
/// The furthest moment with a date, in seconds from 1970: about 30 million years, far from the ends of an `i64`.
const FURTHEST: f64 = 1e15;

/// A step of the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rung {
    // spirit-level: allow(exact-units-quantity) a step of whole numbers for calendar arithmetic, private to it
    /// Every `n`th day of a month from its first; one is left out where fewer than half its days remain.
    Days(i64),
    /// `n` months.
    Months(i64),
    /// `n` years.
    Years(i64),
}

const RUNGS: [Rung; 21] = [
    Rung::Days(1),
    Rung::Days(2),
    Rung::Days(5),
    Rung::Days(10),
    Rung::Days(15),
    Rung::Months(1),
    Rung::Months(3),
    Rung::Months(6),
    Rung::Years(1),
    Rung::Years(2),
    Rung::Years(5),
    Rung::Years(10),
    Rung::Years(20),
    Rung::Years(50),
    Rung::Years(100),
    Rung::Years(200),
    Rung::Years(500),
    Rung::Years(1_000),
    Rung::Years(10_000),
    Rung::Years(100_000),
    Rung::Years(1_000_000),
];

/// The days from 1 Jan 1970 to a date of the Gregorian calendar, months from 1.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let year = y - era * 400;
    let day = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + year * 365 + year / 4 - year / 100 + day - 719_468
}

// spirit-level: allow(exact-units-quantity) a day number, as the calendar arithmetic about it takes it
/// The date `days` after 1 Jan 1970: year, month from 1, day from 1.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day = z - era * 146_097;
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (
        year + era * 400 + i64::from(month <= 2),
        month,
        of_year - (153 * m + 2) / 5 + 1,
    )
}

/// The first day of month `i`, counted from January of year 0.
fn month_start(i: i64) -> i64 {
    days_from_civil(i.div_euclid(12), i.rem_euclid(12) + 1, 1)
}

impl Rung {
    // spirit-level: allow(exact-units-quantity) a length on an axis, whose values are f64 in its own unit
    fn seconds(self) -> f64 {
        match self {
            Self::Days(n) => (n * DAY) as f64,
            Self::Months(n) => MONTH_MEAN * n as f64,
            Self::Years(n) => YEAR_MEAN * n as f64,
        }
    }

    /// The last step at or before `day`.
    fn floor(self, day: i64) -> i64 {
        let (y, m, d) = civil_from_days(day);
        match self {
            Self::Days(n) => {
                let start = days_from_civil(y, m, 1);
                let length = month_start(y * 12 + m) - start;
                let mut d0 = d - (d - 1).rem_euclid(n);
                while d0 > 1 && 2 * (length - d0 + 1) < n {
                    d0 -= n;
                }
                start + d0 - 1
            }
            Self::Months(n) => {
                let i = y * 12 + m - 1;
                month_start(i - i.rem_euclid(n))
            }
            Self::Years(n) => month_start((y - y.rem_euclid(n)) * 12),
        }
    }

    /// The step after `day`, which is on this rung.
    fn next(self, day: i64) -> i64 {
        let (y, m, d) = civil_from_days(day);
        match self {
            Self::Days(n) => {
                let end = month_start(y * 12 + m);
                if 2 * (end - day - n) < n {
                    end
                } else {
                    days_from_civil(y, m, d) + n
                }
            }
            Self::Months(n) => month_start(y * 12 + m - 1 + n),
            Self::Years(n) => month_start((y + n) * 12),
        }
    }

    /// Whether every step of `coarse` is one of these.
    fn divides(self, coarse: Self) -> bool {
        match (self, coarse) {
            (Self::Days(a), Self::Days(b))
            | (Self::Months(a), Self::Months(b))
            | (Self::Years(a), Self::Years(b)) => b % a == 0,
            (Self::Days(_), _) | (Self::Months(_), Self::Years(_)) => true,
            _ => false,
        }
    }
}

/// How the moments of an axis are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// A time of day, with its date where the axis shows more than one, and seconds with so many decimals.
    Time {
        dated: bool,
        second_decimals: Option<u32>,
    },
    Day,
    Month {
        dated: bool,
    },
    Year,
}

impl Ticks {
    /// Ticks of an axis of moments, `epoch` seconds after 1970 at its value 0.
    pub(super) fn calendar(&mut self, line: &Line<'_>, epoch: i64, room: &Room<'_>, want: f64) {
        let start = epoch as f64;
        if (start + line.lo).abs() > FURTHEST || (start + line.hi).abs() > FURTHEST {
            return;
        }
        let per_px = line.per_px();
        let least = want * per_px;
        if !least.is_finite() {
            return;
        }
        let day = |v: f64| (epoch + v.floor() as i64).div_euclid(DAY);
        let (first, last) = (civil_from_days(day(line.lo)), civil_from_days(day(line.hi)));
        let small = ladder(&SECONDS, least).find(|s| s.value() >= least && s.value() < DAY as f64);
        let form = if let Some(step) = small {
            self.times_of_day(line, epoch, step, per_px);
            let second_decimals = (step.value() < 60.0).then(|| decimals_of(step.value()));
            Form::Time {
                dated: first != last,
                second_decimals,
            }
        } else {
            let main = RUNGS.into_iter().find(|r| r.seconds() >= least);
            let main = main.unwrap_or(Rung::Years(1_000_000));
            self.dates(line, epoch, main, per_px);
            match main {
                Rung::Days(_) => Form::Day,
                Rung::Months(_) => Form::Month {
                    dated: first.0 != last.0,
                },
                Rung::Years(_) => Form::Year,
            }
        };
        self.each_number(|out, tick| {
            put_moment(out, (epoch, tick.value), form, &room.words.months)
        });
        let months = &room.words.months;
        // what the numbers leave out
        let _ = match form {
            Form::Time { dated: false, .. } => write!(
                self.unit,
                "UTC, {} {} {}",
                first.2,
                name(months, first.1),
                first.0
            ),
            Form::Time { .. } | Form::Day if first.0 != last.0 => {
                write!(self.unit, "UTC, {}\u{2013}{}", first.0, last.0)
            }
            Form::Time { .. } | Form::Day | Form::Month { dated: false } => {
                write!(self.unit, "UTC, {}", first.0)
            }
            Form::Month { .. } | Form::Year => write!(self.unit, "UTC"),
        };
    }

    fn times_of_day(&mut self, line: &Line<'_>, epoch: i64, main: Step, per_px: f64) {
        let (step, parts) = fine_of(&SECONDS, main, FINE * per_px).unwrap_or((main, 1.0));
        // whole steps count from midnight; parts of a second from the epoch, a whole second
        let zero = match (step, main) {
            (Step::Whole(_), _) => epoch.rem_euclid(DAY),
            _ => epoch.rem_euclid(main.value().max(1.0) as i64),
        };
        for [lo, hi] in (0..).map_while(|i| line.stretch(i)) {
            let first = ((lo + zero as f64) / step.value() - 1e-9).ceil();
            let last = ((hi + zero as f64) / step.value() + 1e-9).floor();
            for k in 0..super::TICKS_MAX as u32 {
                let n = first + f64::from(k);
                if n > last {
                    break;
                }
                let value = step.times(n) - zero as f64;
                let weight = if n.rem_euclid(parts) == 0.0 {
                    Weight::Main
                } else {
                    Weight::Fine
                };
                self.push(line, (value, value), weight);
            }
        }
    }

    fn dates(&mut self, line: &Line<'_>, epoch: i64, main: Rung, per_px: f64) {
        let fine = RUNGS
            .into_iter()
            .take_while(|r| *r != main)
            .find(|r| r.seconds() >= FINE * per_px && r.divides(main))
            .unwrap_or(main);
        for [lo, hi] in (0..).map_while(|i| line.stretch(i)) {
            let mut day = fine.floor((epoch + lo.floor() as i64).div_euclid(DAY));
            for _ in 0..super::TICKS_MAX {
                let value = (day * DAY - epoch) as f64;
                if value > hi {
                    break;
                }
                let weight = if main.floor(day) == day {
                    Weight::Main
                } else {
                    Weight::Fine
                };
                if value >= lo {
                    self.push(line, (value, value), weight);
                }
                day = fine.next(day);
            }
        }
        for tick in &mut self.list {
            // the epoch is no origin: a line there means nothing
            if tick.weight == Weight::Zero {
                tick.weight = Weight::Main;
            }
        }
    }
}

// spirit-level: allow(exact-units-quantity) a value of an axis, which is f64 in its own unit
/// Writes the moment `seconds` after `epoch` with its date, to a millisecond where it is no whole second.
pub(crate) fn write_moment(out: &mut String, epoch: i64, seconds: f64, words: &Words) {
    let whole = seconds.floor();
    if (epoch as f64 + seconds).abs() > FURTHEST || !seconds.is_finite() {
        return;
    }
    let (year, ..) = civil_from_days((epoch + whole as i64).div_euclid(DAY));
    put_moment(out, (epoch, seconds), Form::Day, &words.months);
    let decimals = if (seconds - seconds.round()).abs() < 5e-4 {
        0
    } else {
        3
    };
    let time = Form::Time {
        dated: false,
        second_decimals: Some(decimals),
    };
    // Writing into a `String` cannot fail.
    let _ = write!(out, " {year} ");
    put_moment(out, (epoch, seconds), time, &words.months);
    out.push_str(" UTC");
}

fn name(months: &[String; 12], month: i64) -> &str {
    usize::try_from(month - 1)
        .ok()
        .and_then(|i| months.get(i))
        .map_or("", String::as_str)
}

fn put_moment(out: &mut String, (epoch, value): (i64, f64), form: Form, months: &[String; 12]) {
    let decimals = match form {
        Form::Time {
            second_decimals: Some(d),
            ..
        } => d,
        _ => 0,
    };
    let tenth = decimal(1.0, decimals as i32);
    let value = (value * tenth).round() / tenth;
    let whole = value.floor();
    let unix = epoch + whole as i64;
    let (y, m, d) = civil_from_days(unix.div_euclid(DAY));
    let month = name(months, m);
    // Writing into a `String` cannot fail.
    let _ = match form {
        Form::Year => write!(out, "{y}"),
        Form::Month { dated: true } => write!(out, "{month} {y}"),
        Form::Month { dated: false } => write!(out, "{month}"),
        Form::Day | Form::Time { dated: true, .. } => write!(out, "{d} {month}"),
        Form::Time { .. } => Ok(()),
    };
    if let Form::Time {
        dated,
        second_decimals,
    } = form
    {
        let of_day = unix.rem_euclid(DAY);
        let space = if dated { " " } else { "" };
        let _ = write!(out, "{space}{:02}:{:02}", of_day / 3_600, of_day / 60 % 60);
        if second_decimals.is_some() {
            out.push(':');
            put_seconds(out, (of_day % 60) as f64 + (value - whole), decimals);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_come_back() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        for day in (-1_000_000..1_000_000).step_by(997) {
            let (y, m, d) = civil_from_days(day);
            assert_eq!(days_from_civil(y, m, d), day);
        }
    }

    #[test]
    fn every_rung_steps_over_its_own_steps() {
        for rung in RUNGS.into_iter().take(12) {
            let mut day = rung.floor(20_000);
            for _ in 0..200 {
                let next = rung.next(day);
                assert!(next > day, "{rung:?}");
                assert_eq!(rung.floor(next), next, "{rung:?}");
                assert_eq!(rung.floor(next - 1), day, "{rung:?}");
                day = next;
            }
        }
    }
}
