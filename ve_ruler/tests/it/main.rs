//! A ruler as a timeline lays it out: levels, ticks, labels and the tag.

use ve_ruler::comb::{Lengths, Run, Steps, Tick, comb};
use ve_ruler::date::{civil_from_days, days_from_civil};
use ve_ruler::fit::{LABEL_FADE_PX, label_alpha};
use ve_ruler::labels::{
    Label, LabelSpec, Labelled, Room, Slots, WallSpec, label_level, place, place_edge,
};
use ve_ruler::ladder::{chain, ladder, levels, nests, tick_len};
use ve_ruler::tag::{beside, digits, last_place, past_lead, shape, wrap};
use ve_ruler::text::{WallShape, fmt_wall, fmt_wall_exact};
use ve_ruler::{Grid, Instant, LabelFit, Orientation, Rung};

const ZERO: Instant = Instant { sec: 0, sub: 0 };
/// 18 Nov 2026 12:03:14 UTC in seconds since the Unix epoch.
const BASE: i128 = 1_795_003_394;
const DAY: f64 = 86_400.0;

fn ns() -> Grid {
    Grid::of_rate(1_000_000_000, 1).expect("grid")
}

/// A width like the tick font's: 6.5 points a character, 7 bold.
fn width(text: &str, bold: bool) -> f64 {
    text.chars().count() as f64 * if bold { 7.0 } else { 6.5 }
}

/// A window of `span` seconds from `lo` over `len` points.
fn run(g: &Grid, lo: Instant, span: f64, len: f64) -> Run {
    let hi = g.offset(lo, ve_ruler::FloatSecs::of(span), false);
    Run {
        lo,
        hi,
        base: lo,
        base_along: 0.0,
        px_per_s: len / span,
        fade: 1.0,
    }
}

struct Ruler {
    ticks: Vec<Tick>,
    labels: Vec<Label>,
    labelled: Labelled,
}

/// The wall time over a window, as a timeline lays it out.
fn lay_out(
    g: &Grid,
    r: Run,
    (span, len): (f64, f64),
    orientation: Orientation,
    calendar: bool,
) -> Ruler {
    let fit = LabelFit::new(orientation, &width);
    let ladder = ladder(g, calendar);
    let levels = levels(&ladder, span / len);
    let steps = Steps {
        grid: g,
        ladder: &ladder,
        levels: &levels,
        origin: ZERO,
    };
    let text = |t: Instant, r: Rung| Some(fmt_wall(t, g, WallShape::of(r, calendar), calendar));
    let exact = |t: Instant| fmt_wall_exact(t, g, calendar);
    let spec = LabelSpec {
        text: &text,
        wall: Some(WallSpec {
            exact: &exact,
            start: r.lo,
            dmy: false,
            signed: !calendar,
            zero: ZERO,
        }),
        longest: None,
        lines: 1,
        room_v: 58.0,
    };
    let labelled = label_level(&[r], &steps, &spec, &fit).expect("labels");
    let drawn = chain(&levels, labelled.level);
    let mut ticks = Vec::new();
    comb(
        &[r],
        &Steps {
            levels: &drawn,
            ..steps
        },
        1.0,
        |t| ticks.push(t),
    );
    let mut slots = Slots::default();
    let mut room = Room {
        len,
        room_v: 58.0,
        lines: 1,
        slots: &mut slots,
        hard: 0,
        fade_px: LABEL_FADE_PX,
    };
    let labels = place(&labelled, &fit, &mut room);
    Ruler {
        ticks,
        labels,
        labelled,
    }
}

#[test]
fn the_ladder_nests() {
    for (num, den, calendar) in [
        (1_000_000_000, 1, true),
        (1_000_000_000, 1, false),
        (32_768, 1, false),
        (1, 3_600, true),
    ] {
        let g = Grid::of_rate(num, den).expect("grid");
        let lad = ladder(&g, calendar);
        for (a, b) in lad.iter().zip(lad.iter().skip(1)) {
            assert!(b.nominal().get() > a.nominal().get(), "{a:?} then {b:?}");
        }
        // every coarser step is a step of every finer one
        let t = Instant {
            sec: 20_775 * 86_400,
            sub: 0,
        };
        for (i, a) in lad.iter().enumerate().take(40) {
            for b in lad.iter().skip(i + 1).take(4).filter(|b| nests(*a, **b)) {
                let f = b.floor(t, ZERO, &g);
                assert!(a.holds(f, ZERO, &g), "{a:?} does not hold {b:?}'s {f:?}");
            }
        }
    }
    let first = |num| {
        ladder(&Grid::of_rate(num, 1).expect("grid"), false)
            .first()
            .copied()
    };
    assert_eq!(
        first(32_768),
        Some(Rung::Sub { n: 1, k: 5 }),
        "10 µs: the finest step under a 30.5 µs tick"
    );
    assert_eq!(
        first(1_000_000_000_000_000),
        Some(Rung::Sub { n: 1, k: 15 })
    );
}

#[test]
fn no_grid_for_a_rate_of_nothing_or_past_an_i128() {
    assert_eq!(Grid::of_rate(0, 1), None);
    assert_eq!(Grid::of_rate(1, 0), None);
    assert_eq!(Grid::of_rate(-5, 1), None);
    assert_eq!(Grid::of_rate(i128::MAX, 1), None);
}

#[test]
fn ticks_grow_with_their_spacing() {
    assert_eq!(tick_len(2.9), 0.0);
    assert_eq!(tick_len(3.0), 2.0);
    assert!((tick_len(4.4) - 4.0).abs() < 1e-9);
    assert!((tick_len(22.0) - 9.592).abs() < 1e-3);
    assert_eq!(tick_len(44.0), 12.0);
    assert_eq!(tick_len(1000.0), 12.0);
    // 180 ms over 1000 points: 1 ms is 5.6 points apart, the finest level drawn
    let lv = levels(&ladder(&ns(), true), 0.18 / 1000.0);
    assert_eq!(lv.first().map(|l| l.rung), Some(Rung::Sub { n: 1, k: 3 }));
    assert!(lv.iter().all(|l| l.spacing_px >= 3.0));
}

#[test]
fn day_rungs_fill_the_gap_to_a_month() {
    let g = ns();
    let day = |y, m, d| Instant {
        sec: days_from_civil(y, m, d) * 86_400,
        sub: 0,
    };
    // 15 days: the 1st and the 16th; February's 16th stays (13 days left), January's 31st is no step
    assert_eq!(Rung::Days(15).next(day(2026, 1, 16), &g), day(2026, 2, 1));
    assert_eq!(Rung::Days(15).next(day(2026, 2, 1), &g), day(2026, 2, 16));
    assert_eq!(
        Rung::Days(15).floor(day(2026, 1, 31), ZERO, &g),
        day(2026, 1, 16)
    );
    assert_eq!(Rung::Days(2).next(day(2026, 1, 29), &g), day(2026, 1, 31));
    assert_eq!(Rung::Days(2).next(day(2026, 1, 31), &g), day(2026, 2, 1));
    assert!(nests(Rung::Days(5), Rung::Days(15)) && !nests(Rung::Days(10), Rung::Days(15)));
    let r = run(&g, Instant { sec: BASE, sub: 0 }, 120.0 * DAY, 2000.0);
    let ruler = lay_out(&g, r, (120.0 * DAY, 2000.0), Orientation::Horizontal, true);
    assert!(ruler.labels.len() >= 15);
    for l in &ruler.labels {
        let (_, _, d) = civil_from_days(l.at.sec / 86_400);
        assert!(
            [1, 6, 11, 16, 21, 26].contains(&d),
            "{} is no 5-day step",
            l.text
        );
        assert!(
            ruler.ticks.iter().any(|t| (t.along - l.along).abs() < 1e-6),
            "{} has no tick",
            l.text
        );
    }
}

/// Labels at the finest level whose label fits: width + 14 across, 20 points down, so labels down come one level finer;
/// the prefix is said once.
#[test]
fn labels_fit_by_orientation() {
    let g = ns();
    let r = run(
        &g,
        Instant {
            sec: BASE,
            sub: 353_837_400,
        },
        0.18,
        1000.0,
    );
    let step = |o| {
        let ruler = lay_out(&g, r, (0.18, 1000.0), o, true);
        assert_eq!(ruler.labelled.prefix, "2026-11-18 12:03:");
        assert!(
            ruler
                .labels
                .iter()
                .all(|l| l.text.starts_with("14.") && l.text.chars().count() == 6)
        );
        assert!(ruler.labels.iter().any(|l| l.bold));
        ruler.labels[1].along - ruler.labels[0].along
    };
    assert!((step(Orientation::Horizontal) - 10e-3 / 0.18 * 1000.0).abs() < 1e-6);
    assert!((step(Orientation::Vertical) - 5e-3 / 0.18 * 1000.0).abs() < 1e-6);
}

/// Ticks far from the clock's zero are on exact steps, also those of a clock whose ticks are no whole nanosecond.
#[test]
fn ticks_land_on_exact_steps() {
    let slow = Grid::of_rate(32_768, 1).expect("grid");
    for (g, lo, span, calendar) in [
        (
            ns(),
            Instant {
                sec: BASE,
                sub: 452_837_400,
            },
            34e-6,
            true,
        ),
        (slow, slow.tick(1 << 40), 0.04, false),
    ] {
        let r = run(&g, lo, span, 1000.0);
        let ruler = lay_out(&g, r, (span, 1000.0), Orientation::Horizontal, calendar);
        assert!(ruler.ticks.len() > 10);
        let fine = levels(&ladder(&g, calendar), span / 1000.0)[0].rung;
        for t in &ruler.ticks {
            let at = g.offset(lo, ve_ruler::FloatSecs::of(t.along / r.px_per_s), false);
            let one = g.from_units(1);
            assert!(
                [at, g.add(at, one), g.sub(at, one)]
                    .iter()
                    .any(|x| fine.holds(*x, ZERO, &g))
            );
        }
        let main = ruler.ticks.iter().filter(|t| t.major).count();
        assert!(0 < main && main < ruler.ticks.len());
    }
}

/// Moving the window never changes the level, and no two labels meet.
#[test]
fn labels_hold_still_and_apart_while_the_window_moves() {
    let g = ns();
    for span in [0.02, 3.0, 700.0, 5.0 * 3_600.0, 40.0 * DAY, 900.0 * DAY] {
        let mut seen = None;
        for k in 0..200 {
            let lo = g.offset(
                Instant { sec: BASE, sub: 0 },
                ve_ruler::FloatSecs::of(span * f64::from(k) / 37.0),
                false,
            );
            let r = run(&g, lo, span, 900.0);
            let ruler = lay_out(&g, r, (span, 900.0), Orientation::Horizontal, true);
            let level = ruler.labelled.level;
            assert_eq!(*seen.get_or_insert(level), level, "{span} s, {k}");
            for pair in ruler.labels.windows(2) {
                let halves =
                    (width(&pair[0].text, pair[0].bold) + width(&pair[1].text, pair[1].bold)) / 2.0;
                assert!(
                    pair[1].along - pair[0].along >= halves + 4.0,
                    "{span} s, {k}: {pair:?}"
                );
            }
        }
    }
}

/// A window inside one tick of a 32 768 Hz clock names that tick in full at its start.
#[test]
fn a_window_inside_one_tick_has_the_edge_label() {
    let g = Grid::of_rate(32_768, 1).expect("grid");
    let r = run(&g, g.tick(1), 3e-9, 1000.0);
    let fit = LabelFit::new(Orientation::Horizontal, &width);
    let ruler = lay_out(&g, r, (3e-9, 1000.0), Orientation::Horizontal, false);
    assert_eq!(ruler.labels, []);
    let edge = ruler.labelled.edge.as_ref().expect("an edge label");
    assert_eq!(
        format!("{}{}", edge.prefix, edge.label.text),
        "00:00:00.000\u{2009}030\u{2009}517\u{2009}578\u{2009}125"
    );
    let mut slots = Slots::default();
    let mut room = Room {
        len: 1000.0,
        room_v: 58.0,
        lines: 1,
        slots: &mut slots,
        hard: 0,
        fade_px: 0.0,
    };
    let label = place_edge(edge, &fit, &mut room).expect("placed");
    assert!(label.edge && label.along > 0.0);
}

#[test]
fn a_label_fades_near_the_end_of_its_room() {
    assert_eq!(
        [0.0, 12.0, 24.0, 90.0].map(|clear| label_alpha(clear, 24.0)),
        [0.0, 0.5, 1.0, 1.0]
    );
    assert_eq!(label_alpha(0.0, 0.0), 1.0);
}

#[test]
fn a_tag_is_as_exact_as_a_point_and_stays_on_the_ruler() {
    let g = ns();
    assert_eq!([1.0, 0.1, 0.02, 1e-12].map(|s| digits(s, &g)), [0, 1, 2, 9]);
    assert_eq!(shape(DAY, &g, true), WallShape::Day);
    assert_eq!(shape(DAY, &g, false), WallShape::Minutes);
    assert_eq!(shape(0.001, &g, true), WallShape::Fraction(3));
    assert_eq!(beside((50.0, 10.0), 100.0, None), (40.0, 60.0));
    assert_eq!(beside((2.0, 10.0), 100.0, None), (0.0, 20.0));
    // before what is taken, also at its end, where after it there is no room
    assert_eq!(
        beside((75.0, 10.0), 100.0, Some((70.0, 95.0))),
        (48.0, 68.0)
    );
    assert_eq!(
        beside((94.0, 10.0), 100.0, Some((70.0, 95.0))),
        (48.0, 68.0)
    );
    assert_eq!(
        beside((45.0, 10.0), 100.0, Some((20.0, 44.0))),
        (46.0, 66.0)
    );
    let fits = |l: &str| l.chars().count() <= 6;
    assert_eq!(wrap("12:03 14.452", &fits, true), "12:03\n14.452");
    assert_eq!(past_lead("~2026 12:03", "2026 ").as_deref(), Some("~12:03"));
}

#[test]
fn a_tick_is_as_long_as_its_coarsest_level() {
    let lengths = Lengths::new(4.0)
        .with(5, 20.0)
        .and_then(|l| l.with(10, 40.0))
        .expect("nested");
    let at = |index| lengths.at(lengths.phase(index));
    assert_eq!(
        [3, -5, 20, 0].map(at),
        [4.0, 20.0, 40.0, 40.0].map(tick_len)
    );
    assert_eq!(lengths.with(15, 60.0), None, "15 is no multiple of 10");
    assert_eq!(lengths.with(10, 60.0), None);
}

#[test]
fn a_value_is_as_exact_as_its_point() {
    assert_eq!([0.02, 0.1, 1.0, 37.0].map(last_place), [-2, -1, 0, 1]);
    let g = Grid::of_rate(1_000_000_000_000, 1).expect("grid");
    for k in 0..4_000 {
        let s = 10f64.powf(-13.0 + f64::from(k) / 250.0);
        let by_step = (0..12)
            .find(|d| 0.1f64.powi(*d) <= s * (1.0 + 1e-9))
            .unwrap_or(12);
        assert_eq!(digits(s, &g), by_step.cast_unsigned(), "{s}");
    }
}

#[test]
fn whole_seconds_are_a_grid() {
    assert_eq!(Grid::of_rate(1, 1), Some(Grid::SECONDS));
    assert!(nests(Rung::Months(3), Rung::Months(6)) && !nests(Rung::Years(2), Rung::Years(5)));
}
