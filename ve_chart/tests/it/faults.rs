//! Faults planted into good scenes: the checker finds each.

use ve_chart::{
    Axis, Cells, Chart, Dash, Edge, Fault, Form, Ink, Layer, Look, Mark, Pane, Part, Role, Scene,
    Series, Stroke, Symbol, Text, Xy, check,
};

use crate::charts::{data_plot, even, histogram, lay_out, series};

/// The faults of the Data plot with something added.
fn planted(plant: impl FnOnce(&mut Scene)) -> Vec<Fault> {
    let chart = data_plot();
    let mut scene = lay_out(&chart, [640.0, 360.0]);
    assert_eq!(check(&chart, &scene), []);
    plant(&mut scene);
    check(&chart, &scene)
}

fn write(scene: &mut Scene, part: Part, text: &str, at: [f32; 2]) {
    let run = scene.add_text(text);
    let text = Text {
        at,
        run,
        size: 12.0,
        width: 30.0,
        ink: Ink::Text,
        halo: false,
    };
    scene.add(0, part, Form::Text(text));
}

fn line(ink: Ink) -> Stroke {
    Stroke {
        ink,
        width: 1.0,
        dash: Dash::Solid,
    }
}

#[test]
fn numbers() {
    let below = Part::Number(Edge::Below);
    let found = planted(|s| write(s, below, "1 kHz", [120.0, 350.0]));
    assert_eq!(
        found,
        [Fault::SameNumber {
            pane: 0,
            edge: Edge::Below,
            text: "1 kHz".into()
        }]
    );
    let found = planted(|s| write(s, Part::Number(Edge::Left), "0.2e6", [16.0, 344.0]));
    assert!(found.contains(&Fault::RawNumber {
        pane: 0,
        text: "0.2e6".into()
    }));
    let found = planted(|s| write(s, Part::Number(Edge::Left), "900 mdB", [16.0, 344.0]));
    assert!(found.contains(&Fault::MixedUnits {
        pane: 0,
        edge: Edge::Left
    }));
    let found = planted(|s| write(s, Part::Number(Edge::Above), "7", [320.0, 8.0]));
    assert_eq!(
        found,
        [Fault::FewNumbers {
            pane: 0,
            edge: Edge::Above,
            count: 1
        }]
    );
}

#[test]
fn one_name_is_enough_for_an_axis_of_names() {
    let plane = Xy::new(Axis::of_names("Phase", ["alpha"]), Axis::new("Share", ""));
    let points = Series::new(vec![0.0, 0.0], vec![0.2, 0.7]).unwrap();
    let layer = Layer::new("samples", Mark::Points(points), Look::series(0));
    let chart = Chart::new([Pane::new(plane, [layer])]);
    assert_eq!(check(&chart, &lay_out(&chart, [320.0, 240.0])), []);
}

#[test]
fn an_axis_without_its_unit() {
    // the chart says volts, the scene was laid out without them
    let chart = |unit: &str| {
        let s = series(even(0.0, 1.0, 9), |x| x);
        let line = Layer::new("a", Mark::Line(s), Look::series(0));
        Chart::new([Pane::new(
            Xy::new(Axis::new("Time", "s"), Axis::new("Level", unit)),
            [line],
        )])
    };
    let scene = lay_out(&chart(""), [400.0, 300.0]);
    assert_eq!(
        check(&chart("V"), &scene),
        [Fault::NoUnit {
            pane: 0,
            edge: Edge::Left,
            unit: "V".into()
        }]
    );
}

#[test]
fn texts() {
    let found = planted(|s| {
        write(s, Part::Name(0), "one", [300.0, 200.0]);
        write(s, Part::Name(0), "two", [310.0, 204.0]);
    });
    assert_eq!(
        found,
        [Fault::Overlap {
            a: "one".into(),
            b: "two".into()
        }]
    );
    let found = planted(|s| write(s, Part::Name(0), "far", [636.0, 200.0]));
    assert_eq!(found, [Fault::Outside { text: "far".into() }]);
}

#[test]
fn a_line_over_a_gap_and_a_gap_untold() {
    let found = planted(|s| {
        let [a, b] = [s.panes()[0].rect.min, s.panes()[0].rect.max];
        let points = s.add_points([a, b]);
        let stroke = line(Ink::Role(Role::Series(0)));
        s.add(0, Part::Layer(0), Form::Line { points, stroke });
    });
    assert_eq!(found, [Fault::CrossesGap { pane: 0, layer: 0 }]);
    // the scene of the chart without its gaps, asked against the one with them
    let chart = data_plot();
    let mut whole = chart.clone();
    for layer in &mut whole.panes[0].layers {
        if let Mark::Line(s) | Mark::Points(s) = &mut layer.mark {
            let column = |i: usize| {
                (0..s.len())
                    .map(|r| s.point(r)[i])
                    .collect::<ve_chart::Column>()
            };
            *s = Series::new(column(0), column(1)).unwrap();
        }
    }
    let found = check(&chart, &lay_out(&whole, [640.0, 360.0]));
    assert!(found.contains(&Fault::CrossesGap { pane: 0, layer: 0 }));
    assert!(found.contains(&Fault::UntoldGap {
        pane: 0,
        layer: 0,
        gap: 1
    }));
}

#[test]
fn looks_that_only_colour_tells_apart() {
    let s = |k: f64| series(even(0.0, 1.0, 9), move |x| x * k);
    let chart = |named: bool, dash: Dash| {
        let look = |n: u8| {
            let look = Look::series(n);
            if named { look } else { look.unnamed() }
        };
        let layers = [
            Layer::new("a", Mark::Line(s(1.0)), look(0)),
            Layer::new("b", Mark::Line(s(2.0)), look(1).dash(dash)),
        ];
        Chart::new([Pane::new(
            Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V")),
            layers,
        )])
    };
    let faults = |chart: &Chart| check(chart, &lay_out(chart, [400.0, 300.0]));
    let same = Fault::SameLook {
        pane: 0,
        layers: [0, 1],
    };
    assert_eq!(faults(&chart(false, Dash::Solid)), [same]);
    assert_eq!(faults(&chart(true, Dash::Solid)), []);
    assert_eq!(faults(&chart(false, Dash::Dashed)), []);
    // a name that is neither drawn nor listed
    let named = chart(true, Dash::Solid);
    let scene = lay_out(&chart(false, Dash::Solid), [400.0, 300.0]);
    assert!(check(&named, &scene).contains(&Fault::LostName { pane: 0, layer: 1 }));
}

#[test]
fn one_bar_of_colours_for_two_scales() {
    let cells = |high: f64| {
        let heat = Axis::new("Hits", "counts");
        let cells = Cells::new(even(0.0, 1.0, 3), even(0.0, 1.0, 2), vec![1.0, high], heat);
        let mark = Mark::Cells {
            cells: cells.unwrap(),
            written: false,
        };
        Layer::new("", mark, Look::series(0))
    };
    let of = |high: f64| {
        let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
        let chart = Chart::new([Pane::new(plane, [cells(5.0), cells(high)])]);
        check(&chart, &lay_out(&chart, [400.0, 300.0]))
    };
    assert!(of(500.0).contains(&Fault::TwoHeats { pane: 0 }));
    assert!(!of(5.0).contains(&Fault::TwoHeats { pane: 0 }));
}

#[test]
fn points_past_the_pixels_and_places_past_all_numbers() {
    let found = planted(|s| {
        let points = s.add_points((0..300_000).map(|i| [100.0 + (i % 400) as f32, 100.0]));
        let ink = Ink::Role(Role::Series(0));
        let symbol = Symbol::Dot;
        s.add(
            0,
            Part::Layer(1),
            Form::Symbols {
                points,
                symbol,
                size: 3.0,
                ink,
            },
        );
    });
    assert!(
        matches!(
            found[..],
            [Fault::TooManyPoints {
                pane: 0,
                layer: 1,
                ..
            }]
        ),
        "{found:?}"
    );
    let found = planted(|s| {
        let points = s.add_points([[f32::NAN, 1.0], [2.0, 1.0]]);
        let stroke = line(Ink::Frame);
        s.add(0, Part::Frame, Form::Segments { points, stroke });
    });
    assert_eq!(found, [Fault::NotFinite { part: Part::Frame }]);
}

#[test]
fn a_fault_says_what_it_is() {
    let chart = histogram();
    let mut scene = lay_out(&chart, [640.0, 320.0]);
    write(&mut scene, Part::Number(Edge::Below), "0", [10.0, 310.0]);
    let found = check(&chart, &scene);
    assert_eq!(
        found[0].to_string(),
        "pane 0: \"0\" twice on the axis Below"
    );
}
