//! Times of day and dates, UTC with days of 86 400 s, on the calendar of [`ve_ruler`].

use std::fmt::Write as _;

use ve_ruler::date::civil_from_days;
use ve_ruler::ladder::nests;
use ve_ruler::{Grid, Instant, Rung};

use super::even::{SECONDS, Step, fine_of, ladder};
use super::time::{decimals_of, put_seconds};
use super::{Along, FINE, Finest, GAP_ACROSS, Group, Label, Line, Room, Ticks, Weight};
use crate::math::decimal;
use crate::text::Words;

const DAY: i64 = 86_400;
/// The furthest moment with a date, in seconds from 1970: about 30 million years, far from the ends of an `i64`.
const FURTHEST: f64 = 1e15;

/// The steps of dates: those of the ruler's ladder, and the halves and doubles that a chart has room for.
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

/// The instant at which `day` starts, counted from 1 Jan 1970.
fn midnight(day: i64) -> Instant {
    Instant {
        sec: i128::from(day * DAY),
        sub: 0,
    }
}

/// The day of `instant`: no axis reaches further than an `i64` has days ([`FURTHEST`]).
fn day_of(instant: Instant) -> i64 {
    i64::try_from(instant.sec.div_euclid(i128::from(DAY))).unwrap_or(i64::MAX / DAY)
}

/// The last step of `rung` at or before `day`.
fn floor(rung: Rung, day: i64) -> i64 {
    day_of(rung.floor(midnight(day), midnight(0), &Grid::SECONDS))
}

/// The step of `rung` after `day`, which is one.
fn next(rung: Rung, day: i64) -> i64 {
    day_of(rung.next(midnight(day), &Grid::SECONDS))
}

/// The date of `day`: year, month and day.
fn date(day: i64) -> (i128, i128, i128) {
    civil_from_days(i128::from(day))
}

/// How the moments of an axis are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// A time of day, with its date where the axis shows more than one, and seconds with so many decimals.
    Time {
        dated: bool,
        second_decimals: Option<u32>,
    },
    /// The seconds of a minute, with so many decimals: `:46.25`.
    Seconds(u32),
    /// The day of a month alone.
    DayAlone,
    Day,
    Month {
        dated: bool,
    },
    Year,
}

/// What the numbers of a row under an axis have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Common {
    Minute,
    Day,
    Month,
    Year,
}

impl Common {
    /// The start of the stretch that `unix` is in, in seconds from 1970.
    fn floor(self, unix: i64) -> i64 {
        let day = unix.div_euclid(DAY);
        match self {
            Self::Minute => unix - unix.rem_euclid(60),
            Self::Day => day * DAY,
            Self::Month => floor(Rung::Months(1), day) * DAY,
            Self::Year => floor(Rung::Years(1), day) * DAY,
        }
    }

    /// The start of the stretch after the one that starts at `unix`.
    fn next(self, unix: i64) -> i64 {
        let day = unix.div_euclid(DAY);
        match self {
            Self::Minute => unix + 60,
            Self::Day => unix + DAY,
            Self::Month => next(Rung::Months(1), day) * DAY,
            Self::Year => next(Rung::Years(1), day) * DAY,
        }
    }
}

/// The two rows of an axis across: how its numbers are written, and what the row under them says; `None` where the
/// numbers say all.
fn two_rows(form: Form, step: f64) -> Option<(Form, Common)> {
    /// From this step up a minute is too short on screen for its date.
    const MINUTE_STEP: f64 = 5.0;
    match form {
        Form::Time {
            second_decimals: Some(d),
            ..
        } if step < MINUTE_STEP => Some((Form::Seconds(d), Common::Minute)),
        Form::Time {
            second_decimals, ..
        } => Some((
            Form::Time {
                dated: false,
                second_decimals,
            },
            Common::Day,
        )),
        Form::Day => Some((Form::DayAlone, Common::Month)),
        Form::Month { .. } => Some((Form::Month { dated: false }, Common::Year)),
        Form::Seconds(_) | Form::DayAlone | Form::Year => None,
    }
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
        let (first, last) = (date(day(line.lo)), date(day(line.hi)));
        let small = ladder(&SECONDS, least).find(|s| s.value() >= least && s.value() < DAY as f64);
        let form = if let Some(step) = small {
            self.times_of_day(line, epoch, step, per_px);
            let second_decimals = (step.value() < 60.0).then(|| decimals_of(step.value()));
            Form::Time {
                dated: first != last,
                second_decimals,
            }
        } else {
            let main = RUNGS.into_iter().find(|r| r.nominal().get() >= least);
            let main = main.unwrap_or(Rung::Years(1_000_000));
            self.dates(line, epoch, main, per_px);
            match main {
                Rung::Days(_) => Form::Day,
                Rung::Months(_) => Form::Month {
                    dated: first.0 != last.0,
                },
                _ => Form::Year,
            }
        };
        let step = small.map_or(DAY as f64, Step::value);
        if room.along == Along::Across
            && let Some((fine, common)) = two_rows(form, step)
        {
            self.each_number(|out, tick| {
                put_moment(out, (epoch, tick.value), fine, &room.words.months)
            });
            self.common(line, epoch, room, common);
            self.unit.push_str("UTC");
            return;
        }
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
            _ => write!(self.unit, "UTC"),
        };
    }

    /// The row under the numbers: what they have in common, at the start of each stretch and at the axis' own start,
    /// as long as the stretch has room for it. One is always there.
    fn common(&mut self, line: &Line<'_>, epoch: i64, room: &Room<'_>, common: Common) {
        let months = &room.words.months;
        let mut longest: Option<(f32, Group)> = None;
        let mut start = common.floor(epoch + line.lo.floor() as i64);
        for _ in 0..super::TICKS_MAX {
            let next = common.next(start);
            let [from, to] = [start, next].map(|t| (t - epoch) as f64);
            if from > line.hi {
                break;
            }
            let ends = [from, to].map(|v| line.px(v.clamp(line.lo, line.hi)));
            let at = start;
            start = next;
            let [Some(a), Some(b)] = ends else { continue };
            let text = self.texts.len();
            let year = date(at.div_euclid(DAY)).0;
            match common {
                Common::Minute | Common::Day => {
                    put_moment(&mut self.texts, (at, 0.0), Form::Day, months);
                    self.texts.push(' ');
                }
                Common::Month => {
                    put_moment(
                        &mut self.texts,
                        (at, 0.0),
                        Form::Month { dated: false },
                        months,
                    );
                    self.texts.push(' ');
                }
                Common::Year => {}
            }
            // Writing into a `String` cannot fail.
            let _ = write!(self.texts, "{year}");
            if common == Common::Minute {
                let time = Form::Time {
                    dated: false,
                    second_decimals: None,
                };
                self.texts.push(' ');
                put_moment(&mut self.texts, (at, 0.0), time, months);
            }
            let width = room.measure.width(&self.texts[text..], room.size);
            let ends = [a.min(b) as f32, a.max(b) as f32];
            let group = Group {
                ends,
                has_start: from >= line.lo,
                label: Label {
                    from: text as u32,
                    to: self.texts.len() as u32,
                    width,
                    at: ends[0] + width / 2.0,
                },
            };
            let long = ends[1] - ends[0];
            if long >= width + GAP_ACROSS {
                self.groups.push(group);
            }
            if longest.is_none_or(|(most, _)| long > most) {
                longest = Some((long, group));
            }
        }
        if self.groups.is_empty()
            && let Some((_, mut group)) = longest
        {
            group.label.at = room.middle(group.label.at, group.label.width);
            self.groups.push(group);
        }
    }

    fn times_of_day(&mut self, line: &Line<'_>, epoch: i64, main: Step, per_px: f64) {
        let (step, parts) = fine_of(&SECONDS, main, FINE * per_px).unwrap_or((main, 1.0));
        // whole steps count from midnight; parts of a second from the epoch, a whole second
        let zero = match (step, main) {
            (Step::Whole(_), _) => epoch.rem_euclid(DAY),
            _ => epoch.rem_euclid(main.value().max(1.0) as i64),
        };
        self.finest = Some(Finest {
            step,
            is_time: true,
            per_px,
            least: 0.0,
            zero: zero as f64,
        });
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
            .find(|r| r.nominal().get() >= FINE * per_px && nests(*r, main))
            .unwrap_or(main);
        for [lo, hi] in (0..).map_while(|i| line.stretch(i)) {
            let mut day = floor(fine, (epoch + lo.floor() as i64).div_euclid(DAY));
            for _ in 0..super::TICKS_MAX {
                let value = (day * DAY - epoch) as f64;
                if value > hi {
                    break;
                }
                let weight = if floor(main, day) == day {
                    Weight::Main
                } else {
                    Weight::Fine
                };
                if value >= lo {
                    self.push(line, (value, value), weight);
                }
                day = next(fine, day);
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
    let decimals = if (seconds - seconds.round()).abs() < 5e-4 {
        0
    } else {
        3
    };
    write_moment_to(out, (epoch, seconds), Some(decimals), words);
}

/// Writes the moment `seconds` after `epoch` with its date, its seconds with so many decimals or without them.
pub(crate) fn write_moment_to(
    out: &mut String,
    (epoch, seconds): (i64, f64),
    second_decimals: Option<u32>,
    words: &Words,
) {
    let whole = seconds.floor();
    if (epoch as f64 + seconds).abs() > FURTHEST || !seconds.is_finite() {
        return;
    }
    let (year, ..) = date((epoch + whole as i64).div_euclid(DAY));
    put_moment(out, (epoch, seconds), Form::Day, &words.months);
    let time = Form::Time {
        dated: false,
        second_decimals,
    };
    // Writing into a `String` cannot fail.
    let _ = write!(out, " {year} ");
    put_moment(out, (epoch, seconds), time, &words.months);
    out.push_str(" UTC");
}

fn name(months: &[String; 12], month: i128) -> &str {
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
        }
        | Form::Seconds(d) => d,
        _ => 0,
    };
    let tenth = decimal(1.0, decimals as i32);
    let value = (value * tenth).round() / tenth;
    let whole = value.floor();
    let unix = epoch + whole as i64;
    let (y, m, d) = date(unix.div_euclid(DAY));
    let month = name(months, m);
    // Writing into a `String` cannot fail.
    let _ = match form {
        Form::Year => write!(out, "{y}"),
        Form::Month { dated: true } => write!(out, "{month} {y}"),
        Form::Month { dated: false } => write!(out, "{month}"),
        Form::Day | Form::Time { dated: true, .. } => write!(out, "{d} {month}"),
        Form::DayAlone => write!(out, "{d}"),
        Form::Time { .. } | Form::Seconds(_) => Ok(()),
    };
    if matches!(form, Form::Seconds(_)) {
        out.push(':');
        let of_minute = unix.rem_euclid(60) as f64;
        put_seconds(out, of_minute + (value - whole), decimals);
    }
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
    fn every_rung_steps_over_its_own_steps() {
        for rung in RUNGS.into_iter().take(12) {
            let mut day = floor(rung, 20_000);
            for _ in 0..200 {
                let after = next(rung, day);
                assert!(after > day, "{rung:?}");
                assert_eq!(floor(rung, after), after, "{rung:?}");
                assert_eq!(floor(rung, after - 1), day, "{rung:?}");
                day = after;
            }
        }
    }
}
