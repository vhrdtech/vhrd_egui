//! What a person zooms to, and how a keyboard reads.

use ve_chart::{
    Axis, AxisSide, Canvas, Chart, Error, Hit, Layer, Layout, Look, Mark, Name, Pane, Part, Role,
    Scale, Scene, Series, Side, View, Way, Weight, Words, Xy, check, mark_at, next_fault,
    next_peak, peaks, start, step,
};

use crate::charts::{all, even, fit, maps, noise};

const SIZE: [f32; 2] = [600.0, 300.0];

/// Lays `chart` out as `view` shows it.
fn shown(layout: &mut Layout, chart: &Chart, size: [f32; 2], view: &View) -> Scene {
    let words = Words::default();
    let canvas = Canvas {
        view,
        ..Canvas::new(size, &words)
    };
    layout.update(chart, &canvas).unwrap().clone()
}

fn one(y: impl Fn(usize) -> f64, len: usize) -> Chart {
    let y: ve_chart::Column = (0..len).map(y).collect();
    let line = Mark::Line(Series::new(even(0.0, 1.0, len), y).unwrap());
    let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
    Chart::new([Pane::new(plane, [Layer::new("a", line, Look::series(0))])])
}

#[test]
fn every_chart_zooms_about_the_pointer_and_stays_true() {
    for (name, chart, size) in all() {
        let mut layout = Layout::new();
        let mut view = View::default();
        let before = shown(&mut layout, &chart, size, &view);
        let rect = before.panes()[0].rect;
        let at = [
            rect.min[0] + rect.size()[0] * 0.4,
            rect.min[1] + rect.size()[1] * 0.3,
        ];
        let value = |scene: &Scene| {
            let place = &scene.panes()[0].place;
            place.value(Side::Left, at.map(f64::from))
        };
        let is_changed = view.zoom(&chart, &layout, 0, (&AxisSide::ALL, at), 2.0);
        let after = shown(&mut layout, &chart, size, &view);
        assert_eq!(is_changed, !view.is_whole(), "{name}");
        assert_eq!(check(&chart, &after), [], "{name}");
        if !is_changed {
            assert_eq!(before, after, "{name}");
            continue;
        }
        // the gutters may have grown by a number's width
        if after.panes()[0].rect == rect {
            let place = &after.panes()[0].place;
            let now = place.px(Side::Left, value(&before).unwrap()).unwrap();
            for (at, now) in at.into_iter().zip(now) {
                assert!((f64::from(at) - now).abs() < 0.1, "{name}: {at} to {now}");
            }
        }
        view.zoom(&chart, &layout, 0, (&AxisSide::ALL, at), 0.01);
        assert!(view.is_whole(), "{name}: out as far as it goes");
    }
}

#[test]
fn a_view_never_leaves_the_chart() {
    let chart = one(noise, 1_000);
    let mut layout = Layout::new();
    let mut view = View::default();
    shown(&mut layout, &chart, SIZE, &view);
    assert!(!view.pan(&chart, &layout, 0, [50.0, 0.0]), "all is shown");
    let rect = layout.scene().panes()[0].rect;
    view.zoom(
        &chart,
        &layout,
        0,
        (&[AxisSide::Across], rect.middle()),
        4.0,
    );
    let part = view.part(&chart, 0, AxisSide::Across).unwrap();
    assert!((part.hi() - part.lo() - 999.0 / 4.0).abs() < 0.01);
    assert_eq!(view.part(&chart, 0, AxisSide::Up), None);
    shown(&mut layout, &chart, SIZE, &view);
    // far more to the right than there is
    assert!(view.pan(&chart, &layout, 0, [10_000.0, 0.0]));
    let part = view.part(&chart, 0, AxisSide::Across).unwrap();
    assert!(part.lo().abs() < 1e-9 && (part.hi() - 249.75).abs() < 0.01);
    for _ in 0..200 {
        shown(&mut layout, &chart, SIZE, &view);
        view.zoom(
            &chart,
            &layout,
            0,
            (&[AxisSide::Across], rect.middle()),
            2.0,
        );
    }
    let scene = shown(&mut layout, &chart, SIZE, &view);
    assert_eq!(check(&chart, &scene), [], "as close as numbers go");
}

#[test]
fn panes_in_line_and_square_ones_zoom_together() {
    let chart = fit();
    let mut layout = Layout::new();
    let mut view = View::default();
    shown(&mut layout, &chart, SIZE, &view);
    let at = layout.scene().panes()[1].rect.middle();
    view.zoom(&chart, &layout, 1, (&[AxisSide::Across], at), 2.0);
    let part = view.part(&chart, 0, AxisSide::Across);
    assert!(part.is_some(), "the pane above owns the axis");
    assert_eq!(part, view.part(&chart, 1, AxisSide::Across));

    let mut chart = one(|i| i as f64, 100);
    let ve_chart::Plane::Xy(xy) = &mut chart.panes[0].plane else {
        unreachable!("a plane at a right angle")
    };
    xy.square = true;
    let mut view = View::default();
    shown(&mut layout, &chart, SIZE, &view);
    let at = layout.scene().panes()[0].rect.middle();
    view.zoom(&chart, &layout, 0, (&[AxisSide::Up], at), 3.0);
    let scene = shown(&mut layout, &chart, SIZE, &view);
    let place = &scene.panes()[0].place;
    let px = |v: f64| place.px(Side::Left, [v, v]).unwrap();
    let (a, b) = (px(40.0), px(60.0));
    assert!(((b[0] - a[0]) - (a[1] - b[1])).abs() < 1e-6, "still square");
}

#[test]
fn a_box_shows_what_it_was_drawn_about() {
    let chart = one(|i| (1u64 << i) as f64, 20);
    for scale in [Scale::Linear, Scale::Log] {
        let mut chart = chart.clone();
        let ve_chart::Plane::Xy(xy) = &mut chart.panes[0].plane else {
            unreachable!("a plane at a right angle")
        };
        xy.y = Axis::new("Level", "V").scale(scale).into();
        let mut layout = Layout::new();
        let mut view = View::default();
        let scene = shown(&mut layout, &chart, SIZE, &view);
        let place = &scene.panes()[0].place;
        let rect = ve_chart::Rect {
            min: [200.0, 80.0],
            max: [350.0, 160.0],
        };
        let corners = [[200.0, 160.0], [350.0, 80.0]].map(|p| place.value(Side::Left, p).unwrap());
        assert!(view.zoom_to(&chart, &layout, 0, rect));
        let parts = [AxisSide::Across, AxisSide::Up].map(|s| view.part(&chart, 0, s).unwrap());
        for (i, part) in parts.iter().enumerate() {
            assert!((part.lo() / corners[0][i] - 1.0).abs() < 1e-9, "{scale:?}");
            assert!((part.hi() / corners[1][i] - 1.0).abs() < 1e-9, "{scale:?}");
        }
    }
}

#[test]
fn the_fine_lines_go_when_the_view_says_so() {
    let chart = one(noise, 100);
    let count = |fine_lines| {
        let mut view = View::default();
        view.fine_lines = fine_lines;
        let scene = shown(&mut Layout::new(), &chart, SIZE, &view);
        let is_fine = |s: &&ve_chart::Shape| s.part == Part::Grid(Weight::Fine);
        scene.shapes().iter().filter(is_fine).count()
    };
    assert_eq!([None, Some(true), Some(false)].map(count), [1, 1, 0]);
}

#[test]
fn a_keyboard_walks_a_million_points_by_pixel_and_by_row() {
    let len = 1_000_000;
    let chart = one(noise, len);
    let scene = shown(&mut Layout::new(), &chart, SIZE, View::WHOLE);
    let from = start(&chart, &scene).unwrap();
    assert!(from.row.unwrap().abs_diff(len / 2) < 2_000);
    let next = step(&chart, &scene, &from, Way::Right, 1.0).unwrap();
    assert!((next.at[0] - from.at[0] - 1.0).abs() < 0.01);
    let back = step(&chart, &scene, &next, Way::Left, 1.0).unwrap();
    assert!(back.row.unwrap().abs_diff(from.row.unwrap()) <= 1);
    let row = step(&chart, &scene, &from, Way::Right, 0.0).unwrap();
    assert_eq!(row.row, from.row.map(|r| r + 1));
    let row = step(&chart, &scene, &from, Way::Left, 0.0).unwrap();
    assert_eq!(row.row, from.row.map(|r| r - 1));
    let end = step(&chart, &scene, &from, Way::Right, 5_000.0).unwrap();
    assert_eq!(end.row, Some(len - 1));
    assert_eq!(step(&chart, &scene, &end, Way::Right, 1.0), None);
}

#[test]
fn of_marks_on_each_other_each_is_read_once() {
    let mut chart = one(|_| 1.0, 9);
    let line = chart.panes[0].layers[0].clone();
    chart.panes[0].layers.extend([line.clone(), line]);
    let scene = shown(&mut Layout::new(), &chart, SIZE, View::WHOLE);
    let mut at = mark_at(&chart, &scene, [0, 0], 4).unwrap();
    for (way, layers) in [(Way::Up, [1, 2]), (Way::Down, [1, 0])] {
        for layer in layers {
            at = step(&chart, &scene, &at, way, 1.0).unwrap();
            assert_eq!((at.layer, at.row), (layer, Some(4)), "{way:?}");
        }
        assert_eq!(step(&chart, &scene, &at, way, 1.0), None, "{way:?}");
    }
}

#[test]
fn every_chart_is_read_from_end_to_end() {
    for (name, chart, size) in all() {
        let scene = shown(&mut Layout::new(), &chart, size, View::WHOLE);
        let Some(mut at) = start(&chart, &scene) else {
            assert!(
                chart
                    .panes
                    .iter()
                    .flat_map(|p| &p.layers)
                    .all(|l| l.mark.rows() == 0),
                "{name}"
            );
            continue;
        };
        for way in [Way::Left, Way::Right, Way::Up, Way::Down] {
            let mut steps = 0;
            while let Some(next) = step(&chart, &scene, &at, way, 1.0) {
                let mark = |hit: &Hit| (hit.pane, hit.layer, hit.row);
                assert_ne!(mark(&next), mark(&at), "{name} {way:?}");
                at = next;
                steps += 1;
                assert!(steps < 5_000, "{name} {way:?} has an end");
            }
        }
    }
}

#[test]
fn arrows_change_the_layer_and_the_pane() {
    let chart = fit();
    let scene = shown(&mut Layout::new(), &chart, [600.0, 400.0], View::WHOLE);
    let mut at = start(&chart, &scene).unwrap();
    while let Some(next) = step(&chart, &scene, &at, Way::Down, 1.0) {
        assert!(next.at[1] >= at.at[1]);
        at = next;
    }
    assert_eq!(at.pane, 1, "the residuals lie below");
}

#[test]
fn peaks_are_found_in_a_few_points_and_in_a_million() {
    for len in [500usize, 1_000_000] {
        // three bells on noise, the middle one the lowest
        let bell =
            |x: f64, at: f64, high: f64| high * libm::exp(-((x - at) / 0.02) * ((x - at) / 0.02));
        let y = |i: usize| {
            let x = i as f64 / len as f64;
            bell(x, 0.2, 5.0) + bell(x, 0.5, 1.0) + bell(x, 0.8, 4.0) + noise(i) * 0.02
        };
        let chart = one(y, len);
        let scene = shown(&mut Layout::new(), &chart, SIZE, View::WHOLE);
        let found = peaks(&chart, &scene, [0, 0]);
        let near: Vec<f64> = found
            .iter()
            .map(|r| (*r as f64 / len as f64 * 10.0).round() / 10.0)
            .collect();
        assert_eq!(near, [0.2, 0.5, 0.8], "{len}: {found:?}");
        let from = mark_at(&chart, &scene, [0, 0], len / 3).unwrap();
        let next = |is_right| next_peak(&chart, &scene, &from, is_right).and_then(|h| h.row);
        assert_eq!(next(true), Some(found[1]));
        assert_eq!(next(false), Some(found[0]));
    }
}

#[test]
fn faults_are_visited_in_order() {
    let mut chart = one(|_| 0.0, 100);
    let fault = |x: &[f64]| {
        let s = Series::new(x.to_vec(), vec![0.0; x.len()]).unwrap();
        Layer::new("late", Mark::Points(s), Look::role(Role::Fault))
    };
    chart.panes[0]
        .layers
        .extend([fault(&[70.0, 10.0]), fault(&[30.0, 90.0])]);
    let scene = shown(&mut Layout::new(), &chart, SIZE, View::WHOLE);
    let mut at = mark_at(&chart, &scene, [0, 0], 0).unwrap();
    let mut walk = |is_right| {
        let mut out = Vec::new();
        while let Some(next) = next_fault(&chart, &scene, &at, is_right) {
            out.push(next.values[0]);
            at = next;
        }
        out
    };
    assert_eq!(walk(true), [10.0, 30.0, 70.0, 90.0]);
    assert_eq!(walk(false), [70.0, 30.0, 10.0]);
}

#[test]
fn a_view_follows_the_reading() {
    let chart = one(noise, 1_000);
    let mut layout = Layout::new();
    let mut view = View::default();
    shown(&mut layout, &chart, SIZE, &view);
    let at = layout.scene().panes()[0].rect.middle();
    view.zoom(&chart, &layout, 0, (&[AxisSide::Across], at), 10.0);
    let scene = shown(&mut layout, &chart, SIZE, &view);
    let hit = mark_at(&chart, &scene, [0, 0], 900).unwrap();
    assert!(!scene.panes()[0].rect.holds(hit.at));
    assert!(view.follow(&chart, &layout, 0, hit.at));
    let scene = shown(&mut layout, &chart, SIZE, &view);
    let hit = mark_at(&chart, &scene, [0, 0], 900).unwrap();
    assert!(scene.panes()[0].rect.holds(hit.at));
}

#[test]
fn a_line_to_a_name_does_not_run_along_an_error() {
    let mut chart = maps();
    let s = Series::new(even(0.0, 1.0, 12), vec![5.0; 12])
        .and_then(|s| s.measured(Error::Same(3.0)))
        .unwrap();
    let names = (0..12).map(|i| Name::new([f64::from(i), 5.0], "a long name"));
    let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
    let look = Look::series(0).unnamed();
    chart.panes = vec![Pane::new(
        plane,
        [
            Layer::new("a", Mark::Points(s), look),
            Layer::new("b", Mark::Names(names.collect()), Look::series(1)),
        ],
    )];
    let scene = shown(&mut Layout::new(), &chart, SIZE, View::WHOLE);
    for shape in scene.shapes().iter().filter(|s| s.part == Part::Name(1)) {
        if let ve_chart::Form::Segments { points, .. } = &shape.form {
            let [a, b] = [0, 1].map(|i| scene.points(*points)[i]);
            assert!(
                (a[0] - b[0]).abs() > 2.0 || (a[1] - b[1]).abs() < 12.0,
                "{a:?} to {b:?}"
            );
        }
    }
}

#[test]
fn an_open_view_goes_past_the_data_and_back() {
    let chart = one(|i| i as f64, 11);
    let mut layout = Layout::new();
    let mut view = View::open();
    let span = |scene: &Scene| match &scene.panes()[0].place {
        ve_chart::Place::Xy { x, .. } => [x.span().lo(), x.span().hi()],
        _ => unreachable!("two axes"),
    };
    let before = shown(&mut layout, &chart, SIZE, &view);
    let whole = span(&before);
    let middle = before.panes()[0].rect.middle();
    assert!(view.zoom(&chart, &layout, 0, (&AxisSide::ALL, middle), 0.5));
    let after = span(&shown(&mut layout, &chart, SIZE, &view));
    assert!(
        (after[0] + 5.0).abs() < 1e-6 && (after[1] - 15.0).abs() < 1e-6,
        "{after:?}"
    );
    assert!(view.pan(&chart, &layout, 0, [-10_000.0, 0.0]));
    assert!(span(&shown(&mut layout, &chart, SIZE, &view))[0] > 11.0);
    // it ends while the ends of the axis still differ
    for _ in 0..200 {
        view.zoom(&chart, &layout, 0, (&AxisSide::ALL, middle), 2.0);
        let [lo, hi] = span(&shown(&mut layout, &chart, SIZE, &view));
        assert!(lo < hi);
    }
    view.show_whole();
    assert_eq!(span(&shown(&mut layout, &chart, SIZE, &view)), whole);
}

#[test]
fn names_here_and_there_stand_at_their_values() {
    let names = (0..5_000).map(|i| (f64::from(i) * 2_000.0 + 1.0, format!("row {i}")));
    let axis = Axis::of_names_at("Row", names).over(ve_chart::Span::new(0.5, 1e7 + 0.5).unwrap());
    let y: ve_chart::Column = (0..100).map(f64::from).collect();
    let line = Mark::Line(Series::new(even(1.0, 1e5, 100), y).unwrap());
    let plane = Xy::new(axis, Axis::new("Level", "V"));
    let layers = [Layer::new("a", line, Look::series(0))];
    let chart = Chart::new([Pane::new(plane, layers)]);
    let mut layout = Layout::new();
    let mut view = View::default();
    let numbers = |scene: &Scene| {
        let below = Part::Number(ve_chart::Edge::Below);
        let texts = scene.texts().filter(|(s, _)| s.part == below);
        let all = texts.map(|(_, t)| (scene.text(t.run).to_owned(), t.at[0]));
        all.collect::<Vec<_>>()
    };
    let scene = shown(&mut layout, &chart, SIZE, &view);
    assert_eq!(check(&chart, &scene), []);
    let whole = numbers(&scene);
    assert!((2..=24).contains(&whole.len()), "{whole:?}");
    let part = ve_chart::Span::new(3_990_000.0, 4_010_002.0);
    view.show(&chart, 0, AxisSide::Across, part);
    let scene = shown(&mut layout, &chart, SIZE, &view);
    let near = numbers(&scene);
    assert_eq!(near[0].0, "row 1995");
    let place = &scene.panes()[0].place;
    let at = place.px(Side::Left, [3_990_001.0, 0.0]).unwrap()[0];
    assert!((at - f64::from(near[0].1)).abs() < 30.0);
}
