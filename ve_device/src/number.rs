//! Numbers as a panel writes them: a [`Reading`] of `ve_dash` with the decimals and the prefixes a panel needs.

use egui::{Id, Ui};
use exact_units::format::{Decimals, Field, SignPlace};
use exact_units::tree::Tree;
use exact_units::units::{Ampere, Second, Volt, Watt};
use exact_units::{Prefix, Unit as _};
use ve_dash::{Reading, ReadingText};

/// What stands for a number that is not known.
pub(crate) const NOTHING: &str = "–";
/// The smallest current, power, charge and energy with a prefix of its own: what is less stays in thousandths.
const MILLI: f64 = 1e-3;
/// The seconds of an hour: coulombs in an ampere hour, joules in a watt hour.
const HOUR: f64 = 3600.0;

exact_units::unit! {
    /// Charge as a battery's label gives it.
    struct AmpereHour = "Ah" (prefixes decimal), [s 1, a 1], Exact(3600 / 1);
    /// Energy as a battery's label gives it.
    struct WattHour = "Wh" (prefixes decimal), [kg 1, m 2, s -2], Exact(3600 / 1);
}

/// A value to write in a panel. The part that draws it keeps the places of its digits, sign and unit.
///
/// A current, a power, a charge and an energy are in thousandths up to 1.2 of the whole unit. A live one that is in
/// the whole unit goes back to thousandths under 0.8.
///
/// ```
/// use ve_device::Number;
/// assert_eq!(Number::amps(Some(0.069)).to_string(), "69.0 mA");
/// assert_eq!(Number::amps(Some(1.39)).to_string(), "1.390 A");
/// assert_eq!(Number::volts(None).to_string(), "– V");
/// ```
#[derive(Clone, Debug)]
pub struct Number(Content);

#[derive(Clone, Debug)]
enum Content {
    Reading(Reading),
    Text { text: Option<String>, unit: String },
}

impl Number {
    /// A voltage in volts, three decimals.
    pub fn volts(volts: Option<f64>) -> Self {
        Self::of(volts, Volt::EXPR, Prefix::Unit, 3)
    }

    /// A current in amperes: in milliamperes with one decimal, in amperes with three.
    pub fn amps(amps: Option<f64>) -> Self {
        Self::whole_or_milli(amps, Ampere::EXPR, 1)
    }

    /// A power in watts: in whole milliwatts, in watts with three decimals.
    pub fn watts(watts: Option<f64>) -> Self {
        Self::whole_or_milli(watts, Watt::EXPR, 0)
    }

    /// A charge in coulombs, written in ampere hours: in mAh with two decimals, in Ah with three.
    ///
    /// ```
    /// use ve_device::Number;
    /// assert_eq!(Number::amp_hours(Some(45.288)).to_string(), "12.58 mAh");
    /// ```
    pub fn amp_hours(coulombs: Option<f64>) -> Self {
        Self::whole_or_milli(coulombs.map(|c| c / HOUR), AmpereHour::EXPR, 2)
    }

    /// An energy in joules, written in watt hours: in mWh with two decimals, in Wh with three.
    ///
    /// ```
    /// use ve_device::Number;
    /// assert_eq!(Number::watt_hours(Some(13_449.6)).to_string(), "3.736 Wh");
    /// ```
    pub fn watt_hours(joules: Option<f64>) -> Self {
        Self::whole_or_milli(joules.map(|j| j / HOUR), WattHour::EXPR, 2)
    }

    /// `value` in `unit` with three decimals, or in its thousandths with `milli_decimals`.
    fn whole_or_milli(
        value: Option<f64>,
        unit: impl Tree<'static> + Send + Sync + 'static,
        milli_decimals: i8,
    ) -> Self {
        let decimals = Decimals::DownTo {
            step: -3 - milli_decimals,
            most: 3,
        };
        Self::from(Reading::new(Field::live(decimals), value, unit).least(MILLI))
    }

    /// A time in seconds that is set, not measured: in µs, ms or s with about three digits, `155 ms`.
    pub fn secs(secs: Option<f64>) -> Self {
        let s = secs.unwrap_or(1e-3).abs();
        let (prefix, decimals) = match s {
            s if s < 0.999_5e-3 => (Prefix::Micro, 0),
            s if s < 0.099_9 => (Prefix::Milli, 1),
            s if s < 0.999_5 => (Prefix::Milli, 0),
            s if s < 9.995 => (Prefix::Unit, 2),
            _ => (Prefix::Unit, 1),
        };
        Self::of(secs, Second::EXPR, prefix, decimals)
    }

    /// Any quantity: `value` in the plain `unit`, written in `prefix` with `decimals`. For other rules, make it from a
    /// [`Reading`].
    pub fn of(
        value: Option<f64>,
        unit: impl Tree<'static> + Send + Sync + 'static,
        prefix: Prefix,
        decimals: u8,
    ) -> Self {
        let field = Field::live(Decimals::Places(decimals)).prefix(prefix);
        Self::from(Reading::new(field, value, unit))
    }

    /// A whole number of something: `Number::count(Some(115_200), "baud")`.
    pub fn count(value: Option<i64>, unit: &str) -> Self {
        let field = Field::live(Decimals::Places(0)).sign(SignPlace::WhenNegative);
        Self::from(Reading::plain(field, value, unit))
    }

    /// A value that is no number but stands in a number's place: a version, an address.
    pub fn text(text: Option<impl Into<String>>, unit: impl Into<String>) -> Self {
        Self(Content::Text {
            text: text.map(Into::into),
            unit: unit.into(),
        })
    }

    /// The same quantity with its value taken away.
    pub(crate) fn unknown(self) -> Self {
        Self(match self.0 {
            Content::Reading(reading) => Content::Reading(reading.unknown()),
            Content::Text { unit, .. } => Content::Text { text: None, unit },
        })
    }

    /// It as the place `id` writes it now: digits and unit apart, for a part that draws its own face. The place keeps
    /// the digits, sign and unit where they were, so give each place an id of its own.
    pub fn written(&self, ui: &Ui, id: Id) -> ReadingText {
        match &self.0 {
            Content::Reading(reading) => reading.text(ui, id),
            Content::Text { text, unit } => ReadingText::of_text(text.as_deref(), unit),
        }
    }
}

impl From<Reading> for Number {
    fn from(reading: Reading) -> Self {
        Self(Content::Reading(reading))
    }
}

impl std::fmt::Display for Number {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Content::Reading(reading) => reading.fmt(f),
            Content::Text { text, unit } => ReadingText::of_text(text.as_deref(), unit).fmt(f),
        }
    }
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
        assert_eq!(Number::amps(Some(0.0)).to_string(), "0.0 mA");
        assert_eq!(Number::amps(Some(-3e-6)).to_string(), "0.0 mA");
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
        let baud = Number::count(Some(115_200), "baud");
        assert_eq!(baud.to_string(), "115\u{2009}200 baud");
        assert_eq!(Number::count(Some(-999), "").to_string(), "−999");
        let long = Number::of(Some(1_234_567.123_45), Volt::EXPR, Prefix::Unit, 5);
        assert_eq!(long.to_string(), "1\u{2009}234\u{2009}567.12345 V");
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
        assert_eq!(Number::volts(Some(f64::NAN)).to_string(), "– V");
    }
}
