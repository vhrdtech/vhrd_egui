//! Constellations with faults that were put in, so that the answer is known.

use ve_chart_kinds::radio::{Complex, Constellation, ConstellationError, Fault, FitError, Scheme};

use super::{Noise, close, near};
use crate::picture::picture;

/// `count` points sent of a scheme, each as often as the others.
fn sent(scheme: &Scheme, count: usize) -> Vec<usize> {
    (0..count).map(|k| k * 7 % scheme.points().len()).collect()
}

fn received(scheme: &Scheme, sent: &[usize], by: impl FnMut(Complex) -> Complex) -> Vec<Complex> {
    sent.iter().map(|k| scheme.points()[*k]).map(by).collect()
}

fn named(reading: &ve_chart_kinds::radio::ConstellationReading) -> Vec<Fault> {
    let faults = reading.faults.as_ref().unwrap();
    faults.named.iter().map(|n| n.fault).collect()
}

/// The peak over the mean power of square constellations: 2.55 dB of 16-QAM and 3.68 dB of 64-QAM.
#[test]
fn schemes_have_a_mean_power_of_one() {
    for (scheme, count, peak) in [
        (Scheme::psk(2), 2, 0.0),
        (Scheme::psk(8), 8, 0.0),
        (Scheme::qam(4), 4, 0.0),
        (Scheme::qam(16), 16, 2.553),
        (Scheme::qam(64), 64, 3.680),
        (Scheme::qam(4096), 4096, 4.709 - 0.142),
    ] {
        let scheme = scheme.unwrap();
        assert_eq!(scheme.points().len(), count);
        near(scheme.power(), 1.0, 1e-12);
        near(10.0 * libm::log10(scheme.peak()), peak, 0.07);
    }
    for none in [0, 1, 3, 12] {
        assert_eq!(Scheme::psk(none), None);
        assert_eq!(Scheme::qam(none), None);
    }
    assert_eq!(Scheme::qam(16384), None);
    assert_eq!(Scheme::new(vec![Complex::ONE; 2]), None, "the same twice");
}

#[test]
fn an_offset_is_its_own_error() {
    let scheme = Scheme::qam(16).unwrap();
    let sent = sent(&scheme, 64);
    let offset = Complex::new(0.06, -0.08);
    let symbols = received(&scheme, &sent, |p| p + offset);
    let input = Constellation::new(symbols.clone(), scheme.clone());
    let (_, reading) = input.draw().unwrap();
    near(reading.evm, 0.1, 1e-12);
    near(reading.level, -20.0, 1e-9);
    assert_eq!(reading.points, sent, "the nearest ones are those sent");
    assert_eq!(reading.wrong, None);
    let faults = reading.faults.as_ref().unwrap();
    close(faults.offset, offset, 1e-12);
    assert_eq!(named(&reading), [Fault::Offset]);
    near(faults.named[0].share, 0.1, 1e-12);
    // in parts of the outermost point it is smaller by the peak, 2.553 dB
    let (_, of_peak) = input.of_peak().draw().unwrap();
    near(of_peak.level, -22.553, 1e-3);
}

#[test]
fn a_rotation_and_a_gain_are_read_back() {
    let scheme = Scheme::psk(4).unwrap();
    let sent = sent(&scheme, 40);
    let turned = received(&scheme, &sent, |p| p * Complex::polar(1.0, 6.0));
    let (_, reading) = Constellation::new(turned, scheme.clone()).draw().unwrap();
    // the chord of 6°
    near(reading.evm, 2.0 * libm::sin(3f64.to_radians()), 1e-12);
    near(reading.faults.as_ref().unwrap().rotation[0], 6.0, 1e-9);
    assert_eq!(named(&reading), [Fault::Rotation]);

    let larger = received(&scheme, &sent, |p| p.times(3.0));
    let input = Constellation::new(larger, scheme).sent(sent);
    let (_, reading) = input.draw().unwrap();
    near(reading.evm, 2.0, 1e-12);
    assert_eq!(named(&reading), [Fault::Gain]);
    let (_, levelled) = input.levelled().draw().unwrap();
    near(levelled.evm, 0.0, 1e-12);
    near(levelled.scaled, 1.0 / 3.0, 1e-12);
    assert_eq!(named(&levelled), []);
}

#[test]
fn unequal_and_skewed_axes_are_read_back() {
    let scheme = Scheme::qam(16).unwrap();
    let sent = sent(&scheme, 160);
    // Q 1 dB up and 3° past the right angle
    let m = Complex::polar(libm::exp10(1.0 / 20.0), 3.0);
    let symbols = received(&scheme, &sent, |p| {
        Complex::new(p.re, 0.0) + Complex::new(0.0, p.im) * m
    });
    let (_, reading) = Constellation::new(symbols, scheme)
        .sent(sent)
        .draw()
        .unwrap();
    let faults = reading.faults.as_ref().unwrap();
    near(faults.imbalance[0], 1.0, 1e-9);
    near(faults.skew[0], 3.0, 1e-9);
    near(faults.gain[0], 1.0, 1e-12);
    near(faults.left, 0.0, 1e-9);
    assert_eq!(named(&reading), [Fault::Imbalance, Fault::Skew]);
}

#[test]
fn faults_under_noise_are_found_with_their_errors() {
    let scheme = Scheme::qam(16).unwrap();
    let sent = sent(&scheme, 800);
    let mut noise = Noise(3);
    let mut spread = |by: f64| Complex::new(noise.next(), noise.next()).times(by);
    let symbols = received(&scheme, &sent, |p| {
        p * Complex::polar(1.05, 4.0) + Complex::new(0.05, 0.02) + spread(0.03)
    });
    let input = Constellation::new(symbols, scheme).sent(sent);
    let (chart, reading) = input.draw().unwrap();
    let faults = reading.faults.as_ref().unwrap();
    for ([value, error], put_in) in [
        (faults.gain, 1.05),
        (faults.rotation, 4.0),
        (faults.imbalance, 0.0),
        (faults.skew, 0.0),
    ] {
        assert!(error > 0.0, "{error}");
        assert!(
            (value - put_in).abs() < 4.0 * error,
            "{value} ± {error}, not {put_in}"
        );
    }
    close(
        faults.offset,
        Complex::new(0.05, 0.02),
        6.0 * faults.offset_error,
    );
    // two parts of 0.03
    near(faults.left, 0.03 * 2f64.sqrt(), 2e-3);
    let mut found = named(&reading);
    found.sort_by_key(|f| *f as u8);
    let want = [Fault::Gain, Fault::Rotation, Fault::Offset, Fault::Noise];
    assert_eq!(found, want);
    picture("radio_constellation", &chart, [640.0, 320.0]);
}

#[test]
fn phase_noise_is_told_from_noise() {
    let scheme = Scheme::psk(8).unwrap();
    let sent = sent(&scheme, 400);
    let mut noise = Noise(5);
    let symbols = received(&scheme, &sent, |p| {
        p * Complex::polar(1.0, 3.0 * noise.next())
    });
    let (_, reading) = Constellation::new(symbols, scheme).draw().unwrap();
    assert_eq!(named(&reading)[0], Fault::PhaseNoise);
    let share = reading.faults.as_ref().unwrap().named[0].share;
    near(share, 3f64.to_radians(), 5e-3);
}

#[test]
fn a_symbol_past_the_border_is_wrong() {
    let scheme = Scheme::psk(8).unwrap();
    let sent = sent(&scheme, 200);
    let mut noise = Noise(11);
    let symbols = received(&scheme, &sent, |p| {
        p + Complex::new(noise.next(), noise.next()).times(0.17)
    });
    let known = Constellation::new(symbols.clone(), scheme.clone()).sent(sent);
    let (chart, reading) = known.draw().unwrap();
    let wrong = reading.wrong.unwrap();
    assert!(wrong > 0);
    // the nearest points make the error look smaller than it is
    let (_, blind) = Constellation::new(symbols, scheme).draw().unwrap();
    assert!(blind.evm < reading.evm);
    picture("radio_constellation_wrong", &chart, [640.0, 320.0]);
}

#[test]
fn faults_need_enough_symbols_that_are_not_on_a_line() {
    let scheme = Scheme::psk(2).unwrap();
    let all = sent(&scheme, 40);
    let symbols = received(&scheme, &all, |p| p);
    let (_, reading) = Constellation::new(symbols.clone(), scheme.clone())
        .draw()
        .unwrap();
    assert_eq!(reading.faults, Err(FitError::OnALine));
    let (_, reading) = Constellation::new(symbols[..15].to_vec(), scheme)
        .draw()
        .unwrap();
    assert_eq!(reading.faults, Err(FitError::TooFew));
}

#[test]
fn symbols_without_sense_are_refused() {
    let scheme = Scheme::psk(4).unwrap();
    let draw = |symbols: Vec<Complex>| Constellation::new(symbols, scheme.clone());
    assert_eq!(draw(vec![]).draw(), Err(ConstellationError::Empty));
    let silent = draw(vec![Complex::ZERO; 3]).levelled().draw();
    assert_eq!(silent, Err(ConstellationError::Empty));
    let bad = vec![Complex::ONE, Complex::new(f64::NAN, 0.0)];
    assert_eq!(draw(bad).draw(), Err(ConstellationError::Symbol { at: 1 }));
    for sent in [vec![0], vec![0, 4]] {
        let refused = draw(vec![Complex::ONE; 2]).sent(sent).draw();
        assert_eq!(refused, Err(ConstellationError::Sent));
    }
}
