//! The kinds of `ve_chart_kinds::science`, against worked cases of open sources and made data with a known answer.

mod chemistry;
mod materials;
mod samples;

use std::time::Duration;

use ve_chart_kinds::science::{
    Background, Calibration, CountScale, Decay, EnergyScale, Errors, Fit, Fitted, Gamma, GammaLine,
    InputError, Model, NoAmount, NoFit, NoHalfLife, NoPeak, Quality, Quantity, Resolution, Unknown,
};
use ve_chart_kinds::ve_chart::{Chart, Span, Unit};

use crate::picture::picture;

/// Numbers between 0 and 1 that are the same in every run.
struct Chance(u64);

impl Chance {
    fn part(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The time to the next event of a process with `rate`.
    fn wait(&mut self, rate: f64) -> f64 {
        -libm::log1p(-self.part()) / rate
    }

    /// A normal number about 0 with the standard deviation 1.
    fn normal(&mut self) -> f64 {
        let size = (2.0 * self.wait(1.0)).sqrt();
        size * libm::cos(2.0 * std::f64::consts::PI * self.part())
    }

    /// A count where `mean` is expected.
    fn count(&mut self, mean: f64) -> f64 {
        let (mut left, mut count) = (self.wait(1.0), 0.0);
        while left < mean {
            left += self.wait(1.0);
            count += 1.0;
        }
        count
    }
}

/// Asserts that `got` agrees with `want` to `part` of it.
fn near(what: &str, got: f64, want: f64, part: f64) {
    assert!(
        (got - want).abs() <= want.abs() * part,
        "{what}: {got}, not {want}"
    );
}

/// Splits rows of `y x`, as NIST writes them, into x and y.
fn columns(rows: &[[f64; 2]]) -> [Vec<f64>; 2] {
    [1, 0].map(|i| rows.iter().map(|r| r[i]).collect())
}

fn fit_of(rows: &[[f64; 2]], model: Model) -> Fit {
    let [x, y] = columns(rows);
    Fit::new(Quantity::new("x", "", x), Quantity::new("y", "", y), model)
}

fn fitted(fit: &Fit) -> Fitted {
    fit.draw().unwrap().1.fitted.unwrap()
}

/// Asserts the parameters and their errors, the sum of squares and the scatter that NIST certifies.
fn certified(name: &str, fitted: &Fitted, parameters: &[[f64; 2]], squares: f64, scatter: f64) {
    for (got, [value, error]) in fitted.parameters.iter().zip(parameters) {
        near(name, got.value.value, *value, 1e-8);
        near(name, got.value.error.unwrap(), *error, 1e-6);
    }
    let Quality::Scatter { about, freedom, .. } = fitted.quality else {
        panic!("{name}: errors are unknown");
    };
    let about = about.unwrap();
    near(name, about, scatter, 1e-9);
    near(name, about * about * freedom as f64, squares, 1e-9);
}

/// Misra1a of NIST's Statistical Reference Datasets, `y x`.
const MISRA1A: [[f64; 2]; 14] = [
    [10.07, 77.6],
    [14.73, 114.9],
    [17.94, 141.1],
    [23.93, 190.8],
    [29.61, 239.9],
    [35.18, 289.0],
    [40.02, 332.8],
    [44.82, 378.4],
    [50.76, 434.8],
    [55.05, 477.3],
    [61.01, 536.8],
    [66.40, 593.1],
    [75.47, 689.1],
    [81.78, 760.0],
];

#[test]
fn curves_agree_with_the_certified_values_of_nist() {
    let fit = fitted(&fit_of(&MISRA1A, Model::Saturation));
    let want = [
        [2.389_421_291_8e2, 2.707_007_524_1],
        [5.501_564_318_1e-4, 7.266_868_843_6e-6],
    ];
    certified(
        "Misra1a",
        &fit,
        &want,
        1.245_513_889_4e-1,
        1.018_787_633_0e-1,
    );

    let boxbod = [
        [109.0, 1.0],
        [149.0, 2.0],
        [149.0, 3.0],
        [191.0, 5.0],
        [213.0, 7.0],
        [224.0, 10.0],
    ];
    let fit = fitted(&fit_of(&boxbod, Model::Saturation));
    let want = [
        [2.138_094_088_9e2, 1.235_451_517_6e1],
        [5.472_374_854_2e-1, 1.045_599_323_7e-1],
    ];
    certified("BoxBOD", &fit, &want, 1.168_008_876_6e3, 1.708_807_242_3e1);

    let danwood = [
        [2.138, 1.309],
        [3.421, 1.471],
        [3.597, 1.490],
        [4.340, 1.565],
        [4.882, 1.611],
        [5.660, 1.680],
    ];
    let fit = fitted(&fit_of(&danwood, Model::Power));
    let want = [
        [7.688_622_617_6e-1, 1.828_197_386_0e-2],
        [3.860_405_587_1, 5.172_661_091_3e-2],
    ];
    certified(
        "DanWood",
        &fit,
        &want,
        4.317_308_408_3e-3,
        3.285_311_403_9e-2,
    );
}

/// Eckerle4 of NIST: the transmittance of an interference filter over the wavelength, `y x`.
const ECKERLE4: [[f64; 2]; 35] = [
    [0.000_157_5, 400.0],
    [0.000_169_9, 405.0],
    [0.000_235_0, 410.0],
    [0.000_310_2, 415.0],
    [0.000_491_7, 420.0],
    [0.000_871_0, 425.0],
    [0.001_741_8, 430.0],
    [0.004_640_0, 435.0],
    [0.006_589_5, 436.5],
    [0.009_730_2, 438.0],
    [0.014_900_2, 439.5],
    [0.023_731_0, 441.0],
    [0.040_168_3, 442.5],
    [0.071_255_9, 444.0],
    [0.126_445_8, 445.5],
    [0.207_341_3, 447.0],
    [0.290_236_6, 448.5],
    [0.344_562_3, 450.0],
    [0.369_804_9, 451.5],
    [0.366_853_4, 453.0],
    [0.310_672_7, 454.5],
    [0.207_815_4, 456.0],
    [0.116_435_4, 457.5],
    [0.061_676_4, 459.0],
    [0.033_720_0, 460.5],
    [0.019_402_3, 462.0],
    [0.011_783_1, 463.5],
    [0.007_435_7, 465.0],
    [0.002_273_2, 470.0],
    [0.000_880_0, 475.0],
    [0.000_457_9, 480.0],
    [0.000_234_5, 485.0],
    [0.000_158_6, 490.0],
    [0.000_114_3, 495.0],
    [0.000_071_0, 500.0],
];

#[test]
fn a_bell_curve_agrees_with_the_certified_one_of_nist() {
    let fit = fitted(&fit_of(&ECKERLE4, Model::Gaussian { base: false }));
    // NIST writes b1/b2·exp(−(x − b3)²/2b2²)
    let [b1, b2, b3] = [1.554_382_717_8, 4.088_832_175_4, 4.515_412_184_4e2];
    let to_width = (8.0 * std::f64::consts::LN_2).sqrt();
    let got: Vec<_> = fit.parameters.iter().map(|p| p.value).collect();
    near("height", got[0].value, b1 / b2, 1e-8);
    near("middle", got[1].value, b3, 1e-9);
    near(
        "error of the middle",
        got[1].error.unwrap(),
        4.680_051_881_6e-2,
        1e-6,
    );
    near("width", got[2].value, b2 * to_width, 1e-8);
    near(
        "error of the width",
        got[2].error.unwrap(),
        4.680_302_075_3e-2 * to_width,
        1e-6,
    );
}

#[test]
fn a_polynomial_keeps_its_digits() {
    // Wampler1 of NIST: 1 + x + x² + x³ + x⁴ + x⁵ for x from 0 to 20
    let rows: Vec<[f64; 2]> = (0..=20)
        .map(|x| {
            let x = f64::from(x);
            [(0..=5).fold(0.0, |sum, _| sum * x + 1.0), x]
        })
        .collect();
    let fit = fitted(&fit_of(&rows, Model::Polynomial(5)));
    for p in &fit.parameters {
        near(p.name, p.value.value, 1.0, 1e-8);
    }
}

#[test]
fn known_errors_judge_a_fit() {
    // a line through (0, 0), (1, 1), (2, 5) with the errors 1: a = −0.5, b = 2.5, squares 1 + 4 + 1 over 6
    let line = |e: Errors| {
        let (x, y) = (
            Quantity::new("x", "s", [0.0, 1.0, 2.0]),
            Quantity::new("y", "V", [0.0, 1.0, 5.0]),
        );
        fitted(&Fit::new(x, y, Model::Line).errors(e))
    };
    for errors in [Errors::Same(1.0), Errors::Each(vec![1.0; 3])] {
        let fit = line(errors);
        near("a", fit.parameters[0].value.value, -0.5, 1e-12);
        near("b", fit.parameters[1].value.value, 2.5, 1e-12);
        // variances of a line: 1/n + x̄²/Σ(x − x̄)² and 1/Σ(x − x̄)²
        near(
            "error of a",
            fit.parameters[0].value.error.unwrap(),
            (5.0_f64 / 6.0).sqrt(),
            1e-12,
        );
        near(
            "error of b",
            fit.parameters[1].value.error.unwrap(),
            0.5_f64.sqrt(),
            1e-12,
        );
        assert_eq!(fit.parameters[1].unit, Unit::new("V/s"));
        let Quality::Judged {
            chi_square,
            freedom,
            probability,
        } = fit.quality
        else {
            panic!("errors are known");
        };
        near("χ²", chi_square, 1.5, 1e-12);
        assert_eq!(freedom, 1);
        // P(χ² > 1.5 of 1) = erfc(√0.75)
        near("p", probability, libm::erfc(0.75_f64.sqrt()), 1e-10);
        assert!(!fit.is_poor());
    }
    assert!(line(Errors::Same(0.1)).is_poor());
}

#[test]
fn points_that_allow_no_fit_say_why() {
    let why = |rows: &[[f64; 2]], model| fit_of(rows, model).draw().unwrap().1.fitted.unwrap_err();
    assert_eq!(
        why(&[[1.0, 1.0]], Model::Line),
        NoFit::TooFew { have: 1, need: 2 }
    );
    let upright = [[1.0, 2.0], [3.0, 2.0], [4.0, 2.0]];
    assert!(
        matches!(
            why(&upright, Model::Line),
            NoFit::Undetermined { .. } | NoFit::NoRest
        ),
        "one x makes no line"
    );
    let below = [[1.0, -2.0], [3.0, 2.0], [4.0, 3.0]];
    assert_eq!(why(&below, Model::Power), NoFit::NotPositive);
    let bad = fit_of(&[[1.0, 1.0]], Model::Line).errors(Errors::Each(vec![0.0]));
    assert!(matches!(bad.draw(), Err(InputError::Value { at: 0, .. })));
    let (chart, _) = fit_of(&upright[..1], Model::Line).draw().unwrap();
    picture("science_no_fit", &chart, [420.0, 240.0]);
}

#[test]
fn a_fit_is_drawn_over_its_residuals() {
    let mut fit = fit_of(&MISRA1A, Model::Saturation).over(Span::new(100.0, 700.0).unwrap());
    fit.x.title = "Pressure".into();
    fit.y.title = "Volume".into();
    fit.y.values[5] = f64::NAN;
    let (chart, read) = fit.draw().unwrap();
    assert_eq!([read.used, read.left_out, read.missing], [11, 2, 1]);
    picture("science_fit", &chart, [640.0, 440.0]);

    let mut chance = Chance(7);
    let x: Vec<f64> = (0..60).map(|i| 500.0 + f64::from(i)).collect();
    let bell = |x: f64| {
        12.0 + 180.0 * libm::exp(-4.0 * std::f64::consts::LN_2 * (x - 527.0) * (x - 527.0) / 81.0)
    };
    let y: Vec<f64> = x.iter().map(|x| chance.count(bell(*x))).collect();
    let counts = Fit::new(
        Quantity::new("Wavelength", "nm", x),
        Quantity::new("Photons", "counts", y),
        Model::Gaussian { base: true },
    )
    .errors(Errors::Counts);
    let (chart, read) = counts.draw().unwrap();
    let notes = read.notes(&counts.y.unit);
    let got = read.fitted.unwrap();
    assert!(!got.is_poor());
    for (p, want) in got.parameters.iter().zip([180.0, 12.0, 527.0, 9.0]) {
        assert!(
            (p.value.value - want).abs() < 3.0 * p.value.error.unwrap(),
            "{notes:?}"
        );
    }
    picture("science_fit_peak", &chart, [640.0, 440.0]);
}

/// The external standardization of Harvey, Analytical Chemistry 2.1, table 5.4.1.
fn harvey() -> Calibration {
    Calibration::new(
        Quantity::new("Concentration", "mg/L", [0.0, 0.1, 0.2, 0.3, 0.4, 0.5]),
        Quantity::new("Signal", "", [0.0, 12.36, 24.83, 35.91, 48.79, 60.42]),
    )
}

#[test]
fn a_calibration_agrees_with_the_worked_example() {
    let sample = Unknown::new("sample", [29.32, 29.16, 29.51]);
    let far = [
        Unknown::new("strong", [70.0]),
        Unknown::new("weak", [0.9]),
        Unknown::new("negative", [-3.0]),
    ];
    let calibration = harvey().unknowns([sample].into_iter().chain(far));
    let (chart, read) = calibration.draw().unwrap();
    let line = read.line.fitted.as_ref().unwrap();
    // examples 5.4.1 to 5.4.3: 120.706, 0.209, their errors, s_r = 0.4035, C = 0.241 ± 0.0024, ± 0.007 for 95 %
    near("slope", line.parameters[1].value.value, 120.706, 1e-5);
    near("intercept", line.parameters[0].value.value, 0.209, 3e-3);
    near(
        "error of the slope",
        line.parameters[1].value.error.unwrap(),
        0.965,
        2e-3,
    );
    near(
        "error of the intercept",
        line.parameters[0].value.error.unwrap(),
        0.292,
        2e-3,
    );
    let Quality::Scatter { about: Some(s), .. } = line.quality else {
        panic!("a scatter");
    };
    near("s_r", s, 0.403_5, 1e-3);
    let amount = read.unknowns[0].amount.unwrap();
    near("amount", amount.value, 0.241, 2e-3);
    near("error of the amount", amount.error.unwrap(), 0.002_4, 0.03);
    near("reach", read.unknowns[0].reach.unwrap(), 0.006_7, 0.03);
    // the formula of the book, with the mean response 30.385 and Σ(C − C̄)² = 0.175
    let (b, m, n) = (line.parameters[1].value.value, 3.0, 6.0);
    let off = (29.33 - 30.385) / b;
    let formula = s / b * (1.0_f64 / m + 1.0 / n + off * off / 0.175).sqrt();
    near("formula", amount.error.unwrap(), formula, 1e-9);
    near(
        "detection limit",
        read.detection_limit.unwrap(),
        3.3 * s / b,
        1e-12,
    );
    near(
        "quantification limit",
        read.quantification_limit.unwrap(),
        10.0 * s / b,
        1e-12,
    );

    let why = |n: usize| read.unknowns[n].amount.unwrap_err();
    assert_eq!(why(1), NoAmount::AboveStandards);
    assert_eq!(why(2), NoAmount::BelowDetection);
    assert_eq!(why(3), NoAmount::BelowStandards);
    picture("science_calibration", &chart, [640.0, 460.0]);
}

#[test]
fn blanks_set_the_detection_limit() {
    // their standard deviation is 0.1
    let (_, read) = harvey().blanks([0.1, 0.2, 0.3]).draw().unwrap();
    let slope = read.line.fitted.as_ref().unwrap().parameters[1].value.value;
    near(
        "detection limit",
        read.detection_limit.unwrap(),
        0.33 / slope,
        1e-9,
    );
    assert!(harvey().blanks([0.1]).draw().is_err());
}

#[test]
fn a_flat_line_gives_no_amount() {
    let mut flat = harvey().unknowns([Unknown::new("sample", [5.2])]);
    flat.response.values = vec![5.0, 5.3, 4.9, 5.2, 5.1, 5.0];
    let (chart, read) = flat.draw().unwrap();
    assert_eq!(read.unknowns[0].amount, Err(NoAmount::SlopeInDoubt));
    assert_eq!(read.detection_limit, Err(NoAmount::SlopeInDoubt));
    picture("science_calibration_flat", &chart, [560.0, 400.0]);
}

/// The half-life of barium-137m in seconds, as evaluated by LNE-LNHB in 2023: 2.5545 min.
const BARIUM: f64 = 153.27;

/// What a source of `rate` with `half` counts from `t` for `d` seconds, over `background`, with the dead time `dead`.
fn expected([rate, half, background]: [f64; 3], [t, d]: [f64; 2], dead: f64) -> f64 {
    let k = std::f64::consts::LN_2 / half;
    let sent = rate / k * (libm::exp(-k * t) - libm::exp(-k * (t + d))) + background * d;
    sent / (1.0 + sent * dead / d)
}

fn half_life(decay: &Decay) -> Result<ve_chart_kinds::science::HalfLife, NoHalfLife> {
    decay.draw().unwrap().1.half_life
}

#[test]
fn a_half_life_comes_back_whatever_the_counts_are() {
    // long counts, two half-lives each at the end, with a pause between them
    let starts = [0.0, 60.0, 120.0, 180.0, 300.0, 600.0, 900.0];
    let lengths = [60.0, 60.0, 60.0, 90.0, 200.0, 300.0, 300.0];
    let source = [4e6, BARIUM, 5e4];
    let dead = 5e-8;
    let counts: Vec<f64> = (0..7)
        .map(|i| expected(source, [starts[i], lengths[i]], dead).round())
        .collect();
    let base = Decay::new(starts, lengths, counts).dead_time(Duration::from_secs_f64(dead));
    for background in [
        Background::Fitted,
        Background::Known {
            rate: 5e4,
            error: 0.0,
        },
        Background::Known {
            rate: 5e4,
            error: 100.0,
        },
    ] {
        let half = half_life(&base.clone().background(background)).unwrap();
        near("half-life", half.seconds.value, BARIUM, 1e-6);
        near("rate", half.rate.value, 4e6, 1e-6);
        near("background", half.background.value, 5e4, 1e-5);
        assert!(half.chi_square < 1e-3);
    }
    // the correction is not idle: without it the half-life is wrong by far more than its error
    let mut raw = base.background(Background::Fitted);
    raw.dead_time = Duration::ZERO;
    let half = half_life(&raw).unwrap();
    assert!((half.seconds.value - BARIUM).abs() > 20.0 * half.seconds.error.unwrap());
}

/// Counts of a source that decays by chance, event by event, before a detector with the dead time `dead`.
fn simulated(
    chance: &mut Chance,
    [rate, half, background]: [f64; 3],
    dead: f64,
    length: f64,
    len: usize,
) -> Decay {
    let k = std::f64::consts::LN_2 / half;
    let mut counts = vec![0.0; len];
    let (mut t, mut blind) = (0.0, 0.0);
    let most = rate + background;
    loop {
        t += chance.wait(most);
        let at = (t / length) as usize;
        if at >= len {
            break;
        }
        let is_sent = chance.part() * most < rate * libm::exp(-k * t) + background;
        if is_sent && t >= blind {
            counts[at] += 1.0;
            blind = t + dead;
        }
    }
    let starts: Vec<f64> = (0..len).map(|i| length * i as f64).collect();
    Decay::new(starts, vec![length; len], counts).dead_time(Duration::from_secs_f64(dead))
}

#[test]
fn the_error_of_a_half_life_is_the_spread_of_many() {
    // 20 % dead at the start, and counts down to a few: both would show in the mean or in the spread
    const RUNS: usize = 300;
    let mut chance = Chance(1);
    let read: Vec<_> = (0..RUNS)
        .map(|_| {
            let run = simulated(&mut chance, [250.0, 20.0, 2.0], 1e-3, 5.0, 30);
            half_life(&run.background(Background::Fitted)).unwrap()
        })
        .collect();
    let mean = |of: &dyn Fn(usize) -> f64| (0..RUNS).map(of).sum::<f64>() / RUNS as f64;
    let middle = mean(&|i| read[i].seconds.value);
    let spread =
        mean(&|i| (read[i].seconds.value - middle) * (read[i].seconds.value - middle)).sqrt();
    let error = mean(&|i| read[i].seconds.error.unwrap());
    // the spread of 300 runs is known to 4 %, their mean to 6 % of the error
    assert!((middle - 20.0).abs() < 0.25 * error, "{middle} ± {error}");
    near("error", error, spread, 0.15);
    let chi = mean(&|i| read[i].chi_square / read[i].freedom as f64);
    near("χ² of a degree", chi, 1.0, 0.05);
    let sure = mean(&|i| f64::from(u8::from(read[i].probability < 0.05)));
    assert!(
        sure < 0.1,
        "{sure} of the runs are called poor, 5 % by chance"
    );
}

#[test]
fn a_decay_is_drawn_with_its_half_life() {
    let mut chance = Chance(5);
    let run = simulated(&mut chance, [180.0, BARIUM, 0.6], 1e-4, 30.0, 40);
    let (chart, read) = run.background(Background::Fitted).draw().unwrap();
    let half = read.half_life.unwrap();
    assert!((half.seconds.value - BARIUM).abs() < 3.0 * half.seconds.error.unwrap());
    let notes = read.notes();
    assert!(
        notes[0].starts_with("half-life 2.5") && notes[0].contains("min"),
        "{notes:?}"
    );
    picture("science_decay", &chart, [640.0, 440.0]);
}

#[test]
fn counts_that_do_not_fall_have_no_half_life() {
    let starts: Vec<f64> = (0..8).map(|i| 10.0 * f64::from(i)).collect();
    let steady = [102.0, 97.0, 105.0, 99.0, 94.0, 103.0, 98.0, 101.0];
    let decay = Decay::new(starts.clone(), [10.0; 8], steady);
    let (chart, read) = decay.draw().unwrap();
    let Err(NoHalfLife::NoFall { longer_than }) = read.half_life else {
        panic!("{:?}", read.half_life);
    };
    assert!(longer_than.is_none_or(|t| t > 80.0), "{longer_than:?}");
    picture("science_decay_none", &chart, [560.0, 320.0]);
    let few = Decay::new([0.0], [10.0], [50.0]);
    assert_eq!(
        half_life(&few).unwrap_err(),
        NoHalfLife::TooFew { have: 1, need: 2 }
    );
    // 50 counts of 10 ms each leave no time in half a second
    assert!(few.dead_time(Duration::from_millis(200)).draw().is_err());
}

const COBALT: [f64; 2] = [1_173.2, 1_332.5];

/// The counts of a germanium detector: lines of `[keV, counts]` over a falling background, each channel by `round`.
fn germanium(lines: &[[f64; 2]], channels: usize, mut round: impl FnMut(f64) -> f64) -> Gamma {
    let (scale, resolution) = (EnergyScale::new(1.5, 0.5), Resolution::germanium());
    let below = |line: &[f64; 2], edge: f64| {
        let sigma = resolution.width_at(line[0]) / (8.0 * std::f64::consts::LN_2).sqrt();
        line[1] * 0.5 * libm::erfc((line[0] - edge) / sigma * std::f64::consts::FRAC_1_SQRT_2)
    };
    let counts: Vec<f64> = (0..channels)
        .map(|c| {
            let edges = [-0.5, 0.5].map(|e| scale.energy(c as f64 + e));
            let of_lines: f64 = lines
                .iter()
                .map(|l| below(l, edges[1]) - below(l, edges[0]))
                .sum();
            let energy = scale.energy(c as f64);
            let edge = 0.5 * libm::erfc((energy - 1_118.0) / 12.0);
            round(of_lines + 400.0 * libm::exp(-energy / 300.0) + 12.0 * edge + 3.0)
        })
        .collect();
    Gamma::new(counts, scale, resolution)
}

#[test]
fn net_areas_agree_with_the_counts_put_in() {
    let put = [
        [661.7, 50_000.0],
        [COBALT[0], 20_000.0],
        [COBALT[1], 18_000.0],
    ];
    let gamma = germanium(&put, 3_000, f64::round).lines([
        GammaLine::new("Cs-137", 661.7),
        GammaLine::new("Co-60", COBALT[0]),
        GammaLine::new("Co-60", COBALT[1]),
    ]);
    let (_, read) = gamma.draw().unwrap();
    for (line, [energy, counts]) in read.lines.iter().zip(put) {
        let area = line.area.clone().unwrap();
        let (error, background) = (area.error.unwrap(), line.background.unwrap());
        assert!(
            (area.value - counts).abs() < 0.3 * error,
            "{}: {area:?}",
            line.name
        );
        // the variance of a sum less a scaled sum
        let b = background.error.unwrap();
        near(
            "error",
            error,
            (area.value + background.value + b * b).sqrt(),
            1e-12,
        );
        let shape = line.shape.unwrap();
        assert!((shape.energy.value - energy).abs() < 0.02, "{shape:?}");
        near(
            "width",
            shape.width.value,
            Resolution::germanium().width_at(energy),
            5e-3,
        );
        near("area of the curve", shape.area.value, counts, 5e-3);
    }
}

#[test]
fn a_line_that_is_not_there_says_what_would_be_seen() {
    // 100 counts a channel, no line; 2 keV wide at 0.5 keV a channel: 13 channels, 4 beside on each side
    let flat = Gamma::new(
        vec![100.0; 1_000],
        EnergyScale::new(0.0, 0.5),
        Resolution::new(2.0, 250.0, 2.0),
    );
    let gamma = flat.clone().lines([GammaLine::new("Cr-51", 320.1)]);
    let (_, read) = gamma.draw().unwrap();
    // Currie: k² + 2k·√(B + var B), B = 1300, var B = (13/2)²·(400/16 + 400/16)
    let want = 2.705_543 + 2.0 * 1.644_854 * (1_300.0_f64 + 42.25 * 50.0).sqrt();
    let Err(NoPeak::NotSeen { detectable }) = read.lines[0].area else {
        panic!("{:?}", read.lines[0]);
    };
    near("detectable", detectable, want, 1e-5);

    let two = flat.lines([
        GammaLine::new("a", 200.0),
        GammaLine::new("b", 204.0),
        GammaLine::new("c", 499.0),
        GammaLine::new("d", 700.0),
    ]);
    let (_, read) = two.draw().unwrap();
    assert_eq!(
        read.lines[0].area,
        Err(NoPeak::Overlaps { with: "b".into() })
    );
    assert_eq!(
        read.lines[1].area,
        Err(NoPeak::Overlaps { with: "a".into() })
    );
    assert_eq!(read.lines[2].area, Err(NoPeak::Outside));
    assert_eq!(read.lines[3].area, Err(NoPeak::Outside));
}

#[test]
fn a_scale_that_is_off_is_told() {
    let gamma = germanium(&[[661.7, 9_000.0]], 3_000, f64::round);
    let (_, read) = gamma
        .lines([GammaLine::new("Cs-137", 663.2)])
        .draw()
        .unwrap();
    let Err(NoPeak::OffPlace { by }) = read.lines[0].area else {
        panic!("{:?}", read.lines[0]);
    };
    near("off", by, -1.5, 0.05);
    let scale =
        EnergyScale::through(&[[1_320.4, 661.7], [2_343.4, 1_173.2], [2_662.0, 1_332.5]]).unwrap();
    near("gain", scale.gain, 0.5, 1e-9);
    near("offset", scale.offset, 1.5, 1e-9);
    assert!(EnergyScale::through(&[[1.0, 2.0]]).is_err());
}

fn gamma_drawn(scale: CountScale, shown: Option<Span>) -> Chart {
    let mut chance = Chance(11);
    let put = [[661.7, 6_000.0], [COBALT[0], 2_600.0], [COBALT[1], 2_300.0]];
    let gamma = germanium(&put, 3_000, |mean| chance.count(mean)).times(3_600.0, 3_710.0);
    let mut gamma = gamma.scale(scale).lines([
        GammaLine::new("Cs-137", 661.7),
        GammaLine::new("Co-60", COBALT[0]),
        GammaLine::new("Co-60", COBALT[1]),
        GammaLine::new("K-40", 1_460.8),
    ]);
    gamma.shown = shown;
    let (chart, read) = gamma.draw().unwrap();
    for (line, [_, counts]) in read.lines.iter().zip(put) {
        let area = line.area.clone().unwrap();
        assert!(
            (area.value - counts).abs() < 3.0 * area.error.unwrap(),
            "{area:?}"
        );
    }
    assert!(matches!(read.lines[3].area, Err(NoPeak::NotSeen { .. })));
    assert!(read.notes().last().unwrap().contains("2.96 %"));
    chart
}

#[test]
fn a_gamma_spectrum_is_drawn_with_its_lines() {
    picture(
        "science_gamma",
        &gamma_drawn(CountScale::Root, None),
        [760.0, 380.0],
    );
    picture(
        "science_gamma_log",
        &gamma_drawn(CountScale::Log, None),
        [760.0, 380.0],
    );
    let peak = Span::new(640.0, 680.0);
    picture(
        "science_gamma_peak",
        &gamma_drawn(CountScale::Root, peak),
        [520.0, 340.0],
    );
}
