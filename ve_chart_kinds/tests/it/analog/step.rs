//! Rise, overshoot and settling against responses of the first and the second order, whose numbers follow from a formula.

use std::f64::consts::PI;

use libm::{cos, exp, log, sin};
use ve_chart::{Column, Gap, GapWhy, Series};
use ve_chart_kinds::analog::{AnalogError, NoReading, Step, StepReading};

use crate::picture::picture;

/// `len` moments from `start`, a `step` apart.
fn moments(start: f64, step: f64, len: usize) -> Column {
    Column::Even { start, step, len }
}

fn over(time: &Column, value: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..time.len())
        .filter_map(|row| time.get(row))
        .map(value)
        .collect()
}

/// A first order response with a time constant of 1 s, from 0.
fn first(t: f64) -> f64 {
    if t < 0.0 { 0.0 } else { 1.0 - exp(-t) }
}

/// A second order response with a natural frequency of 1 rad/s, from 0.
fn second(damping: f64, t: f64) -> f64 {
    if t < 0.0 {
        return 0.0;
    }
    let ringing = (1.0 - damping * damping).sqrt();
    let turn = ringing * t;
    1.0 - exp(-damping * t) * (cos(turn) + damping / ringing * sin(turn))
}

/// Where `f` passes 0 between `a` and `b`.
fn root(mut a: f64, mut b: f64, f: impl Fn(f64) -> f64) -> f64 {
    let is_up = f(b) > 0.0;
    for _ in 0..200 {
        let middle = f64::midpoint(a, b);
        if (f(middle) > 0.0) == is_up {
            b = middle;
        } else {
            a = middle;
        }
    }
    a
}

/// Noise of a deviation of 1, the same in every run: sums of twelve even draws.
fn noise(len: usize) -> Vec<f64> {
    let mut state = 1_u64;
    let mut draw = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1_u64 << 53) as f64
    };
    (0..len)
        .map(|_| (0..12).map(|_| draw()).sum::<f64>() - 6.0)
        .collect()
}

fn read(step: &Step) -> StepReading {
    step.draw().unwrap().1
}

fn near(got: f64, want: f64, off: f64) {
    assert!(
        (got - want).abs() <= off,
        "{got} is not {want} within {off}"
    );
}

#[test]
fn a_first_order_step_rises_and_settles_by_its_time_constant() {
    let time = moments(0.0, 1e-3, 20_001);
    let step = Step::new("Voltage", "V", time.clone(), over(&time, first)).start(0.0);
    let known = read(&step.clone().levels(0.0, 1.0));
    near(known.rise.unwrap().time, log(9.0), 1e-6);
    near(known.settling.unwrap().time, log(50.0), 1e-6);
    assert_eq!(known.overshoot.unwrap().part, 0.0);
    let found = read(&step);
    near(found.to.unwrap().value, 1.0, 1e-7);
    near(found.rise.unwrap().time, log(9.0), 1e-5);
    near(found.settling.unwrap().time, log(50.0), 1e-5);
    let other = read(&step.levels(0.0, 1.0).band(0.05).rise(0.2, 0.8));
    near(other.rise.unwrap().time, log(4.0), 1e-6);
    near(other.settling.unwrap().time, log(20.0), 1e-6);
}

#[test]
fn a_second_order_step_overshoots_by_its_damping() {
    let time = moments(-5.0, 1e-3, 45_001);
    for damping in [0.2, 0.5, 0.7] {
        let value = over(&time, |t| second(damping, t));
        let step = Step::new("Voltage", "V", time.clone(), value).start(0.0);
        near(
            read(&step).overshoot.unwrap().part,
            read(&step.clone().levels(0.0, 1.0)).overshoot.unwrap().part,
            1e-3,
        );
        let reading = read(&step.levels(0.0, 1.0));
        let ringing = (1.0 - damping * damping).sqrt();
        let peak = reading.overshoot.unwrap();
        near(peak.part, exp(-PI * damping / ringing), 1e-5);
        near(peak.at, PI / ringing, 2e-3);
        let up = |part: f64| root(0.0, PI / ringing, |t| second(damping, t) - part);
        near(reading.rise.unwrap().time, up(0.9) - up(0.1), 1e-5);
        // the last way into the band, by a search from the end
        let is_out = |t: f64| (second(damping, t) - 1.0).abs() > 0.02;
        let last = (0..4_000_000)
            .rev()
            .map(|k| f64::from(k) * 1e-5)
            .find(|t| is_out(*t))
            .unwrap();
        near(reading.settling.unwrap().time, last, 2e-4);
    }
}

#[test]
fn a_step_down_reads_as_one_up() {
    let time = moments(-2e-3, 1e-6, 32_001);
    let ring = |t: f64| second(0.4, t * 1e3);
    let up = over(&time, ring);
    let down: Vec<f64> = up.iter().map(|v| 3.3 - 1.5 * v).collect();
    let others = [0.6, 0.8].map(|damping| {
        let value = over(&time, |t| 3.3 - 1.5 * second(damping, t * 1e3));
        Series::new(time.clone(), value).unwrap()
    });
    let up = read(&Step::new("Voltage", "V", time.clone(), up).start(0.0));
    let step = Step::new("Voltage", "V", time, down)
        .start(0.0)
        .over(others);
    let (chart, down) = step.draw().unwrap();
    near(down.rise.unwrap().time, up.rise.unwrap().time, 1e-9);
    near(
        down.overshoot.unwrap().part,
        up.overshoot.unwrap().part,
        1e-9,
    );
    near(down.settling.unwrap().time, up.settling.unwrap().time, 1e-9);
    near(down.to.unwrap().value, 1.8, 1e-4);
    picture("step_down", &chart, [460.0, 300.0]);
}

#[test]
fn noise_makes_no_overshoot() {
    let time = moments(-2.0, 1e-3, 22_001);
    let hiss = noise(time.len());
    let with = |of: &dyn Fn(f64) -> f64| -> Vec<f64> {
        let clean = over(&time, of);
        clean
            .iter()
            .zip(&hiss)
            .map(|(v, n)| v + 0.004 * n)
            .collect()
    };
    let slow = read(&Step::new("Voltage", "V", time.clone(), with(&first)).start(0.0));
    assert_eq!(slow.overshoot, Err(NoReading::InNoise));
    near(slow.to.unwrap().noise, 0.004, 4e-4);
    near(slow.rise.unwrap().time, log(9.0), 0.1);
    let ringing = with(&|t| second(0.5, t));
    let step = Step::new("Voltage", "V", time.clone(), ringing).start(0.0);
    let (chart, reading) = step.draw().unwrap();
    near(reading.overshoot.unwrap().part, 0.163, 0.02);
    picture("step_noisy", &chart, [460.0, 300.0]);
}

#[test]
fn what_the_data_do_not_allow_has_its_reason() {
    let time = moments(0.0, 1e-3, 20_001);
    let value = over(&time, |t| second(0.5, t - 2.0));
    let step = Step::new("Voltage", "V", time.clone(), value.clone());
    assert_eq!(read(&step).settling, Err(NoReading::NoStart));
    assert!(read(&step).rise.is_ok() && read(&step).overshoot.is_ok());
    let early = read(&step.clone().start(8.0));
    assert_eq!(early.from.unwrap_err(), NoReading::FirstMoves);

    let gap = |rows| {
        vec![Gap {
            rows,
            why: GapWhy::NotRecorded,
        }]
    };
    // over the peak, about 5.6 s
    let (chart, hidden) = step
        .clone()
        .start(2.0)
        .gaps(gap(5000..6500))
        .draw()
        .unwrap();
    assert_eq!(hidden.overshoot, Err(NoReading::Gap));
    assert!(hidden.rise.is_ok() && hidden.settling.is_ok());
    picture("step_gap", &chart, [460.0, 300.0]);
    // a cut without a row of its own, within the rise
    let cut = read(&step.start(2.0).gaps(gap(3000..3000)));
    assert_eq!(cut.rise, Err(NoReading::Gap));

    let short = |len: usize| {
        Step::new(
            "Voltage",
            "V",
            moments(0.0, 1e-3, len),
            value[..len].to_vec(),
        )
    };
    let (chart, moving) = short(4500).start(2.0).draw().unwrap();
    assert_eq!(moving.to.unwrap_err(), NoReading::LastMoves);
    assert_eq!(moving.settling, Err(NoReading::LastMoves));
    picture("step_moving", &chart, [460.0, 300.0]);
    let known = read(&short(7500).start(2.0).levels(0.0, 1.0));
    assert_eq!(known.settling, Err(NoReading::NotSettled));
    near(known.overshoot.unwrap().part, 0.163, 1e-3);

    let square = over(&time, |t| if t < 2.0 { 0.0 } else { 1.0 });
    let square = read(&Step::new("Voltage", "V", time.clone(), square).start(2.0));
    assert_eq!(square.rise, Err(NoReading::TooFast));
    assert_eq!(square.overshoot.unwrap().part, 0.0);
    let flat = read(&Step::new("Voltage", "V", time, vec![1.0; 20_001]).start(2.0));
    assert_eq!(flat.rise, Err(NoReading::NoStep));
}

#[test]
fn settings_and_data_that_make_no_sense_are_refused() {
    let step = || Step::new("Voltage", "V", vec![0.0, 1.0], vec![0.0, 1.0]);
    let refused = |step: Step| matches!(step.draw(), Err(AnalogError::Setting(_)));
    assert!(refused(step().band(0.0)));
    assert!(refused(step().rise(0.9, 0.1)));
    assert!(refused(step().start(f64::NAN)));
    let back = Step::new("Voltage", "V", vec![1.0, 0.0], vec![0.0, 1.0]);
    assert_eq!(back.draw().unwrap_err(), AnalogError::NotRising { row: 1 });
    let empty = Step::new("Voltage", "V", vec![], vec![]);
    assert_eq!(read(&empty).rise, Err(NoReading::NoFirstLevel));
}
