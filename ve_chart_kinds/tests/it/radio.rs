//! The kinds of `ve_chart_kinds::radio`.

mod touchstone;
mod twoport;

use ve_chart_kinds::radio::Complex;

/// Whether two numbers are within `by`.
#[track_caller]
fn near(got: f64, want: f64, by: f64) {
    assert!((got - want).abs() <= by, "{got}, not {want} ± {by}");
}

/// Whether two complex numbers are within `by`.
#[track_caller]
fn close(got: Complex, want: Complex, by: f64) {
    assert!((got - want).abs() <= by, "{got:?}, not {want:?} ± {by}");
}
