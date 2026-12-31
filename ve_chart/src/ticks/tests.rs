use super::*;
use crate::scale::{Distribution, Span};
use crate::text::PlainFont;

fn ticks(scale: Scale, (lo, hi): (f64, f64), unit: &str, length: f64) -> Ticks {
    let axis = Placed::new(scale, Span::new(lo, hi).unwrap(), [0.0, length]).unwrap();
    Ticks::of(
        &axis,
        &Unit::new(unit),
        &room(&Words::default(), Along::Across, length),
    )
}

fn room(words: &Words, along: Along, length: f64) -> Room<'_> {
    Room {
        along,
        size: 12.0,
        within: [-60.0, length as f32 + 60.0],
        fine: true,
        measure: &PlainFont,
        words,
    }
}

fn numbers(ticks: &Ticks) -> Vec<&str> {
    ticks
        .list()
        .iter()
        .filter_map(|t| ticks.number(t))
        .collect()
}

fn groups(ticks: &Ticks) -> Vec<&str> {
    ticks.groups().iter().map(|g| ticks.group(g)).collect()
}

fn fine(ticks: &Ticks) -> Vec<f64> {
    ticks
        .list()
        .iter()
        .filter(|t| t.weight == Weight::Fine)
        .map(|t| t.value)
        .collect()
}

#[test]
fn a_linear_axis_has_round_numbers_in_one_prefix() {
    let t = ticks(Scale::Linear, (0.0, 1e6), "Hz", 400.0);
    assert_eq!(numbers(&t), ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]);
    assert_eq!(t.unit(), "MHz");
    assert_eq!(t.list()[0].weight, Weight::Zero);
    assert!(fine(&t).contains(&50e3));
}

#[test]
fn a_narrow_range_never_repeats_a_number() {
    // the fault of the mock-up: 2.41, 2.41, 2.42
    let t = ticks(Scale::Linear, (2.412, 2.418), "V", 400.0);
    assert_eq!(
        numbers(&t),
        [
            "2.412", "2.413", "2.414", "2.415", "2.416", "2.417", "2.418"
        ]
    );
}

#[test]
fn a_log_axis_has_the_lines_of_each_decade() {
    let t = ticks(Scale::Log, (100.0, 1e6), "Hz", 400.0);
    assert_eq!(
        numbers(&t),
        ["100 Hz", "1 kHz", "10 kHz", "100 kHz", "1 MHz"]
    );
    assert!(fine(&t).contains(&3e3), "where 3 kHz is: {:?}", fine(&t));
}

#[test]
fn a_log_axis_inside_a_decade_has_numbers() {
    let t = ticks(Scale::Log, (2.0, 8.0), "V", 400.0);
    assert_eq!(numbers(&t), ["2 V", "5 V"]);
    let t = ticks(Scale::Log, (2.1, 2.9), "V", 400.0);
    assert!(numbers(&t).len() >= 2, "{:?}", numbers(&t));
}

#[test]
fn many_decades_are_counted_in_steps() {
    let t = ticks(Scale::Log, (1e-12, 1e12), "", 400.0);
    assert_eq!(numbers(&t)[0], "10⁻¹⁰");
    let every: Vec<f64> = t
        .list()
        .iter()
        .filter(|t| t.weight == Weight::Main)
        .map(|t| t.value)
        .collect();
    assert_eq!(every, [1e-10, 1e-5, 1.0, 1e5, 1e10]);
}

#[test]
fn decibels_and_degrees_have_steps_of_their_own() {
    let t = ticks(
        Scale::Decibel(DecibelOf::Amplitude),
        (1e-4, 10.0),
        "",
        400.0,
    );
    assert_eq!(numbers(&t), ["−80", "−60", "−40", "−20", "0", "20"]);
    assert_eq!(t.unit(), "dB");
    assert_eq!(
        t.list()
            .iter()
            .find(|t| t.weight == Weight::Main)
            .unwrap()
            .value,
        1e-4
    );
    let t = ticks(
        Scale::Angle(AngleUnit::Radians),
        (-std::f64::consts::PI, std::f64::consts::PI),
        "",
        400.0,
    );
    assert_eq!(numbers(&t), ["−180", "−90", "0", "90", "180"]);
    assert_eq!(t.unit(), "°");
}

#[test]
fn durations_and_moments_are_those_of_a_clock() {
    let start = Scale::Time(TimeOrigin::Start);
    let t = ticks(start, (0.0, 2e-3), "", 400.0);
    assert_eq!(t.unit(), "ms");
    let t = ticks(start, (0.0, 1_200.0), "", 400.0);
    assert_eq!(numbers(&t), ["0:00", "5:00", "10:00", "15:00", "20:00"]);
    // 26 Dec 2026, 10:00 UTC
    let day = Scale::Time(TimeOrigin::Calendar {
        epoch: 1_798_279_200,
    });
    let t = ticks(day, (0.0, 4.0 * 3_600.0), "", 500.0);
    assert_eq!(numbers(&t), ["10:00", "11:00", "12:00", "13:00", "14:00"]);
    assert_eq!((t.unit(), groups(&t)), ("UTC", vec!["26 Dec 2026"]));
    let t = ticks(day, (0.0, 3.0 * 86_400.0), "", 600.0);
    assert_eq!(
        numbers(&t)[..2],
        ["12:00", "00:00"],
        "the day has its own row"
    );
    assert_eq!(
        groups(&t)[..3],
        ["26 Dec 2026", "27 Dec 2026", "28 Dec 2026"]
    );
    let t = ticks(day, (0.0, 400.0 * 86_400.0), "", 500.0);
    assert_eq!((numbers(&t)[0], groups(&t)), ("Jan", vec!["2027"]));
    let t = ticks(day, (0.0, 0.05), "", 500.0);
    assert_eq!(
        (numbers(&t)[1], groups(&t)),
        (":00.01", vec!["26 Dec 2026 10:00"])
    );
    let up = Placed::new(day, Span::new(0.0, 3.0 * 86_400.0).unwrap(), [0.0, 400.0]).unwrap();
    let t = Ticks::of(
        &up,
        &Unit::none(),
        &room(&Words::default(), Along::Up, 400.0),
    );
    assert_eq!(
        (numbers(&t)[0], groups(&t)),
        ("26 Dec 12:00", vec![]),
        "up there is one row"
    );
}

#[test]
fn uneven_scales_have_round_numbers_with_room() {
    let t = ticks(Scale::SquareRoot, (0.0, 1_000.0), "counts", 400.0);
    assert_eq!(numbers(&t)[0], "0");
    assert!(numbers(&t).contains(&"1\u{2009}000"), "{:?}", numbers(&t));
    let t = ticks(Scale::Reciprocal, (250.0, 900.0), "K", 400.0);
    assert!(numbers(&t).contains(&"300"), "{:?}", numbers(&t));
    let t = ticks(
        Scale::Probability(Distribution::Normal),
        (0.001, 0.999),
        "",
        500.0,
    );
    assert_eq!(numbers(&t), ["1", "10", "50", "90", "99"]);
    assert_eq!(t.unit(), "%");
    let t = ticks(
        Scale::Probability(Distribution::Normal),
        (0.50, 0.505),
        "",
        400.0,
    );
    assert!(numbers(&t).len() >= 2);
}

#[test]
fn a_second_axis_has_round_numbers_of_its_own() {
    let words = Words::default();
    let nm = Placed::new(
        Scale::Linear,
        Span::new(400.0, 800.0).unwrap(),
        [0.0, 500.0],
    )
    .unwrap();
    let line = Line::second(&nm, Relation::PHOTON_ENERGY).unwrap();
    let mut t = Ticks::default();
    t.update(&line, &Unit::new("eV"), &room(&words, Along::Across, 500.0));
    assert!(numbers(&t).contains(&"2.0"), "{:?}", numbers(&t));
    let two = t.list().iter().find(|t| t.value == 2.0).unwrap();
    assert!((nm.value(f64::from(two.at)) - 619.92).abs() < 0.01);
    let through_zero =
        Placed::new(Scale::Linear, Span::new(-300.0, 0.0).unwrap(), [0.0, 500.0]).unwrap();
    assert!(
        Line::second(&through_zero, Relation::PER_KELVIN).is_none(),
        "0 K is on it"
    );
}

#[test]
fn every_scale_has_two_numbers_and_no_overlap_at_any_length() {
    let words = Words::default();
    let cases = [
        (Scale::Linear, (-3.7, 1_234.5)),
        (Scale::Linear, (1e9, 1e9 + 1.0)),
        (Scale::Log, (0.3, 7e4)),
        (Scale::Log, (4.2, 5.1)),
        (Scale::Decibel(DecibelOf::Power), (1e-9, 2.0)),
        (Scale::Angle(AngleUnit::Degrees), (-200.0, 13.0)),
        (Scale::Time(TimeOrigin::Start), (3.0, 90_000.0)),
        (
            Scale::Time(TimeOrigin::Calendar {
                epoch: 1_798_279_200,
            }),
            (0.0, 1e8),
        ),
        (Scale::SquareRoot, (12.0, 7_000.0)),
        (Scale::Reciprocal, (270.0, 420.0)),
        (Scale::Probability(Distribution::Weibull), (0.01, 0.99)),
    ];
    for (scale, (lo, hi)) in cases {
        for length in [160.0, 233.0, 400.0, 1_000.0, 3_000.0] {
            for along in [Along::Across, Along::Up] {
                let axis = Placed::new(scale, Span::new(lo, hi).unwrap(), [length, 0.0]).unwrap();
                let room = room(&words, along, length);
                let t = Ticks::of(&axis, &Unit::none(), &room);
                assert!(
                    numbers(&t).len() >= 2,
                    "{scale:?} {along:?} {length}: {:?}",
                    numbers(&t)
                );
                assert!(
                    t.is_clear(&room),
                    "{scale:?} {along:?} {length}: {:?}",
                    numbers(&t)
                );
            }
        }
    }
}

#[test]
fn an_axis_of_counts_has_ticks_at_whole_values_only() {
    let scales = [Scale::Linear, Scale::Log, Scale::SquareRoot];
    for scale in scales {
        for (lo, hi) in [(1.0, 3.0), (1.0, 2.0), (0.5, 4.2), (2.0, 90.0), (3.0, 4e4)] {
            let axis = crate::Axis::new("Edges", "").scale(scale).whole();
            let placed = Placed::new(scale, Span::new(lo, hi).unwrap(), [0.0, 400.0]).unwrap();
            let mut ticks = Ticks::default();
            ticks.update(
                &Line::named(&placed, &axis),
                &axis.unit,
                &room(&Words::default(), Along::Across, 400.0),
            );
            let of = format!("{scale:?} from {lo} to {hi}: {:?}", numbers(&ticks));
            assert!(ticks.list().iter().all(|t| t.value.fract() == 0.0), "{of}");
            assert!(numbers(&ticks).len() >= 2, "{of}");
            if hi <= 3.0 {
                let whole = (lo as u32..=hi as u32).map(|n| n.to_string());
                assert_eq!(numbers(&ticks), whole.collect::<Vec<_>>(), "{of}");
            }
        }
    }
}
