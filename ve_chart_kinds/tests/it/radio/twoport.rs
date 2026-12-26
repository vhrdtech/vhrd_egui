//! Circles, gains and noise against worked examples that others published.

use ve_chart_kinds::radio::Complex;
use ve_chart_kinds::radio::twoport::{
    CircleError, End, MaxGain, Noise, TwoPort, Unstable, swr, swr_circle,
};

use super::{close, near};

fn at(magnitude: f64, degrees: f64) -> Complex {
    Complex::polar(magnitude, degrees)
}

fn decibels(ratio: f64) -> f64 {
    10.0 * libm::log10(ratio)
}

/// 2N3570 at 750 MHz: W. H. Froehner, "Quick amplifier design with scattering parameters", Electronics, 16 Oct 1967,
/// reprinted in HP Application Note 95.
pub fn froehner_750() -> TwoPort {
    TwoPort::new(
        at(0.277, -59.0),
        at(0.078, 93.0),
        at(1.920, 64.0),
        at(0.848, -31.0),
    )
}

/// The same transistor at 500 MHz, from the same article.
pub fn froehner_500() -> TwoPort {
    TwoPort::new(
        at(0.385, -55.0),
        at(0.045, 90.0),
        at(2.700, 78.0),
        at(0.890, -26.5),
    )
}

/// A GaAs FET at 4 GHz with its noise: PIERS Proceedings, Prague 2007, pages 10 to 12.
pub fn piers() -> (TwoPort, Noise) {
    let network = TwoPort::new(
        at(0.6, -60.0),
        at(0.05, 26.0),
        at(1.9, 81.0),
        at(0.5, -60.0),
    );
    (network, Noise::new(1.6, at(0.62, 100.0), 20.0, 50.0))
}

/// BFU730F at 400 MHz with its noise: "Modern Antennas and Microwave Circuits", arXiv 1911.08484.
fn course() -> (TwoPort, Noise) {
    let network = TwoPort::new(
        at(0.87, -28.0),
        at(0.01, 76.0),
        at(26.73, 159.0),
        at(0.96, -16.0),
    );
    let optimum = Complex::new(0.334, 0.023);
    (network, Noise::new(0.57, optimum, 6.0, 50.0))
}

/// A FET at 30 GHz from the test data of scikit-rf (BSD licence), which compares it with ADS and Microwave Office.
fn scikit() -> TwoPort {
    TwoPort::new(
        Complex::new(-0.157_293_557_075_837_25, -0.687_618_729_878_707_3),
        Complex::new(0.194_701_261_323_174_14, 0.064_297_338_833_840_8),
        Complex::new(0.057_190_448_408_817_346, 1.152_757_517_417_779_5),
        Complex::new(0.129_160_757_368_165_5, -0.479_906_682_610_223),
    )
}

#[test]
fn a_stable_transistor_is_matched_as_printed() {
    let t = froehner_750();
    close(t.determinant(), at(0.324, -64.8), 1e-3);
    assert!(t.is_stable());
    near(t.k(), 1.033, 2e-3);
    let Some(MaxGain::Available(gain)) = t.max_gain() else {
        panic!("it is stable");
    };
    near(decibels(gain), 12.807, 0.03);
    let [source, load] = t.matched().unwrap();
    close(source, at(0.730, 135.4), 4e-3);
    close(load, at(0.951, 33.8), 2e-3);
    // each end sees the other's reflection, turned about
    close(t.input(load), source.conj(), 1e-9);
    close(t.output(source), load.conj(), 1e-9);
    near(t.gain(End::Load, load).unwrap(), gain, 1e-9 * gain);
}

#[test]
fn the_10_db_gain_circle_is_as_printed() {
    let t = froehner_750();
    let circle = t.gain_circle(End::Load, 10.0).unwrap();
    close(circle.center, at(0.781, 33.851), 1e-3);
    // The article prints a radius of 0.136, yet picks a load of 0.567 on the circle: that takes 0.781 − 0.567.
    near(circle.radius, 0.781 - 0.567, 1e-3);
    close(t.input(at(0.567, 33.851)).conj(), at(0.276, 93.329), 2e-3);
}

#[test]
fn an_unstable_transistor_has_the_printed_circles() {
    let t = froehner_500();
    close(t.determinant(), at(0.402, -65.040), 1e-3);
    assert!(!t.is_stable());
    near(t.k(), 0.909, 2e-3);
    assert_eq!(t.matched(), None);

    let (load, side) = t.stability_circle(End::Load).unwrap();
    close(load.center, at(1.178, 29.881), 1e-3);
    near(load.radius, 0.193, 1e-3);
    assert_eq!(side, Unstable::Inside);

    // a difference of two near numbers, so three digits of the input leave two of the circle
    let (source, side) = t.stability_circle(End::Source).unwrap();
    near(source.center.abs() / 8.372, 1.0, 0.01);
    near(source.center.conj().degrees(), 57.605 - 180.0 + 180.0, 0.5);
    near(source.radius / 9.271, 1.0, 0.01);
    assert_eq!(side, Unstable::Outside);

    let gain = t.gain_circle(End::Load, 12.0).unwrap();
    close(gain.center, at(0.681, 29.881), 1e-3);
    near(gain.radius, 0.324, 1e-3);
    close(t.input(at(0.357, 29.881)).conj(), at(0.373, 64.457), 2e-3);
}

/// Points on the circles that scikit-rf keeps for its own tests, as magnitude and degrees.
#[test]
fn the_circles_pass_through_the_points_of_scikit_rf() {
    let t = scikit();
    let on = |circle: ve_chart_kinds::radio::twoport::GammaCircle, points: [[f64; 2]; 5]| {
        for [size, degrees] in points {
            near(
                (at(size, degrees) - circle.center).abs(),
                circle.radius,
                2e-6,
            );
        }
    };
    on(
        t.stability_circle(End::Load).unwrap().0,
        [
            [3.3509537, 64.2359635],
            [5.1390515, 90.9377261],
            [5.0374165, 120.7676153],
            [3.0911780, 146.4744060],
            [0.9012523, 95.3545820],
        ],
    );
    on(
        t.stability_circle(End::Source).unwrap().0,
        [
            [1.4536933, 89.9335907],
            [2.1341138, 102.3580487],
            [2.1989669, 123.0264970],
            [1.6024712, 138.4092123],
            [0.9410008, 119.0373990],
        ],
    );
    on(
        t.matching_circle(End::Load, 1.0).unwrap(),
        [
            [0.548824847, 57.1113479],
            [0.651076229, 74.1521326],
            [0.563374788, 91.7004903],
            [0.358989362, 92.6692135],
            [0.344778283, 58.9564505],
        ],
    );
    on(
        t.matching_circle(End::Source, 1.0).unwrap(),
        [
            [0.588458125, 64.7555659],
            [0.886761335, 90.4250001],
            [0.862371917, 119.396231],
            [0.526552069, 143.503603],
            [0.177901422, 92.1189045],
        ],
    );
    let Some(MaxGain::Stable(gain)) = t.max_gain() else {
        panic!("it can swing");
    };
    near(decibels(gain), 7.504_263_30, 1e-7);
}

#[test]
fn the_factors_of_a_course_agree() {
    let (t, _) = course();
    near(t.k(), 0.039, 2e-3);
    near(t.determinant().abs(), 0.836, 2e-3);
    // two digits of |S11| leave 4 % of 1 − |S11|²
    near(t.mu(), 0.38, 0.015);
    let printed = [
        (End::Source, 0.0, 0.495, 28.0, 0.495),
        (End::Source, 2.0, 0.627, 28.0, 0.356),
        (End::Source, 4.0, 0.753, 28.0, 0.215),
        (End::Load, 0.0, 0.5, 16.0, 0.5),
        (End::Load, 4.0, 0.73, 16.0, 0.27),
        (End::Load, 8.0, 0.89, 16.0, 0.1),
    ];
    for (end, level, size, degrees, radius) in printed {
        let circle = t.matching_circle(end, level).unwrap();
        close(circle.center, at(size, degrees), 6e-3);
        near(circle.radius, radius, 6e-3);
    }
    let above = t.matching_circle(End::Source, 7.0);
    assert!(matches!(above, Err(CircleError::AboveMaximum(most)) if (most - 6.1).abs() < 0.05));
}

#[test]
fn noise_circles_agree() {
    // the paper goes on with 1.58 for 2 dB and 1.445 for 1.6 dB
    let (_, noise) = piers();
    let rounded = Noise::new(decibels(1.445), noise.optimum, 20.0, 50.0);
    let circle = rounded.circle(decibels(1.58)).unwrap();
    close(circle.center, Complex::new(-0.097996, 0.55576), 1e-5);
    near(circle.radius, 0.2416, 1e-5);

    let (_, noise) = course();
    let circle = noise.circle(1.0).unwrap();
    close(circle.center, Complex::new(0.2315, 0.016), 2e-3);
    near(circle.radius, 0.53, 5e-3);

    // scikit-rf: a matched optimum
    for (least, level, radius) in [(0.5, 1.0, 0.477_478_41), (1.0, 2.0, 0.642_528_84)] {
        let noise = Noise::new(least, Complex::ZERO, 0.1159 * 50.0, 50.0);
        let circle = noise.circle(level).unwrap();
        close(circle.center, Complex::ZERO, 1e-12);
        near(circle.radius, radius, 1e-7);
    }
}

/// Every point of a circle has what the circle promises, computed another way.
#[test]
fn each_point_of_a_circle_has_its_level() {
    let around = |c: ve_chart_kinds::radio::twoport::GammaCircle| {
        (0..36).map(move |k| c.center + at(c.radius, 10.0 * f64::from(k)))
    };
    let (t, noise) = piers();
    for gamma in around(noise.circle(2.0).unwrap()) {
        near(noise.figure(gamma).unwrap(), 2.0, 1e-9);
    }
    let t750 = froehner_750();
    for (network, level) in [(t, 7.0), (t750, 10.0)] {
        for end in [End::Source, End::Load] {
            for gamma in around(network.gain_circle(end, level).unwrap()) {
                near(decibels(network.gain(end, gamma).unwrap()), level, 1e-6);
            }
        }
    }
    // at the edge of stability the far port reflects all of it
    for end in [End::Source, End::Load] {
        for gamma in around(froehner_500().stability_circle(end).unwrap().0) {
            let far = match end {
                End::Source => froehner_500().output(gamma),
                End::Load => froehner_500().input(gamma),
            };
            near(far.abs(), 1.0, 1e-9);
        }
    }
}

#[test]
fn mu_is_the_way_to_the_nearest_unstable_load() {
    for t in [froehner_500(), scikit(), piers().0, course().0] {
        let circle = t.stability_circle(End::Load).unwrap().0;
        near(
            (circle.center.abs() - circle.radius).abs(),
            t.mu().abs(),
            1e-9,
        );
        assert_eq!(t.is_stable(), t.mu() > 1.0);
    }
}

#[test]
fn a_noise_optimum_moves_with_its_reference() {
    let (_, noise) = piers();
    let other = noise.referred_to(75.0);
    close(other.referred_to(50.0).optimum, noise.optimum, 1e-12);
    // the same source in both scales
    let source = |r: f64| (Complex::new(30.0 - r, 12.0)) / Complex::new(30.0 + r, 12.0);
    near(
        noise.figure(source(50.0)).unwrap(),
        other.figure(source(75.0)).unwrap(),
        1e-9,
    );
}

#[test]
fn a_standing_wave_ratio_and_its_circle_agree() {
    near(swr_circle(2.0).unwrap().radius, 1.0 / 3.0, 1e-15);
    near(swr(at(1.0 / 3.0, 77.0)).unwrap(), 2.0, 1e-12);
    assert_eq!(swr(Complex::ONE), None);
    for bad in [0.5, f64::NAN, f64::INFINITY] {
        assert_eq!(swr_circle(bad), Err(CircleError::Value));
    }
}

#[test]
fn what_cannot_be_says_why() {
    let t = froehner_750();
    let above = t.gain_circle(End::Load, 13.0);
    assert!(matches!(above, Err(CircleError::AboveMaximum(most)) if (most - 12.8).abs() < 0.05));
    let one_way = TwoPort::new(t.s11, Complex::ZERO, t.s21, t.s22);
    assert_eq!(
        one_way.stability_circle(End::Load),
        Err(CircleError::NotCoupled)
    );
    assert_eq!(one_way.k(), f64::INFINITY);
    let gain = one_way.max_gain();
    let alone = t.s21.square() / (1.0 - t.s11.square()) / (1.0 - t.s22.square());
    assert!(matches!(gain, Some(MaxGain::Available(g)) if (g / alone - 1.0).abs() < 1e-9));
    let active = TwoPort::new(at(1.2, 0.0), t.s12, t.s21, t.s22);
    assert_eq!(
        active.matching_circle(End::Source, 1.0),
        Err(CircleError::Reflects)
    );
    let (_, noise) = piers();
    assert_eq!(noise.circle(1.5), Err(CircleError::BelowMinimum(1.6)));
    let silent = Noise::new(1.6, noise.optimum, 0.0, 50.0);
    assert_eq!(silent.circle(2.0), Err(CircleError::Value));
}
