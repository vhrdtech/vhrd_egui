//! One value of an axis as a text: for a card, a cursor and an agent.

use crate::chart::Axis;
use crate::math::log10;
use crate::scale::{DecibelOf, Scale, TimeOrigin};
use crate::text::Words;
use crate::ticks::calendar::write_moment;
use crate::ticks::time::write_duration;
use crate::unit::{Unit, write_alone};

impl Axis {
    /// `value` with its unit, as the axis counts it: `3.27 kHz`, `−12.4 dB` of a ratio, `45°`, a date with its time, a
    /// name.
    pub fn text(&self, value: f64, words: &Words) -> String {
        let mut out = String::new();
        self.write_value(&mut out, value, words);
        out
    }

    /// Writes what [`Self::text`] gives, for a caller that keeps its `String`.
    pub fn write_value(&self, out: &mut String, value: f64, words: &Words) {
        match self.scale {
            Scale::Names => {
                let row = value.round();
                let is_row = row >= 0.0 && row < self.names.len() as f64;
                if is_row && let Some(name) = self.names.get(row as usize) {
                    out.push_str(name);
                }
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
    }
}
