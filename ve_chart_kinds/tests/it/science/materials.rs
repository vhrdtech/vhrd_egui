//! Diffraction of made powders with a known answer.

use ve_chart_kinds::science::{
    COPPER_K_ALPHA_1, Centring, Computed, CountScale, Diffraction, InputError, Phase, UnitCell,
};

use super::{Chance, near};
use crate::picture::picture;

fn silicon() -> Phase {
    Phase::new("Si", UnitCell::cubic(5.431_1, Centring::Diamond))
}

fn salt() -> Phase {
    Phase::new("NaCl", UnitCell::cubic(5.640_2, Centring::Face))
}

/// The counts that are expected at `angle` from lines, each with its angle and its height, on a background.
fn expected(angle: f64, lines: &[[f64; 2]]) -> f64 {
    let one = |[at, high]: &[f64; 2]| {
        let u = (angle - at) / 0.06;
        high / (1.0 + u * u)
    };
    60.0 + 600.0 / angle + lines.iter().map(one).sum::<f64>()
}

/// A powder of silicon and salt, and what a right model gives for it.
fn powder(lines: &[[f64; 2]]) -> [Vec<f64>; 3] {
    let mut chance = Chance(4);
    let angles: Vec<f64> = (0..=3_500).map(|k| 20.0 + 0.02 * f64::from(k)).collect();
    let right: Vec<f64> = angles.iter().map(|a| expected(*a, lines)).collect();
    let counts = right.iter().map(|m| chance.count(*m)).collect();
    [angles, counts, right]
}

/// Lines of silicon where NIST computes them, then those of salt from its cube.
const LINES: [[f64; 2]; 9] = [
    [28.441, 4_000.0],
    [47.301, 2_200.0],
    [56.120, 1_200.0],
    [69.127, 260.0],
    [76.373, 440.0],
    [88.026, 520.0],
    [31.70, 1_500.0],
    [45.45, 830.0],
    [56.47, 230.0],
];

#[test]
fn a_right_model_leaves_only_chance() {
    let [angles, counts, right] = powder(&LINES);
    let made = Diffraction::new(angles, counts, COPPER_K_ALPHA_1)
        .computed(Computed::new(right, 0))
        .phase(silicon())
        .phase(salt());
    let (chart, read) = made.draw().unwrap();
    let agreement = read.agreement.unwrap();
    near("χ²", agreement.chi_square, 1.0, 0.08);
    let of = agreement.weighted / agreement.expected;
    near("Rwp over Rexp", of * of, agreement.chi_square, 1e-12);
    assert_eq!(read.strange().count(), 0, "{:?}", read.peaks);
    let first = &read.peaks[0];
    assert!((first.two_theta - 28.441).abs() < 0.01);
    near("spacing", first.spacing, 5.431_1 / 3f64.sqrt(), 5e-4);
    assert_eq!(first.lines, [("Si".to_owned(), [1, 1, 1])]);
    picture("science_diffraction", &chart, [760.0, 560.0]);
}

#[test]
fn a_line_of_nothing_known_is_told() {
    let mut lines = LINES[..6].to_vec();
    lines.push([39.4, 900.0]);
    let [angles, counts, _] = powder(&lines);
    let made = Diffraction::new(angles, counts, COPPER_K_ALPHA_1).scale(CountScale::Root);
    let (_, read) = made.draw().unwrap();
    assert_eq!(read.peaks.len(), 7);
    let (chart, read) = made.phase(silicon()).phase(salt()).draw().unwrap();
    let strange: Vec<_> = read.strange().map(|p| p.two_theta.round()).collect();
    assert_eq!(strange, [39.0]);
    picture("science_diffraction_strange", &chart, [760.0, 460.0]);
}

#[test]
fn wrong_patterns_are_refused() {
    let made = |angles: [f64; 3], counts: [f64; 3]| Diffraction::new(angles, counts, 1.54).draw();
    let turned = made([3.0, 2.0, 1.0], [1.0; 3]).unwrap_err();
    assert_eq!(
        turned,
        InputError::Order {
            what: "angle",
            at: 1
        }
    );
    assert!(made([1.0, 2.0, 3.0], [1.0, -1.0, 1.0]).is_err());
    let short = Computed::new([1.0], 0);
    let short = Diffraction::new([1.0, 2.0], [1.0, 1.0], 1.54).computed(short);
    assert!(short.draw().is_err());
}
