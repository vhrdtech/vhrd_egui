//! The kinds of `ve_chart_kinds::protocol`, on made exchanges of USB PD, I2C and CAN.

mod answers;
mod ladder;
mod load;

const US: f64 = 1e-6;
const MS: f64 = 1e-3;

/// Whether two numbers are within `by`.
#[track_caller]
fn near(got: f64, want: f64, by: f64) {
    assert!((got - want).abs() <= by, "{got}, not {want} ± {by}");
}
