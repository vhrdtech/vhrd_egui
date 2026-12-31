//! What each mark becomes, where pictures would not show a fault.

use ve_chart::{
    Axis, AxisOf, Bins, Canvas, Cells, Chart, ChartError, Column, Error, Form, Gap, GapWhy, Grow,
    Layer, Layout, Look, Mark, Name, Pane, Part, Relation, Role, Rule, Scale, Scene, Second,
    Series, Shades, Side, Weight, Words, Xy, check, hit,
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
    assert!(share(a[0]) > 0.38 && share(b[0]) < 0.61, "only there");
    assert!(
        share(a[0]) < 0.46 && share(b[0]) > 0.53,
        "all the way: {a:?} {b:?}"
    );
    // arrowheads that point out of the pane, apart from each other: nobody takes them for the line
    let arrows: Vec<_> = marks[0].chunks(4).collect();
    assert!(arrows.len() > 2, "{}", arrows.len());
    for arrow in &arrows {
        let [left, tip, _, right] = arrow[..] else {
            panic!("two strokes each: {arrow:?}")
        };
        assert!(tip[1] < left[1] && tip[1] < right[1] && tip[1] - rect.min[1] < 3.0);
    }
    let gap = arrows[1][0][0] - arrows[0][3][0];
    assert!(gap > 10.0, "{gap}");
}

#[test]
fn a_single_value_below_a_fixed_range_has_one_arrowhead_down() {
    let s = series(even(0.0, 1.0, 101), |x| if x == 50.0 { -9.0 } else { 1.0 });
    let plane = Xy::new(
        Axis::new("Time", "s"),
        Axis::new("Level", "V").over(span(0.0, 2.0)),
    );
    let chart = Chart::new([Pane::new(
        plane,
        [Layer::new("a", Mark::Points(s), Look::series(0))],
    )]);
    let marks = forms(&chart, Part::Outside(0));
    let [arrow] = &marks[..] else {
        panic!("{marks:?}")
    };
    assert_eq!(arrow.len(), 4, "one, and no less");
    assert!(arrow[1][1] > arrow[0][1], "it points down");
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
    let names = (0..60).map(|i| Name::new([100.0 + f64::from(i) * 0.01, 1.0], format!("line {i}")));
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

#[test]
fn bars_on_bars_start_where_the_others_end() {
    let edges = || even(0.0, 1.0, 4);
    let below = Bins::new(edges(), vec![1.0, 2.0, 3.0]).unwrap();
    let above = Bins::new(edges(), vec![4.0, 0.0, 1.0])
        .unwrap()
        .on(&below)
        .unwrap();
    assert_eq!(above.bin(0), Some(([0.0, 1.0], 4.0)), "its own height");
    assert_eq!(above.base(2), 3.0);
    let bars = |bins| Mark::Bars {
        bins,
        grow: Grow::Up,
    };
    let look = Look::series(0).unnamed();
    let mut chart = one(bars(below));
    chart.panes[0]
        .layers
        .push(Layer::new("b", bars(above.clone()), look));
    let (low, high) = (forms(&chart, Part::Layer(0)), forms(&chart, Part::Layer(1)));
    assert_eq!(high[0].len(), 4, "a bar of 0 is none");
    assert_eq!(low[0][0][1], high[0][1][1], "the first stands on the first");
    let other = Bins::new(even(0.0, 2.0, 4), vec![1.0; 3]).unwrap();
    assert!(other.on(&above).is_err());
}

#[test]
fn many_boxes_in_the_same_pixels_are_one() {
    let boxes = (0..100_000).map(|i| {
        let x = f64::from(i);
        [[x, 0.0], [x + 0.9, 1.0]]
    });
    let drawn = forms(
        &one(Mark::Boxes(boxes.collect::<Vec<_>>().into())),
        Part::Layer(0),
    );
    assert_eq!(drawn.len(), 1);
    assert!(drawn[0].len() < 1_000, "{} points", drawn[0].len());
}

#[test]
fn a_steep_slope_with_many_samples_has_no_steps() {
    let len = 10_000;
    let s = series(even(0.0, 1.0, len), |x| {
        1.0 / (1.0 + libm::exp(-(x - 5_000.0) / 100.0))
    });
    let line = &forms(&one(Mark::Line(s)), Part::Layer(0))[0];
    let steep = line.windows(2).filter(|w| {
        let middle = w[0][1].midpoint(w[1][1]);
        (100.0..150.0).contains(&middle)
    });
    for w in steep {
        assert!(w[1][1] < w[0][1], "flat at {w:?}");
        assert!(w[1][0] > w[0][0], "upright at {w:?}");
    }
}

#[test]
fn a_dense_peak_has_no_notch_beside_its_tip() {
    let peak = |i: usize| {
        let t = (i as f64 - 4_203.0) / 24.0;
        1.0 / (1.0 + t * t)
    };
    let y: Vec<f64> = (0..8_400).map(peak).collect();
    let line = forms(
        &one(Mark::Line(Series::new(even(0.0, 1.0, y.len()), y).unwrap())),
        Part::Layer(0),
    );
    assert_eq!(line.len(), 1);
    for pair in line[0].windows(2) {
        let [across, up] = [0, 1].map(|i| (pair[1][i] - pair[0][i]).abs());
        assert!(across > 0.05 || up < 3.0, "a step at {pair:?}");
    }
}

#[test]
fn a_series_that_starts_with_a_missing_value_draws_only_its_own() {
    let y = vec![f64::NAN, 1.0, 2.0];
    let line = forms(
        &one(Mark::Line(Series::new(even(0.0, 1.0, y.len()), y).unwrap())),
        Part::Layer(0),
    );
    assert_eq!(line.iter().map(Vec::len).collect::<Vec<_>>(), [2]);
}

#[test]
fn a_name_keeps_off_points_and_their_errors() {
    let len = 24;
    let s = series(even(0.0, 1.0, len), |x| 5.0 + noise(x as usize));
    let s = s.measured(Error::Same(0.6)).unwrap();
    let mut chart = one(Mark::Points(s));
    chart.panes[0].layers[0].look = Look::series(0);
    chart.panes[0].layers[0].name = "measured".to_owned();
    let scene = lay_out(&chart, SIZE);
    let (_, name) = scene
        .texts()
        .find(|(s, _)| s.part == Part::Name(0))
        .unwrap();
    let name = name.rect();
    for points in forms(&chart, Part::Layer(0)) {
        assert!(points.iter().all(|p| !name.holds(*p)), "on {name:?}");
    }
}

#[test]
fn many_coloured_points_are_a_raster() {
    let len = 20_000;
    let y: Column = (0..len).map(noise).collect();
    let mut values = vec![1.0; len];
    values[777] = 9.0;
    let mut chart = one(Mark::Points(Series::new(even(0.0, 1.0, len), y).unwrap()));
    let shades = Shades::new(values, Axis::new("Heat", "K")).unwrap();
    chart.panes[0].layers[0].shades = Some(shades);
    let scene = lay_out(&chart, SIZE);
    let mut found = false;
    for shape in scene.shapes().iter().filter(|s| s.part == Part::Layer(0)) {
        if let Form::Raster { bytes, .. } = shape.form {
            // the one strong value among the weak ones is never lost
            found = scene.bytes(bytes).contains(&255);
        }
    }
    assert!(found);
}

#[test]
fn a_missing_cell_among_many_is_hatched() {
    let cells = |missing: usize| {
        let mut values = vec![1.0; 100 * 100];
        values[..missing].fill(f64::NAN);
        let cells = Cells::new(
            even(0.0, 1.0, 101),
            even(0.0, 1.0, 101),
            values,
            Axis::default(),
        );
        let cells = cells.unwrap();
        lay_out(
            &one(Mark::Cells {
                cells,
                written: false,
            }),
            SIZE,
        )
    };
    let forms = |scene: &Scene| {
        let all = scene.shapes().iter();
        let of = all.filter(|s| matches!(s.part, Part::Layer(0) | Part::Gap(0)));
        of.map(|s| s.form).collect::<Vec<_>>()
    };
    let under = forms(&cells(1));
    assert!(
        matches!(under[..], [Form::Hatch { .. }, Form::Raster { .. }]),
        "{under:?}"
    );
    assert!(matches!(forms(&cells(0))[..], [Form::Raster { .. }]));
}

#[test]
fn values_past_all_places_stay_numbers() {
    let far = Bins::new(vec![0.0, 1.0], vec![1.0])
        .unwrap()
        .with_base(vec![1e100]);
    let area = Series::new(vec![0.0, 0.5, 1.0], vec![-1e300, 1e300, f64::MAX]).unwrap();
    let marks = [
        Mark::Bars {
            bins: far.unwrap(),
            grow: Grow::Up,
        },
        Mark::Area(area.clone()),
        Mark::Line(area),
    ];
    for mark in marks {
        let up = Axis::new("Level", "V").over(span(0.0, 1.0));
        let chart = Chart::new([Pane::new(
            Xy::new(Axis::new("Time", "s"), up),
            [Layer::new("a", mark, Look::series(0).unnamed())],
        )]);
        let scene = lay_out(&chart, SIZE);
        let faults = check(&chart, &scene);
        let is_place = |f: &ve_chart::Fault| matches!(f, ve_chart::Fault::NotFinite { .. });
        assert!(!faults.iter().any(is_place), "{faults:?}");
        ve_chart::svg(&scene, &ve_chart::Palette::PAPER, "");
        let found = hit(&chart, &scene, [250.0, 100.0], 500.0);
        assert!(found.is_none_or(|h| h.at.iter().all(|v| v.is_finite())));
    }
}

#[test]
fn a_second_axis_where_floats_end_is_drawn_at_once() {
    let factor = -5e-324;
    let across = Axis::new("Time", "s")
        .scale(Scale::Log)
        .over(span(0.1, 0.9))
        .second(Second::new(
            "Other",
            "",
            Relation::Linear { factor, plus: 0.0 },
        ));
    let plane = Xy::new(across, Axis::new("Level", "V"));
    lay_out(&Chart::new([Pane::new(plane, [])]), SIZE);
}

#[test]
fn what_lies_over_the_data_makes_no_room_and_comes_last() {
    let limit = Layer::new("limit", Mark::Rule(Rule::Y(50.0)), Look::role(Role::Quiet));
    let line = || Mark::Line(series(even(0.0, 1.0, 11), |x| x));
    let chart = |limit: Layer| {
        let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
        let data = Layer::new("a", line(), Look::series(0));
        let twin = Layer::new("b", line(), Look::series(1)).over();
        Chart::new([Pane::new(plane, [data, twin, limit])])
    };
    let high = |chart: &Chart| match &lay_out(chart, SIZE).panes()[0].place {
        ve_chart::Place::Xy { y, .. } => y.span().hi(),
        _ => unreachable!(),
    };
    assert!(high(&chart(limit.clone())) > 50.0);
    let chart = chart(limit.over());
    assert!(high(&chart) < 12.0);
    let scene = lay_out(&chart, SIZE);
    let at = scene.panes()[0].rect.middle();
    assert_eq!(hit(&chart, &scene, at, 20.0).unwrap().layer, 0);
}

#[test]
fn thousands_of_names_take_no_second() {
    let names = (0..20_000).map(|i| {
        let at = [noise(i), noise(i + 7)];
        Name::new(at, format!("name {i}"))
    });
    let chart = one(Mark::Names(names.collect()));
    let scene = lay_out(&chart, SIZE);
    assert_eq!(check(&chart, &scene), []);
    assert!(scene.left_out().len() > 15_000);
}

#[test]
fn an_axis_of_too_many_names_tells_some_whole() {
    let names = (0..200).map(|i| format!("sender number {i}"));
    let mut chart = one(Mark::Boxes(vec![[[-0.4, 0.0], [0.4, 1.0]]].into()));
    chart.panes[0].plane = Xy::new(Axis::of_names("Sender", names), Axis::new("a", "V")).into();
    for width in [300.0, 500.0, 1_500.0] {
        let scene = lay_out(&chart, [width, 200.0]);
        assert_eq!(check(&chart, &scene), [], "{width}");
    }
}

/// The symbols of a layer.
fn symbols(scene: &ve_chart::Scene, layer: usize) -> Vec<[f32; 2]> {
    let of = |s: &&ve_chart::Shape| s.part == ve_chart::Part::Layer(layer);
    let all = scene
        .shapes()
        .iter()
        .filter(of)
        .filter_map(|s| match s.form {
            ve_chart::Form::Symbols { points, .. } => Some(scene.points(points).to_vec()),
            _ => None,
        });
    all.flatten().collect()
}

#[test]
fn marked_lines_on_each_other_have_their_symbols_apart() {
    use ve_chart::{
        Axis, Canvas, Chart, Column, Layer, Layout, Look, Mark, Pane, Series, Words, Xy,
    };
    let x: Column = (0..100_000).map(f64::from).collect();
    let back: Column = (0..500)
        .map(|i| 5e4 + 4e4 * libm::cos(f64::from(i) * 0.02))
        .collect();
    let flat = |x: Column| {
        let y = vec![1.0; x.len()];
        Mark::Line(Series::new(x, y).unwrap())
    };
    let layer = |mark, n| Layer::new(format!("{n}"), mark, Look::series(n).marked());
    let layers = [
        layer(flat(x.clone()), 0),
        layer(flat(x), 1),
        layer(flat(back), 2),
    ];
    let plane = Xy::new(Axis::new("x", ""), Axis::new("y", ""));
    let chart = Chart::new([Pane::new(plane, layers)]);
    let words = Words::default();
    let mut layout = Layout::new();
    let scene = layout
        .update(&chart, &Canvas::new([700.0, 300.0], &words))
        .unwrap();
    let all = [0, 1, 2].map(|layer| symbols(scene, layer));
    for symbols in &all {
        assert!((3..=40).contains(&symbols.len()), "{}", symbols.len());
    }
    let apart = |a: &[f32; 2], b: &[f32; 2]| (a[0] - b[0]).abs() > 10.0;
    assert!(all[0].iter().all(|a| all[1].iter().all(|b| apart(a, b))));
}

#[test]
fn close_errors_are_one_from_the_lowest_to_the_highest() {
    use ve_chart::{
        Axis, Canvas, Chart, Column, Error, Layer, Layout, Look, Mark, Pane, Series, Words, Xy,
    };
    let y: Column = (0..2_000)
        .map(|i| if i == 1_000 { 5.0 } else { 0.0 })
        .collect();
    let x: Column = (0..2_000).map(f64::from).collect();
    let series = Series::new(x, y)
        .unwrap()
        .measured(Error::Same(1.0))
        .unwrap();
    let plane = Xy::new(Axis::new("x", ""), Axis::new("y", ""));
    let layer = Layer::new("a", Mark::Points(series), Look::series(0));
    let chart = Chart::new([Pane::new(plane, [layer])]);
    let words = Words::default();
    let mut layout = Layout::new();
    let scene = layout
        .update(&chart, &Canvas::new([700.0, 300.0], &words))
        .unwrap();
    let place = &scene.panes()[0].place;
    let up = |v: f64| place.px(ve_chart::Side::Left, [0.0, v]).unwrap()[1] as f32;
    let errors = scene.shapes().iter().find_map(|s| match s.form {
        ve_chart::Form::Segments { points, stroke }
            if stroke.width == 1.0 && s.part == ve_chart::Part::Layer(0) =>
        {
            Some(scene.points(points))
        }
        _ => None,
    });
    let bars: Vec<_> = errors.unwrap().as_chunks::<2>().0.to_vec();
    assert!((100..=300).contains(&bars.len()), "{}", bars.len());
    let tall = |[a, b]: &&[[f32; 2]; 2]| {
        (a[1].min(b[1]) - up(6.0)).abs() < 0.5 && (a[1].max(b[1]) - up(-1.0)).abs() < 0.5
    };
    assert_eq!(bars.iter().filter(tall).count(), 1);
}

#[test]
fn the_axis_at_the_right_has_the_lines_where_none_stands_at_the_left() {
    let line = Mark::Line(series(even(0.0, 1.0, 3), |x| 5.0 * x));
    let layer = Layer::new("a", line, Look::series(0)).right();
    let bare = Axis::of_names_at("", Vec::<(f64, String)>::new()).over(span(0.0, 1.0));
    let plane = Xy::new(Axis::new("Time", "s"), bare).right(Axis::new("Level", "V"));
    let chart = Chart::new([Pane::new(plane, [layer])]);
    let lying = [Weight::Main, Weight::Zero]
        .iter()
        .flat_map(|weight| forms(&chart, Part::Grid(*weight)).concat())
        .collect::<Vec<_>>()
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|line| line[0][1] == line[1][1])
        .count();
    let beside = |t: &&ve_chart::Shape| t.part == Part::Number(ve_chart::Edge::Right);
    let scene = lay_out(&chart, SIZE);
    let numbers = scene.shapes().iter().filter(beside).count();
    assert!(
        lying > 2 && lying == numbers,
        "{lying} lines for {numbers} numbers"
    );
}

#[test]
fn a_scale_of_colours_keeps_its_title_with_a_number_at_its_top() {
    for most in [1.6, 1.63] {
        let heat = Axis::new("level", "V").over(span(0.8, most));
        let edges = even(0.0, 1.0, 3);
        let cells = Cells::new(edges.clone(), edges, vec![0.8, 1.0, 1.2, 1.6], heat).unwrap();
        let mark = Mark::Cells {
            cells,
            written: false,
        };
        let layer = Layer::new("level", mark, Look::series(0));
        let plane = Xy::new(Axis::default(), Axis::default());
        let scene = lay_out(&Chart::new([Pane::new(plane, [layer])]), SIZE);
        let is_title = |t: &&ve_chart::Shape| t.part == Part::Title(ve_chart::Edge::Right);
        let title = scene.shapes().iter().find(is_title);
        assert!(title.is_some(), "a title for colours up to {most}");
    }
}

#[test]
fn the_pane_under_the_pointer_is_read_before_one_beside_it() {
    let pane = || {
        let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
        let line = Mark::Line(series(even(0.0, 1.0, 11), |x| x));
        Pane::new(plane, [Layer::new("a", line, Look::series(0))])
    };
    let chart = Chart::new([pane(), pane()]).flow(ve_chart::Flow::Across);
    let scene = lay_out(&chart, SIZE);
    let [left, right] = [0, 1].map(|at| scene.panes()[at].rect);
    let apart = right.min[0] - left.max[0];
    let inside = [right.min[0] + 1.0, right.max[1] - 1.0];
    let found = hit(&chart, &scene, inside, apart + 5.0).unwrap();
    assert_eq!(found.pane, 1);
    // between the two, the first that is within reach still answers
    let between = [left.max[0] + 1.0, left.min[1] + 1.0];
    assert_eq!(hit(&chart, &scene, between, 30.0).unwrap().pane, 0);
}

#[test]
fn bars_far_past_a_fixed_range_are_cut_near_the_pane() {
    let up = Bins::new(vec![-1e200, 0.5, 1e200], vec![2e300, 2e300])
        .unwrap()
        .with_base(vec![-1e300, -1e300])
        .unwrap();
    for grow in [Grow::Up, Grow::Right] {
        let bins = up.clone();
        let plane = Xy::new(
            Axis::new("Time", "s").over(span(0.0, 1.0)),
            Axis::new("Level", "V").over(span(0.0, 1.0)),
        );
        let look = Look::series(0).unnamed();
        let bars = Layer::new("a", Mark::Bars { bins, grow }, look);
        let chart = Chart::new([Pane::new(plane, [bars])]);
        for points in forms(&chart, Part::Layer(0)) {
            let is_near = |p: &[f32; 2]| p.iter().all(|v| v.abs() <= 1e5);
            assert!(points.iter().all(is_near), "{grow:?}: {points:?}");
        }
        let scene = lay_out(&chart, SIZE);
        let found = hit(&chart, &scene, [250.0, 100.0], 5.0).expect("a bar under the pointer");
        assert!(found.at.iter().all(|v| v.is_finite()), "{found:?}");
    }
}

#[test]
fn upper_layers_get_their_names_first() {
    let layer = |i: usize| {
        let line = Series::new(vec![0.0, 1.0], vec![0.5, 0.5]).unwrap();
        Layer::new(
            format!("a long name {i}"),
            Mark::Line(line),
            Look::series(0),
        )
    };
    let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
    let chart = Chart::new([Pane::new(plane, (0..60).map(layer))]);
    let scene = lay_out(&chart, SIZE);
    let is_left_out = |i: usize| scene.left_out().iter().any(|l| l.part == Part::Name(i));
    assert!(is_left_out(0), "no room for all");
    assert!(!is_left_out(59), "{:?}", scene.left_out());
}
