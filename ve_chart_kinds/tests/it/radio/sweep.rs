//! S-parameters over frequency.

use std::f64::consts::TAU;

use ve_chart_kinds::radio::network::Network;
use ve_chart_kinds::radio::{Complex, Curve, DelayError, SweepChart, SweepError, View};

use super::{close, near};
use crate::picture::picture;

/// The corner of the filter, in hertz.
const CORNER: f64 = 1e9;

/// A Butterworth low-pass of order 3: S21 = 1/(s³ + 2s² + 2s + 1), S11 = s³ times that, s in parts of the corner.
fn low_pass() -> Network {
    let frequency: Vec<f64> = (1..=300).map(|k| 1e7 * f64::from(k)).collect();
    let values = frequency.iter().flat_map(|f| {
        let s = Complex::new(0.0, f / CORNER);
        let two = Complex::new(2.0, 0.0);
        let under = ((s + two) * s + two) * s + Complex::ONE;
        let (passes, returns) = (Complex::ONE / under, s * s * s / under);
        [returns, passes, passes, returns]
    });
    let values = values.collect();
    Network::new(vec![50.0; 2], frequency, values).unwrap()
}

#[test]
fn a_filter_reads_as_its_formula() {
    let chart = SweepChart::of(&low_pass(), &[[2, 1], [1, 1]]).unwrap();
    let chart = chart
        .views([View::Magnitude, View::Phase, View::Delay, View::Smith])
        .marker(CORNER)
        .marker(2.0 * CORNER);
    let (chart, reading) = chart.draw().unwrap();
    let [Some(passes), Some(returns)] = &reading.markers[0][..] else {
        panic!("both are there");
    };
    // half the power each way; the phase of 1/(−j − 2 + 2j + 1) is −135°
    near(passes.level, -3.0103, 1e-4);
    near(returns.level, -3.0103, 1e-4);
    near(passes.degrees, -135.0, 1e-9);
    // at Ω = 1 the delay is (2 + Ω² + 2Ω⁴)/(1 + Ω⁶) = 5/2 over the corner's angular frequency
    near(passes.delay.unwrap(), 2.5 / (TAU * CORNER), 2e-13);
    assert_eq!(passes.reflection, None);
    near(returns.reflection.unwrap().return_loss, 3.0103, 1e-4);
    let above = reading.markers[1][0].as_ref().unwrap();
    near(above.level, -10.0 * libm::log10(65.0), 1e-9);
    assert_eq!(reading.curves[0].delays_missing, 0);
    assert_eq!(reading.curves[0].lowest.unwrap()[0], 3e9);
    picture("radio_sweep", &chart, [460.0, 860.0]);
}

#[test]
fn a_line_delays_all_by_the_same() {
    // 20 ps at uneven steps
    let frequency = vec![1e9, 1.5e9, 4e9, 5e9, 9e9];
    let values = frequency
        .iter()
        .map(|f| Complex::polar(0.9, -360.0 * f * 20e-12));
    let curve = Curve::passing("S21", values.collect());
    let chart = SweepChart::new(frequency.clone(), vec![curve]);
    let chart = frequency
        .iter()
        .fold(chart, |c, f| c.marker(*f))
        .marker(2.2e9);
    let (_, reading) = chart.draw().unwrap();
    for marks in &reading.markers {
        near(marks[0].as_ref().unwrap().delay.unwrap(), 20e-12, 1e-21);
    }
}

#[test]
fn a_phase_that_bends_evenly_is_exact_inside() {
    // −0.02·f² radians, f in GHz: 0.04·f/(2π) ns
    let gigahertz = [1.0f64, 2.0, 2.5, 4.0, 4.2, 6.0];
    let frequency: Vec<f64> = gigahertz.iter().map(|f| f * 1e9).collect();
    let values = gigahertz.map(|f| Complex::polar(1.0, (-0.02 * f * f).to_degrees()));
    let chart = SweepChart::new(frequency, vec![Curve::passing("S21", values.to_vec())]);
    let chart = gigahertz.iter().fold(chart, |c, f| c.marker(f * 1e9));
    let (_, reading) = chart.draw().unwrap();
    for (f, marks) in gigahertz.iter().zip(&reading.markers).skip(1).take(4) {
        let delay = marks[0].as_ref().unwrap().delay.unwrap();
        near(delay, 0.04 * f / TAU * 1e-9, 1e-20);
    }
}

#[test]
fn steps_too_wide_give_no_delay() {
    // 100° a step between the third and the fourth
    let degrees = [0.0, -10.0, -20.0, -120.0, -130.0, -140.0];
    let values = degrees.map(|d| Complex::polar(1.0, d)).to_vec();
    let frequency: Vec<f64> = (1..=6).map(|k| f64::from(k) * 1e9).collect();
    let chart = SweepChart::new(frequency, vec![Curve::passing("S21", values)]);
    let chart = chart
        .views([View::Phase, View::Delay])
        .marker(3e9)
        .marker(5e9);
    let (chart, reading) = chart.draw().unwrap();
    assert_eq!(reading.curves[0].delays_missing, 2);
    let delay = |marker: usize| reading.markers[marker][0].as_ref().unwrap().delay;
    assert_eq!(delay(0), Err(DelayError::WideStep));
    near(delay(1).unwrap(), 10.0 / 360.0 / 1e9, 1e-20);
    picture("radio_sweep_wide_step", &chart, [420.0, 320.0]);
    // not one delay: the pane still says why
    let turns = (0..5).map(|k| Complex::polar(1.0, 120.0 * f64::from(k)));
    let frequency = (1..=5).map(|k| f64::from(k) * 1e9).collect();
    let chart = SweepChart::new(frequency, vec![Curve::passing("S21", turns.collect())]);
    let (chart, reading) = chart.views([View::Phase, View::Delay]).draw().unwrap();
    assert_eq!(reading.curves[0].delays_missing, 5);
    picture("radio_sweep_no_delay", &chart, [420.0, 320.0]);
    let one = SweepChart::new(vec![1e9], vec![Curve::passing("S21", vec![Complex::ONE])]);
    let (_, reading) = one.marker(1e9).draw().unwrap();
    let delay = reading.markers[0][0].as_ref().unwrap().delay;
    assert_eq!(delay, Err(DelayError::OnePoint));
}

#[test]
fn a_marker_between_two_frequencies_reads_the_line_drawn() {
    let values = vec![Complex::polar(1.0, 170.0), Complex::polar(0.1, -170.0)];
    let chart = SweepChart::new(vec![1e9, 2e9], vec![Curve::passing("S21", values)]);
    let (_, reading) = chart.marker(1.5e9).draw().unwrap();
    let mark = reading.markers[0][0].as_ref().unwrap();
    near(mark.level, -10.0, 1e-9);
    near(mark.degrees.abs(), 180.0, 1e-9);
}

#[test]
fn a_chart_without_sense_is_refused() {
    let passes = |values| vec![Curve::passing("S21", values)];
    let one = vec![Complex::ONE; 2];
    let refuse = |frequency: &[f64], curves| SweepChart::new(frequency.to_vec(), curves).draw();
    assert_eq!(refuse(&[], passes(vec![])), Err(SweepError::Empty));
    assert_eq!(
        refuse(&[2.0, 1.0], passes(one.clone())),
        Err(SweepError::Frequency)
    );
    assert_eq!(
        refuse(&[1.0], passes(one.clone())),
        Err(SweepError::Curve { at: 0 })
    );
    let smith = SweepChart::new(vec![1.0, 2.0], passes(one)).views([View::Smith]);
    assert_eq!(smith.draw(), Err(SweepError::Smith));
    assert_eq!(SweepChart::of(&low_pass(), &[[3, 1]]), None);
}

#[test]
fn a_network_names_its_parameters() {
    let network = low_pass();
    assert_eq!(network.name(2, 1).unwrap(), "S21");
    assert_eq!(network.name(0, 1), None);
    let two = network.two_port(99).unwrap();
    close(two.s21, network.curve(2, 1).unwrap()[99], 0.0);
    assert_eq!(network.two_port(300), None);
    let many = Network::new(vec![50.0; 11], vec![1.0], vec![Complex::ZERO; 121]).unwrap();
    assert_eq!(many.name(11, 2).unwrap(), "S11,2");
}
