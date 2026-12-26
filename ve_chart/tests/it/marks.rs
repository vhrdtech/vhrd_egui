//! What each mark becomes, where pictures would not show a fault.

use ve_chart::{
    Axis, AxisOf, Bins, Canvas, Chart, ChartError, Column, Form, Gap, GapWhy, Grow, Layer, Layout,
    Look, Mark, Name, Pane, Part, Scale, Series, Side, Words, Xy, check,
};

use crate::charts::{even, lay_out, noise, series, span};

const SIZE: [f32; 2] = [500.0, 300.0];

fn one(mark: Mark) -> Chart {
    let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
    Chart::new([Pane::new(
        plane,
        [Layer::new("a", mark, Look::series(0).unnamed())],
    )])
}

fn forms(chart: &Chart, part: Part) -> Vec<Vec<[f32; 2]>> {
    let scene = lay_out(chart, SIZE);
    let points = |form: &Form| match form {
        Form::Line { points, .. }
        | Form::Segments { points, .. }
        | Form::Rects { points, .. }
        | Form::Strip { points, .. }
        | Form::Symbols { points, .. } => scene.points(*points).to_vec(),
        Form::Hatch { rect, .. } => vec![rect.min, rect.max],
        _ => vec![],
    };
    scene
        .shapes()
        .iter()
        .filter(|s| s.part == part)
        .map(|s| points(&s.form))
        .collect()
}

fn reach(points: &[[f32; 2]]) -> [f32; 2] {
    let y = points.iter().map(|p| p[1]);
    [
        y.clone().fold(f32::INFINITY, f32::min),
        y.fold(f32::NEG_INFINITY, f32::max),
    ]
}

#[test]
fn a_million_samples_keep_their_one_spike() {
    let len = 1_000_000;
    let mut y: Vec<f64> = (0..len).map(|i| noise(i) * 0.1).collect();
    y[654_321] = 5.0;
    y[654_323] = -3.0;
    let lines = forms(
        &one(Mark::Line(Series::new(even(0.0, 1e-6, len), y).unwrap())),
        Part::Layer(0),
    );
    assert_eq!(lines.len(), 1, "one line without a gap");
    assert!(lines[0].len() < 3_000, "{} points", lines[0].len());
    let scene = lay_out(
        &one(Mark::Line(series(even(0.0, 0.5, 3), |x| {
            [5.0, -3.0, 0.0][(x * 2.0) as usize]
        }))),
        SIZE,
    );
    let rect = scene.panes()[0].rect;
    // 5 and −3 with a margin of a twentieth of 8
    let px = |v: f32| rect.max[1] - (v + 3.4) / 8.8 * (rect.max[1] - rect.min[1]);
    let [top, bottom] = reach(&lines[0]);
    assert!(
        (top - px(5.0)).abs() < 0.01 && (bottom - px(-3.0)).abs() < 0.01,
        "{top} {bottom}"
    );
}

#[test]
fn no_line_crosses_a_gap_dense_or_not() {
    for len in [60, 200_000] {
        let gaps = vec![
            Gap {
                rows: len / 4..len / 3,
                why: GapWhy::NotRecorded,
            },
            Gap {
                rows: len / 2..len / 2 + len / 10,
                why: GapWhy::NotTrusted,
            },
        ];
        let y = (0..len).map(noise).collect::<Column>();
        let chart = one(Mark::Line(
            Series::with_gaps(even(0.0, 1.0, len), y, gaps).unwrap(),
        ));
        assert_eq!(forms(&chart, Part::Layer(0)).len(), 3, "{len}");
        assert_eq!(forms(&chart, Part::Gap(0)).len(), 2, "{len}");
        assert_eq!(check(&chart, &lay_out(&chart, SIZE)), []);
    }
}

#[test]
fn a_lone_sample_between_missing_ones_is_a_dot() {
    let y = vec![1.0, 2.0, f64::NAN, 3.0, f64::NAN, 1.0, 2.0];
    let shapes = forms(
        &one(Mark::Line(Series::new(even(0.0, 1.0, 7), y).unwrap())),
        Part::Layer(0),
    );
    let counts: Vec<usize> = shapes.iter().map(Vec::len).collect();
    assert_eq!(counts, [2, 1, 2]);
}

#[test]
fn a_rare_count_is_seen_among_a_million_bins() {
    let mut heights = vec![0.0; 1_000_000];
    heights[..1_000].fill(1e6);
    heights[777_777] = 1.0;
    let bins = Bins::new(even(0.0, 1e-6, 1_000_001), heights).unwrap();
    let bars = forms(
        &one(Mark::Bars {
            bins,
            grow: Grow::Up,
        }),
        Part::Layer(0),
    );
    let last = bars[0].chunks(2).next_back().unwrap();
    assert!(last[1][1] - last[0][1] >= 0.99, "a pixel high");
    let share = (last[0][0] - 60.0) / 430.0;
    assert!((share - 0.777).abs() < 0.05, "{share}");
}

#[test]
fn values_beyond_a_fixed_range_are_told_at_its_edge() {
    let s = series(even(0.0, 1.0, 101), |x| {
        if (40.0..60.0).contains(&x) { 9.0 } else { 1.0 }
    });
    let plane = Xy::new(
        Axis::new("Time", "s"),
        Axis::new("Level", "V").over(span(0.0, 2.0)),
    );
    let chart = Chart::new([Pane::new(
        plane,
        [Layer::new("a", Mark::Line(s), Look::series(0))],
    )]);
    let marks = forms(&chart, Part::Outside(0));
    assert_eq!(marks.len(), 1);
    let rect = lay_out(&chart, SIZE).panes()[0].rect;
    let [a, b] = [marks[0][0], marks[0][marks[0].len() - 1]];
    let share = |x: f32| (x - rect.min[0]) / rect.size()[0];
    assert!((share(a[0]) - 0.4).abs() < 0.02 && (share(b[0]) - 0.59).abs() < 0.02);
    assert!(a[1] - rect.min[1] < 3.0, "at the top");
}

#[test]
fn an_unsorted_cloud_costs_no_more_than_a_frame_has() {
    let len = 2_000_000;
    let x = (0..len).map(noise).collect::<Column>();
    let y = (0..len).map(|i| noise(i + len)).collect::<Column>();
    let cloud = Series::new(x, y).unwrap();
    for mark in [Mark::Line(cloud.clone()), Mark::Points(cloud)] {
        let points: usize = forms(&one(mark), Part::Layer(0)).iter().map(Vec::len).sum();
        assert!(points > 0 && points <= 2 * 4_096, "{points}");
    }
}

#[test]
fn names_make_room_and_the_rest_is_listed() {
    let names = (0..60).map(|i| Name {
        at: [100.0 + f64::from(i) * 0.01, 1.0],
        text: format!("line {i}"),
    });
    let peaks = Layer::new("", Mark::Names(names.collect()), Look::series(0));
    let base = Layer::new(
        "a",
        Mark::Line(series(even(90.0, 1.0, 21), |_| 0.0)),
        Look::series(1),
    );
    let plane = Xy::new(Axis::new("Shift", ""), Axis::new("Level", "V"));
    let chart = Chart::new([Pane::new(plane, [base, peaks])]);
    let scene = lay_out(&chart, SIZE);
    assert_eq!(check(&chart, &scene), []);
    let drawn = scene
        .texts()
        .filter(|(s, _)| s.part == Part::Name(1))
        .count();
    assert!(drawn > 3, "{drawn}");
    assert_eq!(drawn + scene.left_out().len(), 60);
}

#[test]
fn a_chart_that_cannot_be_drawn_says_why() {
    let words = Words::default();
    let mut layout = Layout::new();
    let mut error = |chart: &Chart, size| {
        layout
            .update(chart, &Canvas::new(size, &words))
            .unwrap_err()
    };
    assert_eq!(error(&Chart::default(), SIZE), ChartError::NoPane);
    let s = || Mark::Line(series(even(0.0, 1.0, 5), |x| -x));
    let good = one(s());
    assert_eq!(error(&good, [40.0, 40.0]), ChartError::NoRoom);
    assert_eq!(error(&good, [f32::NAN, 40.0]), ChartError::NoRoom);
    let plane = Xy::new(AxisOf::Before, Axis::new("", ""));
    assert_eq!(
        error(&Chart::new([Pane::new(plane, [])]), SIZE),
        ChartError::NoAxisBefore { pane: 0 }
    );
    let plane = Xy::new(Axis::new("", ""), Axis::new("", "").scale(Scale::Log));
    let layer = Layer::new("a", s(), Look::series(0));
    let log = Chart::new([Pane::new(plane, [layer.clone()])]);
    assert_eq!(error(&log, SIZE), ChartError::NoRange { pane: 0 });
    let mut right = good;
    right.panes[0].layers[0].side = Side::Right;
    assert_eq!(
        error(&right, SIZE),
        ChartError::NoRightAxis { pane: 0, layer: 0 }
    );
}

#[test]
fn a_chart_without_data_has_its_axes() {
    let empty = Series::new(Vec::new(), Vec::new()).unwrap();
    for mark in [
        Mark::Line(empty.clone()),
        Mark::Points(empty.clone()),
        Mark::Sticks(empty.clone()),
        Mark::Area(empty),
    ] {
        let chart = one(mark);
        assert_eq!(check(&chart, &lay_out(&chart, SIZE)), []);
    }
}

#[test]
fn a_curve_of_a_million_points_is_a_few_that_look_the_same() {
    let len = 1_000_000;
    let turn = |i: usize| i as f64 / len as f64 * 6.0;
    let x: Column = (0..len).map(|i| libm::cos(turn(i))).collect();
    let y: Column = (0..len).map(|i| libm::sin(turn(i))).collect();
    let lines = forms(&one(Mark::Line(Series::new(x, y).unwrap())), Part::Layer(0));
    assert_eq!(lines.len(), 1, "one line");
    assert!((20..400).contains(&lines[0].len()), "{}", lines[0].len());
    let [top, bottom] = reach(&lines[0]);
    let half = (bottom - top) / 2.0;
    // the start is (1, 0): as far to the right as the curve goes, at half its height
    let right = lines[0].iter().map(|p| p[0]).fold(0.0, f32::max);
    assert!((lines[0][0][0] - right).abs() < 0.3 && (lines[0][0][1] - top - half).abs() < 0.3);
    let left = lines[0].iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    let wide = (right - left) / 2.0;
    for pair in lines[0].windows(2) {
        let middle = [0, 1].map(|i| f32::midpoint(pair[0][i], pair[1][i]));
        let on = ((middle[0] - left - wide) / wide).hypot((middle[1] - top - half) / half);
        assert!((on - 1.0).abs() * half.max(wide) < 0.6, "{middle:?}");
    }
}

#[test]
fn noise_all_over_the_pane_is_where_it_lies() {
    let len = 1_000_000;
    let column = |from: usize| (0..len).map(|i| noise(i + from)).collect::<Column>();
    let s = Series::new(column(0), column(len)).unwrap();
    let boxes = forms(&one(Mark::Line(s)), Part::Layer(0));
    let points: usize = boxes.iter().map(Vec::len).sum();
    assert!((2..10_000).contains(&points), "{points}");
    let [top, bottom] = reach(&boxes.concat());
    assert!(bottom - top > 200.0, "{top} to {bottom}");
}
