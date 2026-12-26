//! Groups and distributions of values.

use ve_chart_kinds::science::{Groups, InputError, NoVerdict, Quantity, Sample};

use super::{Chance, near};
use crate::picture::picture;

/// The speed of light in air as Michelson measured it in 1879, less 299 000 km/s: "Michelso" of NIST's Statistical
/// Reference Datasets, five runs of twenty.
#[rustfmt::skip]
const MICHELSON: [f64; 100] = [
    850.0, 740.0, 900.0, 1070.0, 930.0, 850.0, 950.0, 980.0, 980.0, 880.0,
    1000.0, 980.0, 930.0, 650.0, 760.0, 810.0, 1000.0, 1000.0, 960.0, 960.0,
    960.0, 940.0, 960.0, 940.0, 880.0, 800.0, 850.0, 880.0, 900.0, 840.0,
    830.0, 790.0, 810.0, 880.0, 880.0, 830.0, 800.0, 790.0, 760.0, 800.0,
    880.0, 880.0, 880.0, 860.0, 720.0, 720.0, 620.0, 860.0, 970.0, 950.0,
    880.0, 910.0, 850.0, 870.0, 840.0, 840.0, 850.0, 840.0, 840.0, 840.0,
    890.0, 810.0, 810.0, 820.0, 800.0, 770.0, 760.0, 740.0, 750.0, 760.0,
    910.0, 920.0, 890.0, 860.0, 880.0, 720.0, 840.0, 850.0, 850.0, 780.0,
    890.0, 840.0, 780.0, 810.0, 760.0, 810.0, 790.0, 810.0, 820.0, 850.0,
    870.0, 870.0, 810.0, 740.0, 810.0, 940.0, 950.0, 800.0, 810.0, 870.0,
];

fn speed(values: impl Into<Vec<f64>>) -> Sample {
    Sample::new(Quantity::new(
        "Speed of light over 299 000 km/s",
        "km/s",
        values,
    ))
}

#[test]
fn a_sample_agrees_with_certified_and_known_values() {
    let (chart, read) = speed(MICHELSON).draw().unwrap();
    // certified by NIST
    near("mean", read.mean.value, 852.4, 1e-13);
    near(
        "deviation",
        read.deviation.unwrap(),
        79.010_547_819_051_8,
        1e-13,
    );
    near("error", read.mean.error.unwrap(), 7.901_054_781_905, 1e-12);
    // the test of Anderson and Darling as SciPy computes it, with the factor of Stephens
    let normal = read.normal.unwrap();
    near("A²", normal.measure, 0.464_323_256_436_9, 1e-10);
    assert!((0.05..0.5).contains(&normal.probability), "{normal:?}");
    assert!(!read.is_not_normal());
    picture("science_sample", &chart, [520.0, 480.0]);

    // the quantiles of an exponential distribution are far from normal
    let decay: Vec<f64> = (1..=40)
        .map(|i| -libm::log(1.0 - (f64::from(i) - 0.5) / 40.0))
        .collect();
    let (chart, read) = Sample::new(Quantity::new("Time to failure", "h", decay))
        .draw()
        .unwrap();
    near(
        "A²",
        read.normal.unwrap().measure,
        1.858_428_512_511_4,
        1e-10,
    );
    assert!(read.is_not_normal());
    picture("science_sample_skewed", &chart, [520.0, 480.0]);
}

#[test]
fn normal_samples_are_seldom_called_something_else() {
    let mut chance = Chance(11);
    let mut wrong = 0;
    for _ in 0..1_000 {
        let values: Vec<f64> = (0..20).map(|_| 5.0 + 0.1 * chance.normal()).collect();
        let (_, read) = speed(values).draw().unwrap();
        wrong += u32::from(read.is_not_normal());
    }
    // 5 % of 1000, three standard deviations to each side
    assert!((30..=70).contains(&wrong), "{wrong}");
}

#[test]
fn few_or_equal_values_are_not_judged() {
    let normal = |values: &[f64]| speed(values).draw().unwrap().1.normal;
    assert_eq!(
        normal(&[1.0, 2.0, f64::NAN]),
        Err(NoVerdict::TooFew { have: 2 })
    );
    assert_eq!(normal(&[3.0; 9]), Err(NoVerdict::Alike));
    let none = speed([f64::NAN]).draw();
    assert_eq!(none.unwrap_err(), InputError::Empty { what: "values" });
    for (name, values) in [
        ("few", &[1.0, 2.0, 4.0][..]),
        ("alike", &[3.0; 9]),
        ("one", &[0.0]),
    ] {
        let chart = speed(values).draw().unwrap().0;
        picture(&format!("science_sample_{name}"), &chart, [520.0, 480.0]);
    }
}

#[test]
fn boxes_hold_the_middle_half() {
    let (_, read) = Groups::new("x", "")
        .group("ten", (1..=10).map(f64::from).collect::<Vec<_>>())
        .group("far", [1.0, 2.0, 3.0, 4.0, 100.0, f64::NAN])
        .draw()
        .unwrap();
    // quantile(1:10) of R
    let ten = read.groups[0].five.unwrap();
    let five = [
        ten.low,
        ten.quarter,
        ten.median,
        ten.three_quarters,
        ten.high,
    ];
    assert_eq!(five, [1.0, 3.25, 5.5, 7.75, 10.0]);
    let far = &read.groups[1];
    let five = far.five.unwrap();
    assert_eq!((five.high, five.outside), (4.0, 1));
    assert_eq!((far.count, far.missing), (5, 1));
    // 2.776 standard errors of four degrees of freedom
    near(
        "within",
        far.mean_within().unwrap(),
        2.776_445 * far.mean.unwrap().error.unwrap(),
        1e-6,
    );

    let mut groups = Groups::new("Speed of light over 299 000 km/s", "km/s");
    for (n, run) in MICHELSON.chunks(20).enumerate() {
        groups = groups.group(format!("Run {}", n + 1), run);
    }
    let groups = groups.group("Check", [852.0, 848.0, 861.0]);
    let (chart, read) = groups.draw().unwrap();
    assert!(read.groups[5].five.is_none());
    picture("science_groups", &chart, [680.0, 420.0]);
    assert!(Groups::new("x", "").draw().is_err());
}
