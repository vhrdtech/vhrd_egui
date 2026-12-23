//! Numbers as a panel writes them: fixed decimals, a real minus, a thin space between thousands, the unit apart.

use exact_units::format::{Digits, Format, Minus};
use exact_units::tree::Tree;
use exact_units::units::{Ampere, Second, Volt, Watt};
use exact_units::{Prefix, Unit as _};

/// What stands for a number that is not known.
pub(crate) const NOTHING: &str = "–";
/// From here on a current is in amperes and a power in watts, below in thousandths; charge and energy too.
const WHOLE_UNIT_FROM: f64 = 1.2;
/// The space between thousands.
const THIN_SPACE: char = '\u{2009}';
/// The seconds of an hour: coulombs in an ampere hour, joules in a watt hour.
const HOUR: f64 = 3600.0;

exact_units::unit! {
    /// Charge as a battery's label gives it.
    struct AmpereHour = "Ah" (prefixes decimal), [s 1, a 1], Exact(3600 / 1);
    /// Energy as a battery's label gives it.
    struct WattHour = "Wh" (prefixes decimal), [kg 1, m 2, s -2], Exact(3600 / 1);
}

/// A value written for a panel: its digits and its unit apart, so the unit keeps its place.
///
/// ```
/// use ve_device::Number;
/// assert_eq!(Number::amps(Some(0.069)).to_string(), "69.0 mA");
/// assert_eq!(Number::amps(Some(1.39)).to_string(), "1.390 A");
/// assert_eq!(Number::volts(None).to_string(), "– V");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Number {
    digits: Option<String>,
    unit: String,
}

impl Number {
    /// A voltage in volts, three decimals.
    pub fn volts(volts: Option<f64>) -> Self {
        Self::of(volts, &Volt::EXPR, Prefix::Unit, 3)
    }

    /// A current in amperes: below 1.2 A in milliamperes with one decimal, from there in amperes with three.
    pub fn amps(amps: Option<f64>) -> Self {
        Self::whole_or_milli(amps, &Ampere::EXPR, 1)
    }

    /// A power in watts: below 1.2 W in whole milliwatts, from there in watts with three decimals.
    pub fn watts(watts: Option<f64>) -> Self {
        Self::whole_or_milli(watts, &Watt::EXPR, 0)
    }

    /// A charge in coulombs, written in ampere hours: below 1.2 Ah in mAh with two decimals, from there in Ah with
    /// three.
    ///
    /// ```
    /// use ve_device::Number;
    /// assert_eq!(Number::amp_hours(Some(45.288)).to_string(), "12.58 mAh");
    /// ```
    pub fn amp_hours(coulombs: Option<f64>) -> Self {
        Self::whole_or_milli(coulombs.map(|c| c / HOUR), &AmpereHour::EXPR, 2)
    }

    /// An energy in joules, written in watt hours: below 1.2 Wh in mWh with two decimals, from there in Wh with three.
    ///
    /// ```
    /// use ve_device::Number;
    /// assert_eq!(Number::watt_hours(Some(13_449.6)).to_string(), "3.736 Wh");
    /// ```
    pub fn watt_hours(joules: Option<f64>) -> Self {
        Self::whole_or_milli(joules.map(|j| j / HOUR), &WattHour::EXPR, 2)
    }

    /// `value` in `unit` with three decimals, or below 1.2 in its thousandths with `milli_decimals`.
    fn whole_or_milli<'t>(value: Option<f64>, unit: &impl Tree<'t>, milli_decimals: u8) -> Self {
        if value.is_some_and(|v| v.abs() >= WHOLE_UNIT_FROM) {
            Self::of(value, unit, Prefix::Unit, 3)
        } else {
            Self::of(value, unit, Prefix::Milli, milli_decimals)
        }
    }

    /// A time in seconds, written in µs, ms or s with about three digits: `155 ms`.
    pub fn secs(secs: Option<f64>) -> Self {
        let s = secs.unwrap_or(1e-3).abs();
        let (prefix, decimals) = match s {
            s if s < 0.999_5e-3 => (Prefix::Micro, 0),
            s if s < 0.099_9 => (Prefix::Milli, 1),
            s if s < 0.999_5 => (Prefix::Milli, 0),
            s if s < 9.995 => (Prefix::Unit, 2),
            _ => (Prefix::Unit, 1),
        };
        Self::of(secs, &Second::EXPR, prefix, decimals)
    }

    /// Any quantity: `value` in the plain `unit`, written in `prefix` with `decimals`.
    pub fn of<'t>(value: Option<f64>, unit: &impl Tree<'t>, prefix: Prefix, decimals: u8) -> Self {
        let format = Format::new()
            .digits(Digits::Decimals(decimals))
            .minus(Minus::Sign)
            .prefix(prefix);
        Self {
            digits: value
                .filter(|v| v.is_finite())
                .map(|v| grouped(&format.number(v, unit).to_string())),
            unit: format.unit(unit).to_string(),
        }
    }

    /// A whole number of something: `Number::count(Some(115_200), "baud")`.
    pub fn count(value: Option<i64>, unit: impl Into<String>) -> Self {
        let digits = value.map(|v| {
            let sign = if v < 0 { "−" } else { "" };
            grouped(&format!("{sign}{}", v.unsigned_abs()))
        });
        Self {
            digits,
            unit: unit.into(),
        }
    }

    /// A value that is no number but stands in a number's place: a version, an address.
    pub fn text(text: Option<impl Into<String>>, unit: impl Into<String>) -> Self {
        Self {
            digits: text.map(Into::into),
            unit: unit.into(),
        }
    }

    /// The digits, or a dash while the value is not known.
    pub fn digits(&self) -> &str {
        self.digits.as_deref().unwrap_or(NOTHING)
    }

    /// The unit; it stays while the value is not known.
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// The widest unit this quantity may show, so that what stands beside it keeps its place when the prefix changes.
    pub(crate) fn unit_room(&self) -> &str {
        match self.unit() {
            "Ah" => "mAh",
            "Wh" => "mWh",
            unit if unit.chars().count() < 2 => "mA",
            unit => unit,
        }
    }

    /// The same quantity with its value taken away.
    pub(crate) fn unknown(&self) -> Self {
        Self {
            digits: None,
            unit: self.unit.clone(),
        }
    }
}

impl std::fmt::Display for Number {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.digits())?;
        if !self.unit.is_empty() {
            write!(f, " {}", self.unit)?;
        }
        Ok(())
    }
}

/// `number` with a thin space between the thousands before its point.
fn grouped(number: &str) -> String {
    let (whole, rest) = match number.find('.') {
        Some(at) => number.split_at(at),
        None => (number, ""),
    };
    let digits = whole.chars().filter(char::is_ascii_digit).count();
    let mut out = String::with_capacity(number.len() + digits);
    let mut left = digits;
    for c in whole.chars() {
        if c.is_ascii_digit() {
            if left != digits && left.is_multiple_of(3) {
                out.push(THIN_SPACE);
            }
            left -= 1;
        }
        out.push(c);
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_current_changes_its_unit_at_one_point_two() {
        assert_eq!(Number::amps(Some(1.19)).to_string(), "1\u{2009}190.0 mA");
        assert_eq!(Number::amps(Some(1.2)).to_string(), "1.200 A");
        assert_eq!(Number::amps(Some(-0.2463)).to_string(), "−246.3 mA");
        assert_eq!(Number::amps(None).to_string(), "– mA");
    }

    #[test]
    fn a_charge_and_an_energy_change_their_unit_at_one_point_two() {
        let charge = |ah: f64| Number::amp_hours(Some(ah * 3600.0)).to_string();
        assert_eq!(charge(0.0), "0.00 mAh");
        assert_eq!(charge(0.7412), "741.20 mAh");
        assert_eq!(charge(1.25), "1.250 Ah");
        assert_eq!(charge(-0.0214), "−21.40 mAh");
        assert_eq!(Number::amp_hours(None).to_string(), "– mAh");
        let energy = |wh: f64| Number::watt_hours(Some(wh * 3600.0)).to_string();
        assert_eq!(energy(0.06387), "63.87 mWh");
        assert_eq!(energy(3.736), "3.736 Wh");
        assert_eq!(energy(-1.3), "−1.300 Wh");
        assert_eq!(Number::watt_hours(None).to_string(), "– mWh");
    }

    #[test]
    fn thousands_stand_apart_and_decimals_do_not() {
        assert_eq!(
            Number::count(Some(115_200), "baud").digits(),
            "115\u{2009}200"
        );
        assert_eq!(Number::count(Some(-999), "").to_string(), "−999");
        assert_eq!(grouped("1234567.12345"), "1\u{2009}234\u{2009}567.12345");
    }

    #[test]
    fn a_time_keeps_about_three_digits() {
        let said = |s| Number::secs(Some(s)).to_string();
        assert_eq!(said(10e-6), "10 µs");
        assert_eq!(said(1e-3), "1.0 ms");
        assert_eq!(said(0.5), "500 ms");
        assert_eq!(said(2.5), "2.50 s");
        assert_eq!(said(60.0), "60.0 s");
    }

    #[test]
    fn not_a_number_is_not_known() {
        assert_eq!(Number::volts(Some(f64::NAN)).digits(), NOTHING);
    }
}
