//! Margins against loops computed with complex numbers: at a margin, the loop with that much more gain or that much less
//! phase meets the critical point.

use std::f64::consts::TAU;

use libm::{atan, cbrt, cos, exp10, hypot, log10, sin};
use ve_chart::{Column, GapWhy, Mark};
use ve_chart_kinds::analog::{AnalogError, Bode, BodeReading, Critical, Crossing, NoMargin, What};

use crate::picture::picture;

type C = [f64; 2];

fn mul([a, b]: C, [c, d]: C) -> C {
    [a * c - b * d, a * d + b * c]
}

fn div(a: C, [c, d]: C) -> C {
    let under = c * c + d * d;
    mul(a, [c / under, -d / under])
}

/// Frequencies from 10^`from` to 10^`to` hertz, `each` for a decade.
fn sweep(from: i32, to: i32, each: i32) -> Vec<f64> {
    let count = (to - from) * each;
    (0..=count)
        .map(|k| exp10(f64::from(from) + f64::from(k) / f64::from(each)))
        .collect()
}

/// The loop `gain`, a function of jω, at `frequencies`.
fn of(frequencies: &[f64], gain: impl Fn(C) -> C) -> Bode {
    let points: Vec<C> = frequencies.iter().map(|f| gain([0.0, TAU * f])).collect();
    Bode::from_complex(frequencies.to_vec(), &points)
}

fn read(bode: &Bode) -> BodeReading {
    bode.draw().unwrap().1
}

fn near(got: f64, want: f64, off: f64) {
    assert!(
        (got - want).abs() <= off,
        "{got} is not {want} within {off}"
    );
}

/// Every margin of `reading` leads the loop `gain` onto −1.
fn meets_critical(reading: &BodeReading, gain: impl Fn(C) -> C) {
    let at = |c: &Crossing| gain([0.0, TAU * c.frequency]);
    for c in &reading.crossovers {
        let turn = -c.margin.to_radians();
        let [re, im] = mul(at(c), [cos(turn), sin(turn)]);
        near(hypot(re + 1.0, im), 0.0, 1e-3);
    }
    for c in &reading.phase_crossings {
        let more = exp10(c.margin / 20.0);
        let [re, im] = at(c).map(|v| v * more);
        near(hypot(re + 1.0, im), 0.0, 1e-3);
    }
}

/// 4 / (s + 1)³: the phase is −180° at ω = √3, where the gain is 4/8.
fn three_poles(s: C) -> C {
    let pole = [1.0 + s[0], s[1]];
    div([4.0, 0.0], mul(pole, mul(pole, pole)))
}

#[test]
fn three_equal_poles_have_the_margins_of_their_formula() {
    let bode = of(&sweep(-3, 2, 100), three_poles);
    let (chart, reading) = bode.draw().unwrap();
    let gain = reading.gain_margin.unwrap();
    near(gain.margin, 20.0 * log10(2.0), 1e-3);
    near(gain.frequency * TAU, 3.0_f64.sqrt(), 1e-3);
    let phase = reading.phase_margin.unwrap();
    // |L| = 1 where 1 + ω² = 4^(2/3)
    let w = (cbrt(16.0) - 1.0).sqrt();
    near(phase.frequency * TAU, w, 1e-3);
    near(phase.margin, 180.0 - 3.0 * atan(w).to_degrees(), 1e-2);
    assert_eq!(reading.crossovers.len(), 1);
    assert_eq!(reading.phase_crossings.len(), 1);
    assert_eq!((reading.hidden.len(), reading.doubts.len()), (0, 0));
    meets_critical(&reading, three_poles);
    picture("bode_loop", &chart, [460.0, 380.0]);
}

/// A loop with two resonances over its first crossover: at the lower one the gain passes 0 dB twice more.
fn resonant(s: C) -> C {
    let peak = |f: f64, damping: f64| {
        let w = TAU * f;
        let under = [w * w - s[1] * s[1], 2.0 * damping * w * s[1]];
        div([w * w, 0.0], under)
    };
    let slow = div([TAU * 100.0, 0.0], s);
    mul(slow, mul(peak(1e3, 0.02), peak(1e4, 0.0001)))
}

#[test]
fn a_loop_that_passes_0_db_several_times_has_every_margin() {
    let bode = of(&sweep(1, 5, 2000), resonant);
    let (chart, reading) = bode.draw().unwrap();
    // each change of sign of the gain in dB, found on a far finer sweep
    let fine = sweep(1, 5, 100_000);
    let over: Vec<bool> = fine
        .iter()
        .map(|f| {
            let [re, im] = resonant([0.0, TAU * f]);
            hypot(re, im) > 1.0
        })
        .collect();
    let want: Vec<f64> = (1..fine.len())
        .filter(|i| over[*i] != over[i - 1])
        .map(|i| fine[i])
        .collect();
    assert_eq!(want.len(), 3);
    assert_eq!(reading.crossovers.len(), want.len());
    for (got, want) in reading.crossovers.iter().zip(&want) {
        near(got.frequency / want, 1.0, 1e-4);
    }
    meets_critical(&reading, resonant);
    let least = reading.phase_margin.unwrap();
    assert!(
        reading
            .crossovers
            .iter()
            .all(|c| c.margin.abs() >= least.margin.abs())
    );
    picture("bode_several_crossings", &chart, [560.0, 420.0]);
}

/// 20 (s + 1)² / s³: stable, though the gain is over 0 dB where the phase is −180°, at ω = 1.
fn conditional(s: C) -> C {
    let zero = [1.0 + s[0], s[1]];
    let over = mul([20.0, 0.0], mul(zero, zero));
    div(over, mul(s, mul(s, s)))
}

#[test]
fn a_loop_that_may_not_lose_gain_has_a_negative_gain_margin() {
    // the data are folded: a phase of −270° is given as 90°
    let folded = of(&sweep(-3, 2, 100), conditional);
    near(folded.phase.get(0).unwrap(), 90.0, 1.0);
    let bode = folded.phase_near(-270.0);
    let reading = read(&bode);
    let gain = reading.gain_margin.unwrap();
    near(gain.margin, -20.0 * log10(40.0), 1e-3);
    near(gain.frequency * TAU, 1.0, 1e-4);
    near(gain.phase, -180.0, 1e-9);
    meets_critical(&reading, conditional);
}

/// An integrator of 1 kHz with a delay: every number follows from a line.
#[test]
fn a_delay_unwraps_and_passes_the_critical_phase_many_times() {
    let delay = 100e-6;
    let gain = |s: C| {
        let turn = -s[1] * delay;
        mul(div([TAU * 1e3, 0.0], s), [cos(turn), sin(turn)])
    };
    // even steps of 10 Hz: 0.36° each
    let frequencies: Vec<f64> = (1..=5000).map(|k| 10.0 * f64::from(k)).collect();
    let bode = of(&frequencies, gain);
    let (chart, reading) = bode.draw().unwrap();
    let phase = reading.phase_margin.unwrap();
    near(phase.frequency, 1e3, 1e-3);
    near(phase.margin, 90.0 - 36.0, 1e-3);
    // ωT = π/2 + 2πk: 2.5 kHz, 12.5 kHz, ...
    assert_eq!(reading.phase_crossings.len(), 5);
    for (k, c) in (0..).zip(&reading.phase_crossings) {
        let f = 2500.0 + 1e4 * f64::from(k);
        near(c.frequency, f, 1e-3);
        near(c.phase, -180.0 - 360.0 * f64::from(k), 1e-9);
        near(c.margin, 20.0 * log10(f / 1e3), 1e-3);
    }
    near(reading.gain_margin.unwrap().frequency, 2500.0, 1e-3);
    assert_eq!(reading.doubts, []);
    let Mark::Line(line) = &chart.panes[1].layers[0].mark else {
        panic!("the phase comes first");
    };
    near(line.point(4999)[1], -90.0 - 360.0 * 5.0, 1e-6);
    meets_critical(&reading, gain);
    picture("bode_delay", &chart, [460.0, 380.0]);
}

#[test]
fn a_large_step_of_the_phase_is_told_and_not_believed() {
    // the phase falls by 170° between two rows, just where the gain passes 0 dB
    let bode = Bode::new(
        vec![100.0, 200.0, 300.0, 400.0],
        vec![10.0, 5.0, -5.0, -10.0],
        vec![-20.0, -30.0, 160.0, 150.0],
    );
    let (chart, reading) = bode.draw().unwrap();
    assert_eq!(reading.doubts.len(), 1);
    assert_eq!(reading.doubts[0].between, [200.0, 300.0]);
    assert_eq!(reading.doubts[0].step, -170.0);
    let Err(NoMargin::Hidden(hidden)) = reading.phase_margin else {
        panic!("{:?}", reading.phase_margin);
    };
    assert!(hidden.what == What::Gain && !hidden.in_gap);
    assert!(matches!(reading.gain_margin, Err(NoMargin::Hidden(_))));
    let Mark::Line(line) = &chart.panes[1].layers[0].mark else {
        panic!("the phase comes first");
    };
    assert_eq!(line.gaps().len(), 1, "no line goes over the step");
    picture("bode_unsure", &chart, [460.0, 380.0]);
}

#[test]
fn a_whole_phase_keeps_its_turns() {
    let bode = |phase: Vec<f64>| Bode::new(vec![1.0, 2.0, 3.0], vec![3.0, 2.0, 1.0], phase);
    let steps = |bode: Bode| -> Vec<f64> { read(&bode).doubts.iter().map(|d| d.step).collect() };
    assert_eq!(steps(bode(vec![0.0, -200.0, -210.0])), [160.0]);
    let whole = bode(vec![0.0, -200.0, -210.0]).whole_phase();
    assert_eq!(steps(whole), [-200.0], "drawn as given, and still told");
}

#[test]
fn a_crossing_where_the_coherence_is_low_is_not_read() {
    let frequencies = sweep(-3, 2, 20);
    let low = |f: &f64| if (0.15..0.35).contains(f) { 0.3 } else { 0.99 };
    let bode = of(&frequencies, three_poles)
        .coherence(frequencies.iter().map(low).collect::<Column>(), 0.8);
    let (chart, reading) = bode.draw().unwrap();
    let Err(NoMargin::Hidden(hidden)) = reading.phase_margin else {
        panic!("{:?}", reading.phase_margin);
    };
    assert!(hidden.in_gap && hidden.between[0] < 0.15 && hidden.between[1] >= 0.35);
    let Mark::Line(line) = &chart.panes[0].layers[0].mark else {
        panic!("the gain comes first");
    };
    assert_eq!(line.gaps().len(), 1);
    assert_eq!(line.gaps()[0].why, GapWhy::NotTrusted);
    picture("bode_low_coherence", &chart, [460.0, 380.0]);
}

#[test]
fn a_loop_without_a_crossing_says_why() {
    let one_pole = |gain: f64| {
        of(&sweep(-2, 1, 50), move |s| {
            div([gain, 0.0], [1.0 + s[0], s[1]])
        })
    };
    let (chart, low) = one_pole(0.5).draw().unwrap();
    assert_eq!(low.phase_margin, Err(NoMargin::GainUnder));
    assert_eq!(low.gain_margin, Err(NoMargin::PhaseOff(Critical::HalfTurn)));
    picture("bode_no_margins", &chart, [460.0, 380.0]);
    assert_eq!(read(&one_pole(1e6)).phase_margin, Err(NoMargin::GainOver));
    let none = Bode::new(vec![1.0, 2.0], vec![f64::NAN; 2], vec![0.0; 2]);
    assert_eq!(read(&none).phase_margin, Err(NoMargin::NoData));
    let filter = one_pole(2.0).filter();
    assert_eq!(read(&filter).phase_margin, Err(NoMargin::NoLoop));
}

#[test]
fn a_loop_measured_with_its_minus_sign_has_the_same_margins() {
    let frequencies = sweep(-3, 2, 100);
    let turned = of(&frequencies, |s| three_poles(s).map(|v| -v));
    let (a, b) = (
        read(&turned.critical(Critical::Zero)),
        read(&of(&frequencies, three_poles)),
    );
    let margins = |r: &BodeReading| [r.phase_margin, r.gain_margin].map(|m| m.unwrap().margin);
    for (a, b) in margins(&a).into_iter().zip(margins(&b)) {
        near(a, b, 1e-9);
    }
}

#[test]
fn a_row_right_at_0_db_counts_once() {
    let bode = Bode::new(
        vec![1.0, 10.0, 100.0],
        vec![20.0, 0.0, -20.0],
        vec![-90.0, -120.0, -200.0],
    );
    let reading = read(&bode);
    assert_eq!(reading.crossovers.len(), 1);
    let phase = reading.phase_margin.unwrap();
    assert_eq!((phase.frequency, phase.margin), (10.0, 60.0));
    // three quarters of the way over a decade
    let gain = reading.gain_margin.unwrap();
    near(gain.frequency, exp10(1.75), 1e-9);
    near(gain.margin, 15.0, 1e-9);
}

#[test]
fn data_that_make_no_plot_are_refused() {
    let bode = |f: Vec<f64>| Bode::new(f, vec![0.0; 2], vec![0.0; 2]).draw().unwrap_err();
    assert!(matches!(bode(vec![1.0]), AnalogError::Data(_)));
    assert_eq!(bode(vec![2.0, 1.0]), AnalogError::NotRising { row: 1 });
    assert_eq!(bode(vec![0.0, 1.0]), AnalogError::NotPositive { row: 0 });
}
