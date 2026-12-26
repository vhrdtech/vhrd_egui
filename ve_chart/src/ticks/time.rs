//! Durations: seconds with a prefix, then minutes, hours and days.

use std::fmt::Write as _;

use super::even::SECONDS;
use super::{Line, Room, Ticks};
use crate::math::decimal;
use crate::scale::Scale;
use crate::text::Words;
use crate::unit::{Numbers, Unit, write_alone};

const MINUTE: f64 = 60.0;
const HOUR: f64 = 3_600.0;
const DAY: f64 = 86_400.0;

/// How the durations of an axis are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// Seconds, with a prefix.
    Seconds,
    /// `4:30`, with decimals of a second.
    Minutes { decimals: u32 },
    /// `2:15`.
    Hours,
    /// `2:15:30`, with decimals of a second.
    HoursSeconds { decimals: u32 },
    /// Whole days.
    Days,
}

impl Form {
    /// The form for durations up to `most`, a `step` apart.
    fn of(most: f64, step: f64) -> Self {
        let decimals = decimals_of(step);
        if most < 2.0 * MINUTE {
            Self::Seconds
        } else if step >= DAY {
            Self::Days
        } else if most < 2.0 * HOUR {
            Self::Minutes { decimals }
        } else if step >= MINUTE {
            Self::Hours
        } else {
            Self::HoursSeconds { decimals }
        }
    }

    fn unit(self, words: &Words) -> &str {
        match self {
            Self::Seconds => "",
            Self::Minutes { .. } => &words.minutes_seconds,
            Self::Hours => &words.hours_minutes,
            Self::HoursSeconds { .. } => &words.hours_minutes_seconds,
            Self::Days => &words.days,
        }
    }
}

/// The digits after the point that seconds a `step` apart need.
pub(super) fn decimals_of(step: f64) -> u32 {
    (0..15)
        .find(|d| step * decimal(1.0, *d) >= 1.0 - 1e-9)
        .unwrap_or(15) as u32
}

// spirit-level: allow(exact-units-quantity) a value of an axis, which is f64 in its own unit
/// Writes `seconds`, from 0 and under a minute, with `decimals`: `05`, `05.20`.
pub(super) fn put_seconds(out: &mut String, seconds: f64, decimals: u32) {
    let width = if decimals == 0 {
        2
    } else {
        3 + decimals as usize
    };
    let _ = write!(out, "{seconds:0width$.*}", decimals as usize);
}

// spirit-level: allow(exact-units-quantity) a value of an axis, which is f64 in its own unit
fn put_duration(out: &mut String, seconds: f64, form: Form) {
    let decimals = match form {
        Form::Minutes { decimals } | Form::HoursSeconds { decimals } => decimals,
        _ => 0,
    };
    // rounded before it is taken apart, or 59.9999 s would be written 0:60
    let tenth = decimal(1.0, decimals as i32);
    let all = (seconds.abs() * tenth).round() / tenth;
    if seconds < 0.0 && all > 0.0 {
        out.push('\u{2212}');
    }
    let (minutes, hours) = ((all / MINUTE).floor(), (all / HOUR).floor());
    // Writing into a `String` cannot fail.
    let _ = match form {
        Form::Seconds => Ok(()),
        Form::Days => write!(out, "{}", (all / DAY).round()),
        Form::Hours => write!(out, "{hours}:{:02}", minutes - hours * 60.0),
        Form::Minutes { .. } => write!(out, "{minutes}:"),
        Form::HoursSeconds { .. } => write!(out, "{hours}:{:02}:", minutes - hours * 60.0),
    };
    if matches!(form, Form::Minutes { .. } | Form::HoursSeconds { .. }) {
        put_seconds(out, all - minutes * MINUTE, decimals);
    }
}

// spirit-level: allow(exact-units-quantity) a value of an axis, which is f64 in its own unit
/// Writes a duration that stands alone: `1.5 ms`, `4:30 min:s`, `2:15 h:min`.
pub(crate) fn write_duration(out: &mut String, seconds: f64, words: &Words) {
    let most = seconds.abs();
    let form = if most < 2.0 * MINUTE {
        Form::Seconds
    } else if most < 2.0 * HOUR {
        Form::Minutes { decimals: 0 }
    } else if most < 10.0 * DAY {
        Form::Hours
    } else {
        Form::Days
    };
    if form == Form::Seconds {
        write_alone(out, seconds, &Unit::new("s"), true);
    } else {
        put_duration(out, seconds, form);
        out.push(' ');
        out.push_str(form.unit(words));
    }
}

impl Ticks {
    /// Ticks of an axis of durations.
    pub(super) fn durations(&mut self, line: &Line<'_>, room: &Room<'_>, want: f64) {
        let step = self.steps(line, Scale::Linear, &SECONDS, want);
        let form = Form::of(line.lo.abs().max(line.hi.abs()), step);
        if form == Form::Seconds {
            let unit = Unit::new("s");
            let mut numbers: Numbers = self.numbers;
            numbers.over(&unit, (line.lo, line.hi), step);
            self.each_number(|out, tick| numbers.write(out, tick.shown, &unit));
            numbers.write_unit(&mut self.unit, &unit);
            self.numbers = numbers;
        } else {
            self.each_number(|out, tick| put_duration(out, tick.shown, form));
            self.unit.push_str(form.unit(room.words));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duration_is_written_as_people_say_it() {
        let text = |seconds, form| {
            let mut out = String::new();
            put_duration(&mut out, seconds, form);
            out
        };
        assert_eq!(text(270.0, Form::Minutes { decimals: 0 }), "4:30");
        assert_eq!(text(65.2, Form::Minutes { decimals: 1 }), "1:05.2");
        assert_eq!(text(59.999_999_9, Form::Minutes { decimals: 0 }), "1:00");
        assert_eq!(text(-8_100.0, Form::Hours), "−2:15");
        assert_eq!(text(8_130.0, Form::HoursSeconds { decimals: 0 }), "2:15:30");
        assert_eq!(text(3.0 * DAY, Form::Days), "3");
        assert_eq!(decimals_of(0.02), 2);
        assert_eq!(decimals_of(5.0), 0);
    }
}
