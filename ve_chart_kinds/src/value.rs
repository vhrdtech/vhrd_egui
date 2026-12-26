//! A value that was read, with its error.

use ve_chart::Unit;

/// A value and how far it may be off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    /// The value.
    pub value: f64,
    /// Its standard error; `None` where the data do not tell it.
    pub error: Option<f64>,
}

impl Value {
    /// `value` with its standard `error`.
    pub fn new(value: f64, error: f64) -> Self {
        Self {
            value,
            error: Some(error),
        }
    }

    /// `value` without a known error.
    pub fn exact(value: f64) -> Self {
        Self { value, error: None }
    }

    /// It times `factor`, an exact number.
    #[must_use]
    pub fn times(self, factor: f64) -> Self {
        Self {
            value: self.value * factor,
            error: self.error.map(|e| e * factor.abs()),
        }
    }

    /// It in `unit`, both numbers with one prefix and to the same digit: `3.3012 V ± 0.0024 V`.
    ///
    /// The error has two digits, or one where the second is 0. Where the unit takes no prefix, a long number shares its
    /// power of ten with its error: `(5.502 ± 0.073)·10⁻⁴`.
    pub fn text(&self, unit: &Unit) -> String {
        let known = self.error.filter(|e| *e > 0.0 && e.is_finite());
        let Some(error) = known.filter(|_| self.value.is_finite()) else {
            return unit.text(self.value);
        };
        let error = rounded(error, 1);
        // the place of its last digit that is not 0
        let last = decade(error) - i32::from(error != rounded(error, 0));
        let largest = self.value.abs().max(error);
        let power = decade(largest);
        if !unit.takes_prefix() && !(-3..=4).contains(&power) {
            let [value, error] = aligned([self.value, error], last, power);
            let gap = if unit.symbol().is_empty() { "" } else { " " };
            let ten = Unit::none().text(shifted(1.0, power));
            return format!("({value} ± {error})·{ten}{gap}{}", unit.symbol());
        }
        let (power, symbol) = prefix(rounded(largest, digits_to(largest, last)), unit);
        let [value, error] = aligned([self.value, error], last, power);
        format!("{value}{symbol} ± {error}{symbol}")
    }
}

/// The power of ten that `unit` takes out of `value`, and the unit with its prefix as it follows a number.
fn prefix(value: f64, unit: &Unit) -> (i32, String) {
    // the six digits of a number that stands alone
    let value = rounded(value, 5);
    let text = unit.text(value);
    let is_number = |c: char| c.is_ascii_digit() || c == '.' || c == '\u{2009}';
    let end = text.find(|c| !is_number(c)).unwrap_or(text.len());
    let number: String = text[..end].chars().filter(|c| *c != '\u{2009}').collect();
    let shown = number.parse().map_or(0, decade);
    (decade(value) - shown, text[end..].to_owned())
}

/// How many digits `value` has after its first one, down to the digit ten to the `last`.
fn digits_to(value: f64, last: i32) -> usize {
    usize::try_from(decade(value) - last).unwrap_or(0)
}

/// `values` over ten to the `power`, each written down to the digit ten to the `last`.
fn aligned(values: [f64; 2], last: i32, power: i32) -> [String; 2] {
    let decimals = usize::try_from(power - last).unwrap_or(0);
    values.map(|v| {
        let digits = usize::try_from(decade(v) - last);
        // less than the last digit is 0 or 1 of it, which the decimals decide
        let v = digits.map_or(v, |digits| rounded(v, digits));
        let text = format!("{:.decimals$}", shifted(v, -power).abs());
        let is_zero = text.bytes().all(|b| matches!(b, b'0' | b'.'));
        let sign = if v < 0.0 && !is_zero { "\u{2212}" } else { "" };
        format!("{sign}{}", grouped(&text))
    })
}

/// A number of five digits or more before the point in groups of three, as on an axis.
fn grouped(text: &str) -> String {
    let whole = text.find('.').unwrap_or(text.len());
    if whole < 5 {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len() + whole);
    for (i, c) in text.char_indices() {
        if i > 0 && i < whole && (whole - i).is_multiple_of(3) {
            out.push('\u{2009}');
        }
        out.push(c);
    }
    out
}

/// `value` with three digits, as many as a name in a chart has room for.
pub(crate) fn short(value: f64, unit: &Unit) -> String {
    unit.text(rounded(value, 2))
}

/// `value` with `digits` after its first one. Rust rounds decimals exactly, the same on every target.
fn rounded(value: f64, digits: usize) -> f64 {
    format!("{value:.*e}", digits.min(17))
        .parse()
        .unwrap_or(value)
}

/// `value` times a power of ten, by its decimals.
fn shifted(value: f64, power: i32) -> f64 {
    let text = format!("{value:e}");
    text.split_once('e')
        .and_then(|(digits, e)| Some((digits, e.parse::<i32>().ok()? + power)))
        .and_then(|(digits, e)| format!("{digits}e{e}").parse().ok())
        .unwrap_or(value)
}

/// The power of ten of its first digit.
fn decade(value: f64) -> i32 {
    let text = format!("{value:e}");
    text.split_once('e')
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_and_error_end_at_the_same_digit() {
        let text = |value, error, unit: &str| Value::new(value, error).text(&Unit::new(unit));
        assert_eq!(text(3.301_23, 0.002_41, "V"), "3.3012 V ± 0.0024 V");
        assert_eq!(text(0.603_1, 0.003_98, "UI"), "0.603 UI ± 0.004 UI");
        assert_eq!(text(5.09e-12, 2.1e-13, "s"), "5.09 ps ± 0.21 ps");
        // zeros at the end say how well it is known
        assert_eq!(text(3.3, 0.012, "V"), "3.300 V ± 0.012 V");
        assert_eq!(text(-8.0e-4, 3.4e-3, "V"), "−0.8 mV ± 3.4 mV");
        assert_eq!(text(1e-15, 2e-12, "s"), "0 ps ± 2 ps");
        // the prefix is that of the rounded value
        assert_eq!(text(999.9996, 0.12, "Hz"), "1.00000 kHz ± 0.00012 kHz");
        assert_eq!(text(960.0, 12.0, "Hz"), "960 Hz ± 12 Hz");
        // more digits than a number alone has
        assert_eq!(
            text(1.000_000_012e-8, 1.3e-17, "s"),
            "10.000000120 ns ± 0.000000013 ns"
        );
        assert_eq!(text(4321.0, 150.0, "counts"), "4320 counts ± 150 counts");
        assert_eq!(text(43_210.0, 150.0, ""), "43\u{2009}210 ± 150");
    }

    #[test]
    fn a_long_number_shares_its_power_of_ten() {
        let none = Unit::none();
        assert_eq!(
            Value::new(5.5021e-4, 7.31e-6).text(&none),
            "(5.502 ± 0.073)·10⁻⁴"
        );
        assert_eq!(
            Value::new(-2.0e7, 1.0e6).text(&Unit::new("counts")),
            "(−2.0 ± 0.1)·10⁷ counts"
        );
    }

    #[test]
    fn a_value_without_an_error_stands_alone() {
        assert_eq!(Value::exact(2.5e-9).text(&Unit::new("s")), "2.5 ns");
        for error in [0.0, f64::INFINITY, f64::NAN] {
            assert_eq!(Value::new(12.0, error).text(&Unit::none()), "12");
        }
    }
}
