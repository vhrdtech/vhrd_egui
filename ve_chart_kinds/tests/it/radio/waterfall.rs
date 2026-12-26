//! A waterfall under its spectrum.

use ve_chart_kinds::radio::{Waterfall, WaterfallError};

use super::{Noise, near};
use crate::picture::picture;

const COLUMNS: usize = 200;
const ROWS: usize = 120;

/// 2 MHz about 868 MHz over 1.2 s: noise at −100 dBm, a carrier at 867.5 MHz and two bursts at 868.5 MHz; rows 60 to 69
/// are not recorded.
fn band() -> Waterfall {
    let mut noise = Noise(4);
    let mut levels = Vec::with_capacity(COLUMNS * ROWS);
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let floor = -100.0 + 1.5 * noise.next();
            let is_burst = (20..35).contains(&row) || (90..96).contains(&row);
            levels.push(if (60..70).contains(&row) {
                f64::NAN
            } else if column == 50 {
                -60.0
            } else if is_burst && (145..=155).contains(&column) {
                floor + 30.0
            } else {
                floor
            });
        }
    }
    Waterfall::new([867e6, 10e3], [0.0, 10e-3], COLUMNS, levels, "dBm")
}

#[test]
fn senders_are_where_they_were_put() {
    let (chart, reading) = band().row(25).draw().unwrap();
    assert_eq!(reading.strongest.column, 50);
    near(reading.strongest.frequency, 867.5e6, 1e-3);
    assert_eq!(reading.strongest.level, -60.0);
    near(reading.middle, -100.0, 0.2);
    assert_eq!(reading.missing, 10);
    near(reading.mean[50], -60.0, 1e-9);
    // 21 of 110 rows at −70 dBm, in power
    near(
        reading.mean[150],
        -70.0 + 10.0 * libm::log10(21.0 / 110.0),
        1.0,
    );
    assert!(reading.highest[150] > -70.0);
    picture("radio_waterfall", &chart, [600.0, 520.0]);
}

#[test]
fn what_does_not_fit_is_refused() {
    let of =
        |columns, levels: Vec<f64>| Waterfall::new([1e6, 1e3], [0.0, 1.0], columns, levels, "dB");
    let refused = |w: Waterfall| w.draw().unwrap_err();
    assert_eq!(refused(of(2, vec![])), WaterfallError::Empty);
    assert_eq!(refused(of(2, vec![f64::NAN; 4])), WaterfallError::Empty);
    assert_eq!(refused(of(2, vec![0.0; 3])), WaterfallError::Rows);
    assert_eq!(refused(of(0, vec![0.0; 3])), WaterfallError::Rows);
    assert_eq!(refused(of(2, vec![0.0; 4]).row(2)), WaterfallError::Row(2));
    assert_eq!(
        refused(of(2, vec![0.0; 4]).colours(1.0, 1.0)),
        WaterfallError::Colours
    );
    let mut still = of(2, vec![0.0; 4]);
    still.time[1] = 0.0;
    assert_eq!(refused(still), WaterfallError::Axis);
    // one level everywhere still has a chart
    assert!(of(2, vec![0.0; 4]).draw().is_ok());
}
