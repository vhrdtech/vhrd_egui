//! Statistics whose errors hold for data that depend on their neighbours.

use std::f64::consts::{FRAC_1_SQRT_2, PI};
use std::ops::Range;

use crate::Value;

/// Blocks that an error is told from. Their spread holds what neighbours have in common, where a formula for
/// independent values would claim too small an error.
pub(super) const BLOCKS: usize = 20;
/// The fewest values that an error is told for.
pub(super) const ERROR_FROM: usize = 5 * BLOCKS;

/// The rows of each block of `len` values.
pub(super) fn blocks(len: usize) -> impl Iterator<Item = Range<usize>> {
    (0..BLOCKS).map(move |b| b * len / BLOCKS..(b + 1) * len / BLOCKS)
}

/// The mean of `f` over the values, its error from blocks.
pub(super) fn mean_of(values: &[f64], f: impl Fn(f64) -> f64) -> Value {
    let mean = |v: &[f64]| v.iter().map(|v| f(*v)).sum::<f64>() / v.len() as f64;
    let all = mean(values);
    if values.len() < ERROR_FROM {
        return Value::exact(all);
    }
    let square = |v: f64| v * v;
    let sum: f64 = blocks(values.len())
        .map(|rows| square(mean(&values[rows]) - all))
        .sum();
    let count = BLOCKS as f64;
    Value::new(all, (sum / (count * (count - 1.0))).sqrt())
}

/// The root of the mean square about `middle`, for values from which `taken` numbers were fitted.
pub(super) fn rms(values: &[f64], middle: f64, taken: usize) -> Value {
    let square = mean_of(values, |v| (v - middle) * (v - middle));
    let len = values.len() as f64;
    let rms = (square.value * len / (len - taken as f64).max(1.0)).sqrt();
    let error = square
        .error
        .map(|e| if rms > 0.0 { e / (2.0 * rms) } else { 0.0 });
    Value { value: rms, error }
}

/// The middle one of `values`; `None` of none.
pub(super) fn median(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut all: Vec<f64> = values.collect();
    let middle = all.len() / 2;
    (!all.is_empty()).then(|| *all.select_nth_unstable_by(middle, f64::total_cmp).1)
}

/// The share of a normal distribution above `z` standard deviations.
pub(super) fn above(z: f64) -> f64 {
    0.5 * libm::erfc(z * FRAC_1_SQRT_2)
}

/// Whether a chi-square of `free` degrees of freedom is larger than one in a thousand by chance (Wilson and Hilferty).
pub(super) fn is_poor(chi_square: f64, free: f64) -> bool {
    /// Standard deviations that a normal value exceeds once in a thousand.
    const RARE: f64 = 3.090_232;
    let part = 2.0 / (9.0 * free);
    (libm::cbrt(chi_square / free) - (1.0 - part)) / part.sqrt() > RARE
}

/// The share that `count` normal values of deviation 1 would have in a bin of the width usual for them (Scott).
pub(super) fn bin_width(rms: f64, count: usize) -> f64 {
    libm::cbrt(24.0 * PI.sqrt() / count as f64) * rms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tails_are_those_of_the_tables() {
        assert!((above(0.0) - 0.5).abs() < 1e-15);
        assert!((above(1.959_963_985) - 0.025).abs() < 1e-10);
        assert!((above(7.034_484) / 1e-12 - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_poor_fit_is_one_in_a_thousand() {
        // from a table: 29.59 for 10 degrees of freedom
        assert!(!is_poor(29.3, 10.0));
        assert!(is_poor(29.9, 10.0));
    }

    #[test]
    fn what_neighbours_share_is_in_the_error() {
        // 20 runs of 50 equal values: 20 values, not 1000
        let runs: Vec<f64> = (0..1000).map(|i| f64::from((i / 50) % 2)).collect();
        let mean = mean_of(&runs, |v| v);
        let want = (0.25 / 19.0f64).sqrt();
        assert_eq!(mean.value, 0.5);
        assert!((mean.error.unwrap() - want).abs() < 1e-12);
    }
}
