//! Spectra, chromatograms, mass spectra, voltammograms and impedances with a known answer.

use libm::{exp, exp10, pow, sqrt};
use ve_chart_kinds::science::{
    CellImpedance, Chromatogram, Circuit, Convention, InputError, Ion, Light, MassSpectrum, NoArea,
    NoCircuit, NoPattern, NoWave, Quantity, Spectrum, SpectrumBand, SpectrumCurve, Technique,
    Voltammogram,
};
use ve_chart_kinds::ve_chart::Span;

use super::{Chance, near};
use crate::picture::picture;

fn steps(from: f64, to: f64, count: u32) -> Vec<f64> {
    let step = (to - from) / f64::from(count);
    (0..=count).map(|k| from + step * f64::from(k)).collect()
}

/// Lorentz lines, each with its middle, its width at half height and its height.
fn lines(x: f64, lines: &[[f64; 3]]) -> f64 {
    let one = |[m, w, h]: &[f64; 3]| {
        let u = 2.0 * (x - m) / w;
        h / (1.0 + u * u)
    };
    lines.iter().map(one).sum()
}

fn bell(x: f64, middle: f64, sigma: f64) -> f64 {
    let z = (x - middle) / sigma;
    exp(-0.5 * z * z)
}

#[test]
fn an_infrared_spectrum_names_its_bands() {
    // made after the usual bands of an ester
    let bands = [
        [2_960.0, 60.0, 0.45],
        [1_742.0, 24.0, 0.95],
        [1_375.0, 30.0, 0.3],
        [1_240.0, 40.0, 0.8],
        [1_047.0, 34.0, 0.5],
    ];
    let mut chance = Chance(3);
    // instruments write them from high to low
    let x = steps(4_000.0, 500.0, 1_750);
    let absorbance: Vec<f64> = x.iter().map(|x| 0.02 + lines(*x, &bands)).collect();
    let percent: Vec<f64> = absorbance
        .iter()
        .map(|a| 100.0 * exp10(-a) + 0.15 * chance.normal())
        .collect();
    let spectrum = Spectrum::new(Technique::Infrared)
        .curve(SpectrumCurve::new("ester", x, percent))
        .bands([
            SpectrumBand::new("C–H", [3_000.0, 2_850.0]),
            SpectrumBand::new("C=O", [1_750.0, 1_700.0]),
        ]);
    let (chart, read) = spectrum.draw().unwrap();
    let peaks = &read.curves[0].peaks;
    assert_eq!(peaks.len(), 5);
    for (peak, [at, ..]) in peaks.iter().rev().zip(bands) {
        assert!((peak.at - at).abs() < 1.5, "{peak:?}");
    }
    assert_eq!(peaks[3].bands, ["C=O"]);
    picture("science_infrared", &chart, [760.0, 380.0]);

    let absorbance = spectrum.values(Light::Percent, Light::Absorbance);
    let (chart, read) = absorbance.draw().unwrap();
    near("height", read.curves[0].peaks[3].value, 0.98, 0.02);
    picture("science_infrared_absorbance", &chart, [760.0, 380.0]);
}

#[test]
fn light_is_converted_and_darkness_told() {
    let of = |given, shown, y: [f64; 3]| {
        Spectrum::new(Technique::UltravioletVisible)
            .curve(SpectrumCurve::new("a", [1.0, 2.0, 3.0], y))
            .values(given, shown)
            .draw()
    };
    let (_, read) = of(Light::Percent, Light::Absorbance, [100.0, 0.0, -0.1]).unwrap();
    assert_eq!(read.curves[0].missing, 2);
    let (_, read) = of(Light::Absorbance, Light::Transmittance, [0.0, 1.0, 0.0]).unwrap();
    assert_eq!(read.curves[0].peaks.len(), 1);
    near("transmittance", read.curves[0].peaks[0].value, 0.1, 1e-9);
    let wrong = of(Light::Absorbance, Light::Intensity, [0.0; 3]);
    assert_eq!(wrong.unwrap_err(), InputError::Conversion);
    let turning = Spectrum::new(Technique::Fluorescence)
        .curve(SpectrumCurve::new("a", [1.0, 2.0, 1.5], [0.0; 3]))
        .draw();
    assert_eq!(
        turning.unwrap_err(),
        InputError::Order {
            what: "place",
            at: 2
        }
    );
}

#[test]
fn spectra_stand_above_each_other() {
    let x = steps(100.0, 1_200.0, 1_100);
    let mut spectrum = Spectrum::new(Technique::Raman { laser: Some(532.0) }).stacked();
    let mut chance = Chance(5);
    for (n, name) in ["25 °C", "200 °C", "400 °C"].into_iter().enumerate() {
        let n = n as f64;
        let bands = [
            [144.0 + 3.0 * n, 12.0 + 4.0 * n, 900.0],
            [397.0, 25.0 + 4.0 * n, 250.0],
            [516.0 - 2.0 * n, 28.0, 220.0],
            [639.0 - 3.0 * n, 30.0 + 4.0 * n, 300.0],
        ];
        let y = x.iter().map(|x| chance.count(20.0 + lines(*x, &bands)));
        let curve = SpectrumCurve::new(name, x.clone(), y.collect::<Vec<_>>());
        spectrum = spectrum.curve(curve);
    }
    let (chart, read) = spectrum.draw().unwrap();
    assert!(read.curves[2].lift > read.curves[1].lift);
    for curve in &read.curves {
        assert_eq!(curve.peaks.len(), 4, "{curve:?}");
    }
    picture("science_raman", &chart, [760.0, 460.0]);
}

#[test]
fn a_dye_has_its_photon_energy_above() {
    let x = steps(400.0, 700.0, 600);
    let dye = |at: f64, side: f64| -> Vec<f64> {
        let of = |x: &f64| 0.9 * bell(*x, at, 14.0) + 0.3 * bell(*x, at + side, 16.0);
        x.iter().map(of).collect()
    };
    let (chart, read) = Spectrum::new(Technique::UltravioletVisible)
        .curve(SpectrumCurve::new("absorbs", x.clone(), dye(525.0, -34.0)))
        .draw()
        .unwrap();
    assert!((read.curves[0].peaks[0].at - 525.0).abs() < 3.0);
    picture("science_visible", &chart, [640.0, 360.0]);
}

/// The signal of bell curves on a falling base line: each with its time, its standard deviation and its area.
fn run(peaks: &[[f64; 3]], minutes: &[f64], noise: f64) -> Vec<f64> {
    let mut chance = Chance(7);
    let one =
        |t: f64, [m, s, a]: &[f64; 3]| a / (s * sqrt(2.0 * std::f64::consts::PI)) * bell(t, *m, *s);
    let of = |t: &f64| {
        let sum: f64 = peaks.iter().map(|p| one(*t, p)).sum();
        12.0 - 0.3 * t + sum + noise * chance.normal()
    };
    minutes.iter().map(of).collect()
}

#[test]
fn a_chromatogram_agrees_with_its_textbook() {
    // Harvey, Analytical Chemistry 2.1, examples 12.2.1 to 12.2.4: lemon oil, acids and a pesticide. A width at the base
    // is four standard deviations.
    let minutes = steps(0.0, 14.0, 8_400);
    let mv = |y: Vec<f64>| Quantity::new("Signal", "mV", y);
    let oil = run(&[[8.36, 0.24, 50.0], [9.54, 0.16, 20.0]], &minutes, 0.05);
    let (_, read) = Chromatogram::new(minutes.clone(), mv(oil)).draw().unwrap();
    assert_eq!(read.peaks.len(), 2);
    near("resolution", read.peaks[1].resolution.unwrap(), 1.48, 0.01);

    let acids = [
        [5.98, 0.03, 10.0],
        [7.63, 0.04, 30.0],
        [8.68, 0.29 / 4.0, 60.0],
    ];
    let acids = Chromatogram::new(minutes.clone(), mv(run(&acids, &minutes, 0.05)))
        .void(0.31)
        .substance("isobutyric acid", 6.0)
        .substance("butyric acid", 7.6)
        .substance("lost", 11.0);
    let (chart, read) = acids.draw().unwrap();
    let k: Vec<f64> = read.peaks.iter().map(|p| p.retention.unwrap()).collect();
    near("retention factor", k[1], 23.6, 0.002);
    near("retention factor", k[0], 18.3, 0.002);
    near("selectivity", k[1] / k[0], 1.29, 0.002);
    near("plates", read.peaks[2].plates.unwrap(), 14_334.0, 0.01);
    for (peak, area) in read.peaks.iter().zip([10.0, 30.0, 60.0]) {
        let got = peak.area.unwrap();
        near("area", got.value, area, 0.003);
        assert!(
            (got.value - area).abs() < 5.0 * got.error.unwrap(),
            "{got:?}"
        );
        near("part", peak.part.unwrap(), area / 100.0, 0.005);
        near("tailing", peak.tailing.unwrap(), 1.0, 0.03);
        assert!(!peak.is_cut);
    }
    assert_eq!(read.peaks[0].name.as_deref(), Some("isobutyric acid"));
    assert_eq!(read.absent, ["lost"]);
    picture("science_chromatogram", &chart, [760.0, 420.0]);
}

#[test]
fn peaks_that_touch_are_cut_and_told() {
    let minutes = steps(1.0, 8.0, 4_200);
    let peaks = [
        [3.0, 0.1, 20.0],
        [3.4, 0.1, 20.0],
        [5.2, 0.1, 8.0],
        [8.0, 0.1, 9.0],
    ];
    let signal = Quantity::new("Absorbance", "mAU", run(&peaks, &minutes, 0.03));
    let (chart, read) = Chromatogram::new(minutes, signal).draw().unwrap();
    assert_eq!(read.peaks.len(), 3, "the last one is never over");
    // alike neighbours lose as much to each other as they get
    for (peak, area) in read.peaks.iter().zip([20.0, 20.0, 8.0]) {
        near("area", peak.area.unwrap().value, area, 0.01);
    }
    assert!(read.peaks[0].is_cut && read.peaks[1].is_cut && !read.peaks[2].is_cut);
    near("resolution", read.peaks[1].resolution.unwrap(), 1.0, 0.02);
    picture("science_chromatogram_cut", &chart, [760.0, 420.0]);

    let minutes = steps(0.0, 5.0, 3_000);
    let signal = run(&[[4.9, 0.1, 9.0]], &minutes, 0.03);
    let (chart, read) = Chromatogram::new(minutes.clone(), Quantity::new("Signal", "mV", signal))
        .draw()
        .unwrap();
    assert_eq!(read.peaks[0].area, Err(NoArea::CutOff));
    assert_eq!(read.peaks[0].part, None);
    picture("science_chromatogram_end", &chart, [640.0, 360.0]);
    let signal = run(&[], &minutes, 0.03);
    let (_, read) = Chromatogram::new(minutes, Quantity::new("Signal", "mV", signal))
        .draw()
        .unwrap();
    assert!(read.peaks.is_empty(), "{:?}", read.peaks);
}

#[test]
fn an_isotope_pattern_stands_beside_the_measured_one() {
    // bromobenzene as a radical cation: 156 and 158 alike, 77 where bromine left; heights made
    let mz = [
        50.02, 51.02, 74.02, 77.04, 78.04, 155.957, 156.960, 157.956, 158.958,
    ];
    let height = [12.0, 30.0, 9.0, 100.0, 6.7, 71.0, 4.7, 69.5, 4.5];
    let spectrum = MassSpectrum::new(mz, height).ion(Ion::new("C6H5Br", 1), 0.3);
    let (chart, read) = spectrum.draw().unwrap();
    assert_eq!(read.base, 77.04);
    let pattern = read.pattern.unwrap().unwrap();
    assert_eq!(pattern.peaks.len(), 4);
    let [first, _, third, _] = pattern.peaks[..] else {
        panic!("{pattern:?}");
    };
    assert_eq!(first.expected, 1.0);
    // 0.4931 / 0.5069, and a little from two heavy carbon atoms
    near("bromine 81", third.expected, 0.9728 + 0.0018, 1e-3);
    assert!(first.off().unwrap().abs() < 5.0, "{first:?}");
    assert!(pattern.likeness > 0.999, "{}", pattern.likeness);
    picture("science_mass", &chart, [640.0, 480.0]);

    let other = MassSpectrum::new(mz, height).ion(Ion::new("C6H5Cl", 1), 0.3);
    let (chart, read) = other.draw().unwrap();
    assert_eq!(read.pattern, Some(Err(NoPattern::Absent)));
    picture("science_mass_absent", &chart, [640.0, 480.0]);
    let wrong = MassSpectrum::new(mz, height)
        .ion(Ion::new("C6Hx", 1), 0.3)
        .draw();
    assert!(matches!(wrong, Err(InputError::Formula { .. })));
}

/// RT/F at 25 °C, in volts.
const THERMAL: f64 = 0.025_692_579;

/// The current of a fast exchange of one electron on a flat electrode, by the semi-derivative of what is oxidized. The
/// potential goes from `ends[0]` to `ends[1]` and back in steps of 1 mV; `size` is n·F·A·c·√D.
fn exchange(ends: [f64; 2], standard: f64, rate: f64, size: f64) -> [Vec<f64>; 2] {
    let count = ((ends[1] - ends[0]).abs() * 1e3).round() as u32;
    let mut potential = steps(ends[0], ends[1], count);
    let back: Vec<f64> = potential.iter().rev().skip(1).copied().collect();
    potential.extend(back);
    let done = |e: &f64| size / (1.0 + exp((standard - e) / THERMAL));
    let done: Vec<f64> = potential.iter().map(done).collect();
    let step = 1e-3 / rate;
    let root: Vec<f64> = (0..=done.len()).map(|k| sqrt(k as f64 * step)).collect();
    let current = (0..done.len()).map(|n| {
        let parts = (0..n).map(|k| (done[k + 1] - done[k]) * (root[n - k] - root[n - k - 1]));
        2.0 / (step * sqrt(std::f64::consts::PI)) * parts.sum::<f64>()
    });
    let current = current.collect();
    [potential, current]
}

#[test]
fn a_fast_exchange_has_the_peaks_of_theory() {
    let (rate, size) = (0.1, 2.136e-5);
    let [potential, mut current] = exchange([-0.2, 0.6], 0.2, rate, size);
    // the electrode itself takes a current that changes evenly
    for (i, e) in current.iter_mut().zip(&potential) {
        *i += 2e-7 + 1e-6 * e;
    }
    let made = Voltammogram::new(potential, current, rate, "Ag/AgCl");
    let (chart, read) = made.draw().unwrap();
    // Nicholson and Shain: 0.4463 · √(F·v/(R·T)), 28.5 mV past the standard potential
    let height = 0.4463 * size * sqrt(rate / THERMAL);
    near("peak current", read.height.unwrap(), height, 0.01);
    let forward = read.forward.unwrap();
    assert!((forward.potential - 0.2285).abs() < 0.0015, "{forward:?}");
    let apart = read.separation.unwrap();
    assert!((0.057..0.060).contains(&apart), "{apart}");
    near("half-wave potential", read.half_wave.unwrap(), 0.2, 0.005);
    near("ratio", read.ratio.unwrap(), 1.0, 0.05);
    near("fast", read.fast, 0.057, 0.002);
    assert_eq!(read.sweeps, 2);
    picture("science_voltammogram", &chart, [560.0, 440.0]);
}

#[test]
fn a_reduction_and_its_old_axes_read_the_same() {
    let [potential, current] = exchange([-0.6, 0.2], -0.2, 0.05, 1e-5);
    let turned = |v: Vec<f64>| v.iter().map(|v| -v).collect::<Vec<_>>();
    let made = Voltammogram::new(turned(potential), turned(current), 0.05, "SCE")
        .convention(Convention::Us);
    let (chart, read) = made.draw().unwrap();
    assert!(!read.is_up);
    let forward = read.forward.unwrap();
    assert!((forward.potential - 0.1715).abs() < 0.0015, "{forward:?}");
    assert!(forward.current < 0.0);
    let height = 0.4463 * 1e-5 * sqrt(0.05 / THERMAL);
    near("peak current", read.height.unwrap(), height, 0.01);
    picture("science_voltammogram_us", &chart, [560.0, 440.0]);
}

#[test]
fn a_voltammogram_says_what_it_cannot_tell() {
    let [potential, current] = exchange([0.1, 0.6], 0.2, 0.1, 1e-5);
    let near_peak = Voltammogram::new(potential.clone(), current, 0.1, "SCE");
    let (chart, read) = near_peak.draw().unwrap();
    assert_eq!(read.height, Err(NoWave::NoBase));
    assert!(read.forward.is_ok() && read.ratio.is_none());
    picture("science_voltammogram_near", &chart, [560.0, 440.0]);
    let flat: Vec<f64> = potential.iter().map(|e| 1e-6 * e).collect();
    let flat = Voltammogram::new(potential, flat, 0.1, "SCE");
    let (_, read) = flat.draw().unwrap();
    assert_eq!(read.forward, Err(NoWave::NoPeak));
    let (_, read) = flat.cycle(3).draw().unwrap();
    assert_eq!(read.forward, Err(NoWave::NoSweep));
}

/// Impedances of `circuit` at 8 frequencies a decade, each part off by `noise` of the size.
fn sweep(decades: [f64; 2], noise: f64, of: impl Fn(f64) -> [f64; 2]) -> (Vec<f64>, Vec<[f64; 2]>) {
    let mut chance = Chance(2);
    let count = ((decades[1] - decades[0]) * 8.0) as u32;
    // instruments begin at the high end
    let frequency: Vec<f64> = steps(decades[1], decades[0], count)
        .into_iter()
        .map(exp10)
        .collect();
    let impedance = frequency.iter().map(|f| {
        let z = of(2.0 * std::f64::consts::PI * f);
        let size = libm::hypot(z[0], z[1]);
        z.map(|v| v + noise * size * chance.normal())
    });
    let impedance = impedance.collect();
    (frequency, impedance)
}

fn over([a, b]: [f64; 2]) -> [f64; 2] {
    let all = a * a + b * b;
    [a / all, -b / all]
}

/// A resistor and diffusion, beside a spread capacitor, after another resistor.
fn cell(omega: f64, [r0, r1, q, alpha, sigma]: [f64; 5]) -> [f64; 2] {
    let slow = if sigma > 0.0 {
        sigma / sqrt(omega)
    } else {
        0.0
    };
    let [a, b] = over([r1 + slow, -slow]);
    let size = q * pow(omega, alpha);
    let turn = alpha * std::f64::consts::FRAC_PI_2;
    let [c, d] = over([a + size * libm::cos(turn), b + size * libm::sin(turn)]);
    [r0 + c, d]
}

#[test]
fn a_circuit_is_found_again() {
    let want = [20.0, 250.0, 4e-5, 0.88, 60.0];
    let (frequency, impedance) = sweep([-1.0, 5.0], 0.005, |w| cell(w, want));
    let made = CellImpedance::new(frequency, impedance).circuit(Circuit::FlatDiffusion);
    let (chart, read) = made.draw().unwrap();
    let fitted = read.fitted.unwrap().unwrap();
    for (part, want) in fitted.parts.iter().zip(want) {
        let error = part.value.error.unwrap();
        assert!(
            (part.value.value - want).abs() < 3.0 * error,
            "{part:?}, not {want}"
        );
        assert!(error < 0.05 * want, "{part:?}");
    }
    near("scatter", fitted.scatter, 0.005, 0.2);
    picture("science_cell", &chart, [560.0, 760.0]);
}

#[test]
fn exact_arcs_give_exact_parts() {
    let alone = [10.0, 100.0, 1e-5, 1.0, 0.0];
    let (frequency, impedance) = sweep([0.0, 5.0], 0.0, |w| cell(w, alone));
    // the top of the arc is where ω·R·C is 1, half as high as wide
    let top = cell(1.0 / (100.0 * 1e-5), alone);
    near("top", -top[1], 50.0, 1e-12);
    let read = CellImpedance::new(frequency, impedance)
        .circuit(Circuit::Arc)
        .draw()
        .unwrap()
        .1;
    let fitted = read.fitted.unwrap().unwrap();
    for (part, want) in fitted.parts.iter().zip(alone) {
        near(part.name, part.value.value, want, 1e-6);
    }

    // a coating that lets the electrolyte through: 20 Ω, 3400 Ω with 4 nF, 2500 Ω with 1 µF
    let coating = |w: f64| {
        let fast = cell(w, [20.0, 3_400.0, 4e-9, 1.0, 0.0]);
        let slow = cell(w, [0.0, 2_500.0, 1e-6, 1.0, 0.0]);
        [fast[0] + slow[0], fast[1] + slow[1]]
    };
    let (frequency, impedance) = sweep([-1.0, 5.0], 0.002, coating);
    let made = CellImpedance::new(frequency, impedance).circuit(Circuit::TwoArcs);
    let (chart, read) = made.draw().unwrap();
    let fitted = read.fitted.unwrap().unwrap();
    for (part, want) in fitted
        .parts
        .iter()
        .zip([20.0, 3_400.0, 4e-9, 2_500.0, 1e-6])
    {
        near(part.name, part.value.value, want, 0.05);
    }
    picture("science_cell_two", &chart, [560.0, 760.0]);
}

#[test]
fn a_cell_without_a_circuit_says_why() {
    let (frequency, impedance) = sweep([0.0, 5.0], 0.002, |w| {
        cell(w, [10.0, 100.0, 1e-5, 1.0, 0.0])
    });
    let made = CellImpedance::new(frequency, impedance);
    let (chart, read) = made.draw().unwrap();
    assert!(read.fitted.is_none());
    picture("science_cell_bare", &chart, [560.0, 760.0]);
    let few = made
        .circuit(Circuit::TwoArcs)
        .over(Span::new(1.0, 1.5).unwrap());
    let (chart, read) = few.draw().unwrap();
    assert_eq!(
        read.fitted,
        Some(Err(NoCircuit::TooFew { have: 2, need: 3 }))
    );
    picture("science_cell_few", &chart, [560.0, 760.0]);
    assert!(CellImpedance::new([1.0], [[0.0, 0.0]]).draw().is_err());
    // one resistor tells nothing about a capacitor
    let (frequency, impedance) = sweep([0.0, 3.0], 0.01, |_| [5.0, 0.0]);
    let plain = CellImpedance::new(frequency, impedance).circuit(Circuit::Arc);
    assert!(plain.draw().unwrap().1.fitted.unwrap().is_err());
}
