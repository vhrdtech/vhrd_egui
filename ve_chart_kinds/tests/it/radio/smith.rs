//! The Smith chart and its circles.

use ve_chart::{Chart, Mark};
use ve_chart_kinds::radio::twoport::{CircleError, End, TwoPort, Unstable};
use ve_chart_kinds::radio::{Ask, Complex, Part, SmithChart, SmithError, Trace};

use super::twoport::{froehner_500, froehner_750, piers};
use super::{close, near};
use crate::picture::picture;

/// A resistor of 25 Ω, 2 nH and 1 pF in a row, from 0.5 to 8 GHz.
fn antenna() -> Trace {
    let frequency: Vec<f64> = (0..151).map(|k| 0.5e9 + 50e6 * f64::from(k)).collect();
    let gamma = frequency.iter().map(|f| {
        let w = std::f64::consts::TAU * f;
        let z = Complex::new(25.0, w * 2e-9 - 1.0 / (w * 1e-12));
        let r = Complex::new(50.0, 0.0);
        (z - r) / (z + r)
    });
    let gamma = gamma.collect();
    Trace::new("antenna", frequency, gamma)
}

/// All names that a chart writes at a point of the plane.
fn written(chart: &Chart) -> Vec<String> {
    let layers = chart.panes.iter().flat_map(|p| &p.layers);
    let names = layers.filter_map(|l| match &l.mark {
        Mark::Names(names) => Some(names.iter().map(|n| n.text.to_string())),
        _ => None,
    });
    names.flatten().collect()
}

#[test]
fn a_curve_is_read_at_its_markers() {
    let resonance = 1.0 / (std::f64::consts::TAU * (2e-9f64 * 1e-12).sqrt());
    let chart = SmithChart::new(50.0)
        .trace(antenna())
        .circle(Ask::Swr(2.0))
        .circle(Ask::Swr(3.0))
        .marker(1.5e9)
        .marker(resonance)
        .marker(20e9);
    let (chart, reading) = chart.draw().unwrap();
    let at = reading.markers[1][0].unwrap();
    // 25 Ω in 50 Ω: a reflection of −1/3, a ratio of 2, 9.54 dB down
    close(at.gamma, Complex::new(-1.0 / 3.0, 0.0), 1e-4);
    close(at.impedance.unwrap(), Complex::new(25.0, 0.0), 0.01);
    near(at.swr.unwrap(), 2.0, 1e-3);
    near(at.return_loss, 9.542, 2e-3);
    let low = reading.markers[0][0].unwrap().impedance.unwrap();
    close(low, Complex::new(25.0, 18.850 - 106.103), 1e-3);
    assert_eq!(reading.markers[2], [None], "past the last frequency");
    picture("radio_smith_curve", &chart, [420.0, 420.0]);
}

#[test]
fn an_unstable_load_is_marked() {
    let chart = SmithChart::new(50.0)
        .end(End::Load)
        .network(froehner_500(), None)
        .circle(Ask::Stability)
        .circle(Ask::Gain(12.0));
    let (chart, reading) = chart.draw().unwrap();
    assert_eq!(
        reading.circles[0].unstable,
        Some((Unstable::Inside, Part::Some))
    );
    picture("radio_smith_load", &chart, [420.0, 420.0]);
}

#[test]
fn sources_have_noise_and_gain() {
    let (network, noise) = piers();
    let chart = SmithChart::new(50.0)
        .network(network, Some(noise))
        .circle(Ask::Noise(2.0))
        .circle(Ask::Gain(8.0))
        .circle(Ask::Matching(1.0))
        .circle(Ask::Stability);
    let (chart, reading) = chart.draw().unwrap();
    assert!(reading.circles.iter().all(|c| c.circle.is_ok()));
    assert_eq!(reading.circles[3].unstable.unwrap().1, Part::None);
    assert_eq!(written(&chart), ["no unstable sources"]);
    picture("radio_smith_source", &chart, [420.0, 420.0]);
}

#[test]
fn a_circle_that_cannot_be_says_why_on_the_chart() {
    let chart = SmithChart::new(50.0)
        .end(End::Load)
        .network(froehner_750(), None)
        .circle(Ask::Gain(10.0))
        .circle(Ask::Gain(15.0))
        .circle(Ask::Noise(2.0));
    let (chart, reading) = chart.draw().unwrap();
    assert_eq!(reading.circles[2].circle, Err(CircleError::NoiseOfLoad));
    let texts = written(&chart);
    assert_eq!(texts.len(), 2);
    assert!(
        texts[0].contains("above the highest gain, 12.8"),
        "{texts:?}"
    );
    picture("radio_smith_reasons", &chart, [420.0, 420.0]);
}

/// The unstable side against what the far port reflects, at points all over it.
#[test]
fn the_unstable_part_is_where_the_far_port_reflects_more() {
    let p = Complex::polar;
    let networks = [
        froehner_500(),
        froehner_750(),
        // the chart's middle is unstable: a ring, a crescent and all of it
        TwoPort::new(p(1.1, 20.0), p(0.3, 10.0), p(2.0, 80.0), p(0.2, 0.0)),
        TwoPort::new(p(1.3, 20.0), p(0.01, 10.0), p(1.0, 80.0), p(0.1, 0.0)),
        TwoPort::new(p(1.05, 0.0), p(0.2, 0.0), p(2.0, 180.0), p(0.5, 0.0)),
    ];
    for (which, network) in networks.iter().enumerate() {
        for end in [End::Source, End::Load] {
            let chart = SmithChart::new(50.0).end(end).network(*network, None);
            let (_, reading) = chart.circle(Ask::Stability).draw().unwrap();
            let Some((side, part)) = reading.circles[0].unstable else {
                panic!("{which}: no circle");
            };
            let circle = reading.circles[0].circle.unwrap();
            let mut seen = [false; 2];
            for (x, y) in (-9..=9).flat_map(|x| (-9..=9).map(move |y| (x, y))) {
                let gamma = Complex::new(f64::from(x) / 10.0, f64::from(y) / 10.0);
                let edge = ((gamma - circle.center).abs() - circle.radius).abs();
                if gamma.abs() > 0.97 || edge < 0.02 {
                    continue;
                }
                let far = match end {
                    End::Source => network.output(gamma),
                    End::Load => network.input(gamma),
                };
                let is_unstable = far.abs() > 1.0;
                seen[usize::from(is_unstable)] = true;
                let is_within = (gamma - circle.center).abs() < circle.radius;
                assert_eq!(
                    is_within == (side == Unstable::Inside),
                    is_unstable,
                    "{which}"
                );
            }
            match part {
                Part::None => assert!(!seen[1], "{which}"),
                Part::All => assert!(!seen[0], "{which}"),
                Part::Some => {}
            }
        }
    }
}

#[test]
fn a_chart_without_sense_is_refused() {
    assert_eq!(SmithChart::new(0.0).draw(), Err(SmithError::Reference));
    let short = Trace::new("a", vec![1.0, 2.0], vec![Complex::ZERO]);
    let back = Trace::new("b", vec![2.0, 1.0], vec![Complex::ZERO; 2]);
    let chart = SmithChart::new(50.0).trace(short);
    assert_eq!(chart.draw(), Err(SmithError::Trace { at: 0 }));
    let chart = SmithChart::new(50.0).trace(antenna()).trace(back);
    assert_eq!(chart.draw(), Err(SmithError::Trace { at: 1 }));
}
