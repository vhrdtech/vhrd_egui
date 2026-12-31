//! One value of an axis as a text: for a card, a cursor and an agent.

use ve_ruler::tag::last_place;

use crate::chart::Axis;
use crate::math::{decade, decimal, log10};
use crate::scale::{DecibelOf, Scale, Span, TimeOrigin};
use crate::text::Words;
use crate::ticks::calendar::{write_moment, write_moment_to};
use crate::ticks::time::write_duration;
use crate::unit::{Numbers, Unit, write_alone};

impl Axis {
    /// `value` with its unit, as the axis counts it: `3.27 kHz`, `−12.4 dB` of a ratio, `45°`, a date with its time, a
    /// name.
    pub fn text(&self, value: f64, words: &Words) -> String {
        let mut out = String::new();
        self.write_value(&mut out, value, words);
        out
    }

    /// Writes `value` as exact as a point of the axis is, `per_point` of it: for the tag at the pointer. An even axis
    /// writes it as its own `numbers`, with one prefix and the same decimals anywhere.
    pub(crate) fn write_at(
        &self,
        out: &mut String,
        (value, per_point): (f64, f64),
        (numbers, span): (Numbers, Span),
        words: &Words,
    ) {
        let place = last_place(per_point);
        match self.scale {
            Scale::Time(TimeOrigin::Calendar { epoch }) => {
                let decimals = (per_point < 60.0).then(|| (-place).clamp(0, 9) as u32);
                write_moment_to(out, (epoch, value), decimals, words);
            }
            Scale::Linear | Scale::Decibel(DecibelOf::Level) | Scale::SquareRoot => {
                let ends = (span.lo(), span.hi());
                write_even(out, (value, per_point), (numbers, ends), &self.unit);
            }
            Scale::Angle(unit) => {
                let degrees = unit.degrees();
                let shown = to_place(value * degrees, last_place(per_point * degrees));
                write_alone(out, shown, &Unit::none(), false);
                out.push('°');
            }
            Scale::Decibel(of) => {
                let factor = if of == DecibelOf::Power { 10.0 } else { 20.0 };
                let per_point = per_point / value * factor / std::f64::consts::LN_10;
                let level = to_place(factor * log10(value), last_place(per_point));
                write_alone(out, level, &Unit::new("dB"), true);
            }
            Scale::Probability(_) => {
                let percent = to_place(value * 100.0, last_place(per_point * 100.0));
                write_alone(out, percent, &Unit::none(), false);
                out.push_str(" %");
            }
            Scale::Names => self.write_value(out, value, words),
            _ => self.write_value(out, to_place(value, place), words),
        }
    }

    /// Writes what [`Self::text`] gives, for a caller that keeps its `String`.
    pub fn write_value(&self, out: &mut String, value: f64, words: &Words) {
        match self.scale {
            Scale::Names => {
                out.push_str(self.name_at(value).unwrap_or_default());
            }
            Scale::Time(TimeOrigin::Calendar { epoch }) => write_moment(out, epoch, value, words),
            Scale::Time(TimeOrigin::Start) => write_duration(out, value, words),
            Scale::Angle(unit) => {
                write_alone(out, value * unit.degrees(), &Unit::none(), false);
                out.push('°');
            }
            Scale::Decibel(DecibelOf::Power) if value > 0.0 => {
                write_alone(out, 10.0 * log10(value), &Unit::new("dB"), true);
            }
            Scale::Decibel(DecibelOf::Amplitude) if value > 0.0 => {
                write_alone(out, 20.0 * log10(value), &Unit::new("dB"), true);
            }
            Scale::Probability(_) => {
                write_alone(out, value * 100.0, &Unit::none(), false);
                out.push_str(" %");
            }
            _ => write_alone(out, value, &self.unit, true),
        }
    }
}

/// `value` rounded to the decimal `place`: −2 for hundredths.
fn to_place(value: f64, place: i32) -> f64 {
    // no negative zero, which would write its sign
    decimal(decimal(value, -place).round(), place) + 0.0
}

/// Writes `value` of an even axis with its unit, as exact as `per_point`, with the prefix of the axis' `numbers`, which
/// it has over its ends.
pub(crate) fn write_even(
    out: &mut String,
    (value, per_point): (f64, f64),
    (mut numbers, ends): (Numbers, (f64, f64)),
    unit: &Unit,
) {
    /// The digits of a float.
    const DIGITS: i32 = 15;
    let most = ends.0.abs().max(ends.1.abs()).max(f64::MIN_POSITIVE);
    let place = last_place(per_point).max(decade(most) - DIGITS);
    let value = to_place(value, place);
    if numbers.has_factor() {
        // the power of ten of the title would stand between a number and its unit
        write_alone(out, value, unit, true);
        return;
    }
    numbers.over(unit, ends, decimal(1.0, place));
    numbers.write(out, value, unit);
    if !unit.symbol().is_empty() {
        out.push(' ');
        numbers.write_unit(out, unit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::AngleUnit;

    #[test]
    fn a_value_is_told_as_its_axis_counts() {
        let words = Words::default();
        let text = |axis: &Axis, v: f64| axis.text(v, &words);
        let on = |scale| Axis::new("a", "V").scale(scale);
        assert_eq!(text(&on(Scale::Linear), 0.0125), "12.5 mV");
        assert_eq!(
            text(&on(Scale::Decibel(DecibelOf::Amplitude)), 0.1),
            "−20 dB"
        );
        assert_eq!(text(&on(Scale::Angle(AngleUnit::Turns)), 0.125), "45°");
        let start = on(Scale::Time(TimeOrigin::Start));
        assert_eq!(text(&start, 0.0015), "1.5 ms");
        assert_eq!(text(&start, 270.0), "4:30 min:s");
        assert_eq!(text(&start, 8_100.0), "2:15 h:min");
        let epoch = 1_792_000_000;
        let calendar = on(Scale::Time(TimeOrigin::Calendar { epoch }));
        assert_eq!(text(&calendar, 0.0), "14 Oct 2026 17:46:40 UTC");
        assert_eq!(text(&calendar, 0.25), "14 Oct 2026 17:46:40.250 UTC");
        let names = Axis::of_names("Sender", ["host", "motor"]);
        assert_eq!(text(&names, 1.2), "motor");
        assert_eq!(text(&names, 7.0), "");
        let few = Axis::of_names_at("Row", [(4.0, "a"), (4.0, "twice"), (900.0, "b")]);
        assert_eq!(["a", "", "b"], [4.2, 5.0, 900.0].map(|v| text(&few, v)));
    }
}
