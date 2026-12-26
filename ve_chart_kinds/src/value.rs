//! A value that was read, with its error.

use std::fmt::Write as _;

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

    /// It in `unit`: `3.022 ps ± 30 fs`, rounded to two digits of the error. Six digits at most.
    ///
    /// Where the unit takes no prefix, a long number shares its power of ten with its error: `(5.502 ± 0.073)·10⁻⁴`.
    pub fn text(&self, unit: &Unit) -> String {
        let known = self.error.filter(|e| *e > 0.0 && e.is_finite());
        let Some(error) = known else {
            return unit.text(self.value);
        };
        let power = decade(self.value.abs().max(error));
        if !unit.takes_prefix() && !(-3..=4).contains(&power) {
            let by = |v: f64| shifted(v, -power);
            let plain = Self::new(by(self.value), by(error)).text(&Unit::none());
            let gap = if unit.symbol().is_empty() { "" } else { " " };
            let ten = Unit::none().text(shifted(1.0, power));
            return format!("({plain})·{ten}{gap}{}", unit.symbol());
        }
        let digits = decade(self.value) - decade(error) + 1;
        let mut text = if digits < 0 {
            // less than a tenth of its error
            unit.text(0.0)
        } else {
            unit.text(rounded(self.value, digits.unsigned_abs() as usize))
        };
        // a write into a `String` cannot fail
        let _ = write!(text, " ± {}", unit.text(rounded(error, 1)));
        text
    }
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
    fn a_value_has_the_digits_of_its_error() {
        let s = Unit::new("s");
        assert_eq!(
            Value::new(3.0217e-12, 3.04e-14).text(&s),
            "3.022 ps ± 30 fs"
        );
        assert_eq!(Value::exact(2.5e-9).text(&s), "2.5 ns");
        assert_eq!(Value::new(1e-15, 2e-12).text(&s), "0 s ± 2 ps");
        assert_eq!(
            Value::new(0.5, 0.012).text(&Unit::new("UI")),
            "0.5 UI ± 0.012 UI"
        );
        let none = Unit::none();
        assert_eq!(
            Value::new(5.5021e-4, 7.31e-6).text(&none),
            "(5.502 ± 0.073)·10⁻⁴"
        );
        assert_eq!(
            Value::new(-2.0e7, 1.0e6).text(&Unit::new("counts")),
            "(−2 ± 0.1)·10⁷ counts"
        );
        assert_eq!(Value::new(12.0, 0.0).text(&none), "12");
        assert_eq!(Value::new(12.0, f64::INFINITY).text(&none), "12");
    }
}
