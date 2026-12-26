//! A spectrum against a mask.

use ve_chart_kinds::radio::{Level, MaskError, SpectralMask, Verdict};

use super::{Noise, near};
use crate::picture::picture;

/// The transmit mask of IEEE 802.11 for OFDM in 20 MHz: 0 dBr up to 9 MHz, −20 at 11, −28 at 20, −40 from 30 on.
fn wlan() -> Vec<[f64; 2]> {
    vec![
        [0.0, 0.0],
        [9e6, 0.0],
        [11e6, -20.0],
        [20e6, -28.0],
        [30e6, -40.0],
        [40e6, -40.0],
    ]
}

/// A signal 17 MHz wide at 2.437 GHz with shoulders `shoulder` dB under it, falling to −60 dB.
fn spectrum(shoulder: f64) -> (Vec<f64>, Vec<f64>) {
    let mut noise = Noise(9);
    let rows = (0..801).map(|k| {
        let away = -40e6 + 1e5 * f64::from(k);
        let megahertz = away.abs() / 1e6;
        let level = if megahertz <= 8.5 {
            -10.0
        } else {
            (-10.0 - shoulder - (megahertz - 8.5) * 1.2).max(-70.0)
        };
        (2.437e9 + away, level + 0.3 * noise.next())
    });
    rows.unzip()
}

fn against(shoulder: f64) -> SpectralMask {
    let (frequency, level) = spectrum(shoulder);
    SpectralMask::new(frequency, level, "dBm", wlan())
        .mirrored()
        .about(2.437e9)
        .from_level(Level::Of(-10.0))
}

#[test]
fn a_clean_signal_passes() {
    let (frequency, level) = spectrum(30.0);
    let mask = SpectralMask::new(frequency, level, "dBm", wlan());
    let mask = mask.mirrored().about(2.437e9).from_level(Level::Highest);
    let (chart, reading) = mask.draw().unwrap();
    assert_eq!(reading.verdict, Verdict::Passes);
    // at 11 MHz the level is 30 + 2.5·1.2 = 33 dB down and the mask 20 dB, give or take the noise
    near(reading.worst.margin, 13.0, 1.7);
    near((reading.worst.frequency - 2.437e9).abs(), 11e6, 1e6);
    assert_eq!(reading.over, []);
    picture("radio_mask_passes", &chart, [480.0, 300.0]);
}

#[test]
fn shoulders_over_the_mask_are_marked() {
    let mask = against(15.0);
    let (chart, reading) = mask.draw().unwrap();
    assert_eq!(reading.verdict, Verdict::Fails);
    // at 11 MHz the level is 15 + 2.5·1.2 = 18 dB down and the mask 20 dB, give or take the noise
    near(reading.worst.margin, -2.0, 1.2);
    let worst = reading.over.iter().map(|o| o.worst.margin);
    assert_eq!(worst.fold(f64::MAX, f64::min), reading.worst.margin);
    picture("radio_mask_fails", &chart, [480.0, 300.0]);
}

/// Straight lines, so that every crossing is known.
#[test]
fn a_crossing_between_two_points_is_found() {
    let limit = vec![[0.0, 0.0], [10.0, 0.0]];
    let mask = SpectralMask::new(
        vec![0.0, 4.0, 8.0, 10.0],
        vec![-2.0, 2.0, -2.0, -2.0],
        "dB",
        limit,
    );
    let (_, reading) = mask.draw().unwrap();
    assert_eq!(reading.over.len(), 1);
    let part = reading.over[0];
    assert_eq!(part.span, [2.0, 6.0]);
    assert_eq!((part.worst.frequency, part.worst.margin), (4.0, -2.0));
}

/// The mask dips between two points of the spectrum: neither of them is over it.
#[test]
fn a_corner_of_the_mask_between_two_points_counts() {
    let limit = vec![[0.0, 10.0], [5.0, -3.0], [10.0, 10.0]];
    let mask = SpectralMask::new(vec![0.0, 10.0], vec![0.0, 0.0], "dB", limit);
    let (_, reading) = mask.draw().unwrap();
    assert_eq!(reading.verdict, Verdict::Fails);
    assert_eq!((reading.worst.frequency, reading.worst.margin), (5.0, -3.0));
    near(reading.over[0].span[0], 5.0 * 10.0 / 13.0, 1e-12);
    near(reading.over[0].span[1], 5.0 + 5.0 * 3.0 / 13.0, 1e-12);
}

#[test]
fn a_step_takes_the_lower_limit_at_its_place() {
    let limit = vec![[0.0, 5.0], [5.0, 5.0], [5.0, -5.0], [10.0, -5.0]];
    let level = vec![0.0, 0.0, -10.0, -10.0];
    let mask = SpectralMask::new(vec![0.0, 5.0, 6.0, 10.0], level, "dB", limit);
    let (_, reading) = mask.draw().unwrap();
    assert_eq!((reading.worst.frequency, reading.worst.margin), (5.0, -5.0));
    assert_eq!(reading.over[0].span, [5.0, 5.5]);
}

#[test]
fn what_was_not_measured_does_not_pass() {
    let limit = vec![[0.0, 0.0], [10.0, 0.0]];
    let draw = |frequency: Vec<f64>, level: Vec<f64>| {
        SpectralMask::new(frequency, level, "dB", limit.clone()).draw()
    };
    let (_, short) = draw(vec![0.0, 5.0], vec![-1.0, -2.0]).unwrap();
    assert_eq!(short.verdict, Verdict::NotAllMeasured);
    assert_eq!(short.worst.margin, 1.0);
    let (_, hole) = draw(vec![0.0, 5.0, 6.0, 10.0], vec![-1.0, f64::NAN, -2.0, -2.0]).unwrap();
    assert_eq!(hole.verdict, Verdict::NotAllMeasured);
    let (_, over) = draw(vec![0.0, 5.0], vec![-1.0, 2.0]).unwrap();
    assert_eq!(over.verdict, Verdict::Fails);
    assert_eq!(draw(vec![20.0, 30.0], vec![0.0; 2]), Err(MaskError::Apart));
    assert_eq!(draw(vec![5.0, 5.0], vec![0.0; 2]), Err(MaskError::Spectrum));
    assert_eq!(draw(vec![5.0], vec![0.0]), Err(MaskError::Spectrum));
}

#[test]
fn a_mask_without_sense_is_refused() {
    for mask in [
        vec![],
        vec![[0.0, 0.0]],
        vec![[1.0, 0.0], [0.0, 0.0]],
        vec![[0.0, 0.0], [1.0, f64::NAN]],
        vec![[1.0, 0.0], [1.0, 5.0]],
    ] {
        let refused = SpectralMask::new(vec![0.0, 1.0], vec![0.0; 2], "dB", mask).draw();
        assert_eq!(refused, Err(MaskError::Mask));
    }
}
