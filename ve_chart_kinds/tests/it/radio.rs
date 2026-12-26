//! The kinds of `ve_chart_kinds::radio`.

mod constellation;
mod mask;
mod smith;
mod sweep;
mod touchstone;
mod twoport;
mod waterfall;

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

/// Numbers that look like normal noise with a spread of 1, the same each time.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        let uniform = |state: &mut u64| {
            // the SplitMix64 generator
            *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = *state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
        };
        (0..12).map(|_| uniform(&mut self.0)).sum::<f64>() - 6.0
    }
}
