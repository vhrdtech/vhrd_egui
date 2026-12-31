//! The axes: lines with an arrowhead, names level at it, the ruler's ticks, two rows for time, and the tag.

use ve_chart::{
    Axis, AxisPart, AxisPlace, AxisSide, Canvas, Chart, Edge, Form, Ink, Layer, Layout, LineAtZero,
    Look, Mark, NameFit, NameRoom, Pane, Part, Place, Rect, Scale, Scene, Side, TimeOrigin, View,
    Words, Xy, check,
};

use crate::charts::{all, even, four_quarters, lay_out, series, span, trace_and_values, two_sides};

const SIZE: [f32; 2] = [600.0, 300.0];
const UP: AxisPart = AxisPart::Axis(AxisSide::Up);
const ACROSS: AxisPart = AxisPart::Axis(AxisSide::Across);
const RIGHT: AxisPart = AxisPart::Axis(AxisSide::Right);

fn chart(x: Axis, y: Axis) -> Chart {
    let line = Mark::Line(series(even(0.0, 1.0, 101), |x| x));
    Chart::new([Pane::new(
        Xy::new(x, y),
        [Layer::new("a", line, Look::series(0))],
    )])
}

/// A chart whose values up go from `lo` to `hi`.
fn between(lo: f64, hi: f64) -> Chart {
    chart(
        Axis::new("Time", "s"),
        Axis::new("Level", "V").over(span(lo, hi)),
    )
}

/// The line of an axis from its start to its end, and the tip of its arrowhead.
fn shaft(scene: &Scene, edge: Edge) -> ([[f32; 2]; 2], Option<[f32; 2]>) {
    let mut forms = scene.shapes().iter().filter(|s| s.part == Part::Axis(edge));
    let line = forms.find_map(|s| match &s.form {
        Form::Line { points, .. } => scene.points(*points).try_into().ok(),
        _ => None,
    });
    let tip = scene.shapes().iter().find_map(|s| match &s.form {
        Form::Fill { points, .. } if s.part == Part::Axis(edge) => Some(scene.points(*points)[0]),
        _ => None,
    });
    (line.unwrap(), tip)
}

fn axis(scene: &Scene, of: AxisPart) -> AxisPlace {
    *scene.axes().iter().find(|a| a.of == of).unwrap()
}

fn texts(scene: &Scene, part: Part) -> Vec<(&str, Rect)> {
    let of = scene.texts().filter(|(s, _)| s.part == part);
    of.map(|(_, t)| (scene.text(t.run), t.rect())).collect()
}

fn words_of(scene: &Scene, part: Part) -> Vec<&str> {
    texts(scene, part).into_iter().map(|(t, _)| t).collect()
}

fn with<'a>(size: [f32; 2], words: &'a Words, room: NameRoom, fit: NameFit) -> Canvas<'a> {
    let mut canvas = Canvas::new(size, words);
    canvas.name_room = room;
    canvas.name_fit = fit;
    canvas
}

#[test]
fn an_axis_leaves_the_plot_and_ends_in_an_arrowhead() {
    let scene = lay_out(&between(0.0, 1.0), SIZE);
    let plot = scene.panes()[0].rect;
    let (line, tip) = shaft(&scene, Edge::Left);
    assert_eq!(line[0], [plot.min[0], plot.max[1]]);
    assert_eq!(tip, Some([plot.min[0], plot.min[1] - 13.0]));
    assert_eq!(
        line[1][1],
        plot.min[1] - 8.0,
        "the line ends inside the head"
    );
    let (_, tip) = shaft(&scene, Edge::Below);
    assert_eq!(tip, Some([plot.max[0] + 13.0, plot.max[1]]));
    // the sides without an axis are closed by a line as faint as the grid
    let mut frames = scene.shapes().iter().filter(|s| s.part == Part::Frame);
    let Some(Form::Segments { points, stroke }) = frames.next().map(|s| &s.form) else {
        panic!("no closing lines");
    };
    assert_eq!(stroke.ink, Ink::Grid(ve_chart::Weight::Main));
    assert_eq!(scene.points(*points).len(), 4, "the top and the right");
    assert_eq!(frames.count(), 0);
}

#[test]
fn an_arrow_points_to_where_the_values_grow() {
    let scene = lay_out(&two_sides(), [520.0, 300.0]);
    let plot = scene.panes()[0].rect;
    let tip = |edge| shaft(&scene, edge).1.unwrap();
    assert!(tip(Edge::Left)[1] < plot.min[1], "up");
    assert!(tip(Edge::Right)[1] > plot.max[1], "a reversed one down");
    assert!(
        tip(Edge::Below)[0] < plot.min[0],
        "a reversed one to the left"
    );
    // names stand in no order of size
    let scene = lay_out(&crate::charts::ladder(), [760.0, 300.0]);
    assert_eq!(shaft(&scene, Edge::Left).1, None);
}

#[test]
fn the_line_across_stands_at_0_where_values_go_both_ways() {
    let base = |chart: &Chart, view: &View, layout: &mut Layout| {
        let words = Words::default();
        let canvas = Canvas {
            view,
            ..Canvas::new(SIZE, &words)
        };
        let scene = layout.update(chart, &canvas).unwrap();
        let [_, end] = shaft(scene, Edge::Below).0;
        let numbers = texts(scene, Part::Number(Edge::Below));
        assert!(
            numbers
                .iter()
                .all(|(_, r)| r.min[1] > scene.panes()[0].rect.max[1])
        );
        end[1] != scene.panes()[0].rect.max[1]
    };
    let is_at_zero = |chart: &Chart| base(chart, View::WHOLE, &mut Layout::new());
    assert!(is_at_zero(&between(-1.0, 1.0)));
    assert!(is_at_zero(&between(-0.5, 1.0)));
    assert!(!is_at_zero(&between(-0.2, 1.0)), "hardly ever below");
    assert!(!is_at_zero(&between(1.0, 2.0)), "0 is not shown");
    let set = |at| {
        let level = Axis::new("Level", "V").over(span(-0.2, 1.0));
        chart(Axis::new("Time", "s"), level.line_at_zero(at))
    };
    assert!(is_at_zero(&set(LineAtZero::On)));
    let off = Axis::new("Level", "V")
        .over(span(-1.0, 1.0))
        .line_at_zero(LineAtZero::Off);
    assert!(!is_at_zero(&chart(Axis::new("Time", "s"), off)));
    // values that change a little do not move it back and forth
    let mut layout = Layout::new();
    let mut follow = |lo| base(&between(lo, 1.0), View::WHOLE, &mut layout);
    assert_eq!(
        [-0.45, -0.55, -0.45, -0.35, -0.45].map(&mut follow),
        [false, true, true, false, false]
    );
}

#[test]
fn the_line_up_stands_at_0_only_where_it_is_asked_to() {
    let line_x = |scene: &Scene| shaft(scene, Edge::Left).0[0][0];
    let scene = lay_out(&four_quarters(), SIZE);
    let plot = scene.panes()[0].rect;
    assert!((line_x(&scene) - plot.middle()[0]).abs() < 1.0);
    assert!(
        texts(&scene, Part::Number(Edge::Left))
            .iter()
            .all(|(_, r)| r.max[0] < plot.min[0])
    );
    let name = axis(&scene, UP).name.unwrap();
    assert_eq!(name.min[0], line_x(&scene) + 9.0, "its name goes with it");
    let mut chart = four_quarters();
    if let ve_chart::Plane::Xy(xy) = &mut chart.panes[0].plane
        && let ve_chart::AxisOf::Own(x) = &mut xy.x
    {
        x.line_at_zero = LineAtZero::Auto;
    }
    let scene = lay_out(&chart, SIZE);
    assert_eq!(line_x(&scene), scene.panes()[0].rect.min[0]);
}

#[test]
fn two_names_share_their_row_and_a_cut_one_keeps_its_unit() {
    let scene = lay_out(&two_sides(), [520.0, 300.0]);
    let (left, right) = (axis(&scene, UP), axis(&scene, RIGHT));
    let [a, b] = [left, right].map(|a| a.name.unwrap());
    assert_eq!([a.min[1], a.max[1]], [b.min[1], b.max[1]]);
    assert!(a.max[0] < b.min[0]);
    assert!(!left.is_cut, "the shorter one is whole");
    assert!(right.is_cut);
    assert_eq!(
        scene.text(right.whole),
        "Depth under the surface of the lake, km"
    );
    let drawn = words_of(&scene, Part::Title(Edge::Right));
    assert!(drawn[0].ends_with("…, km"), "{drawn:?}");
    assert!(
        scene.left_out().is_empty(),
        "the tooltip of the axis tells it, no list"
    );
}

#[test]
fn in_print_a_name_breaks_and_is_never_cut() {
    let words = Words::default();
    let long = "The current of the solar panel on the roof of the boat house by the lake";
    let make = |[w, h]: [f32; 2]| {
        let y = Axis::new(long, "mA");
        let chart = chart(Axis::new(long, "s"), y);
        let canvas = with([w, h], &words, NameRoom::default(), NameFit::Whole);
        let scene = Layout::new().update(&chart, &canvas).unwrap().clone();
        assert_eq!(check(&chart, &scene), []);
        scene
    };
    for size in [[600.0, 300.0], [420.0, 300.0], [260.0, 300.0]] {
        let scene = make(size);
        assert_eq!(scene.left_out(), [], "{size:?}");
        for (edge, unit) in [(Edge::Left, "mA"), (Edge::Below, "s")] {
            let lines = words_of(&scene, Part::Title(edge));
            assert_eq!(lines.join(" "), format!("{long}, {unit}"), "{size:?}");
        }
        assert!(scene.axes().iter().all(|a| !a.is_cut));
    }
    assert!(words_of(&make([260.0, 300.0]), Part::Title(Edge::Left)).len() > 1);
}

#[test]
fn a_number_gives_way_to_a_name_and_an_arrow() {
    let scene = lay_out(&two_sides(), [520.0, 300.0]);
    let name = axis(&scene, ACROSS).name.unwrap();
    let numbers = texts(&scene, Part::Number(Edge::Below));
    assert!(numbers.len() >= 2);
    assert!(numbers.iter().all(|(_, r)| r.min[0] >= name.max[0] + 9.0));
    // the 0 of the axis at the right is where the arrow across leaves the plot
    let right = Axis::new("Heat", "W").over(span(0.0, 8.0));
    let mut chart = between(0.0, 1.0);
    if let ve_chart::Plane::Xy(xy) = &mut chart.panes[0].plane {
        xy.right = Some(right);
    }
    let scene = lay_out(&chart, SIZE);
    let plot = scene.panes()[0].rect;
    let gaps = texts(&scene, Part::Number(Edge::Right));
    let gap = |text: &str| {
        let (_, rect) = gaps.iter().find(|(t, _)| *t == text).unwrap();
        rect.min[0] - plot.max[0]
    };
    assert_eq!((gap("0").round(), gap("4").round()), (17.0, 6.0));
}

#[test]
fn a_small_picture_leaves_out_names_before_numbers() {
    let words = Words::default();
    let chart = |x: &str| chart(Axis::new(x, "s"), Axis::new("Level", "V"));
    let scene = lay_out(&chart("The time since the start"), [120.0, 110.0]);
    let across = axis(&scene, ACROSS);
    assert_eq!(across.name, None);
    assert!(across.is_cut);
    assert_eq!(scene.text(across.whole), "The time since the start, s");
    assert!(words_of(&scene, Part::Number(Edge::Below)).len() >= 2);
    assert_eq!(scene.left_out(), []);
    let scene = Layout::new()
        .update(&chart("Time"), &Canvas::new([200.0, 120.0], &words))
        .unwrap()
        .clone();
    let tip = shaft(&scene, Edge::Left).1.unwrap();
    assert_eq!(
        scene.panes()[0].rect.min[1] - tip[1],
        9.75,
        "a smaller arrow"
    );
}

#[test]
fn a_caller_has_room_beside_the_names() {
    let words = Words::default();
    let mut room = NameRoom::default();
    room.before_left = 20.0;
    room.after = 11.0;
    room.free_right = 80.0;
    let canvas = with(SIZE, &words, room, NameFit::Cut);
    let scene = Layout::new()
        .update(&between(0.0, 1.0), &canvas)
        .unwrap()
        .clone();
    let plot = scene.panes()[0].rect;
    let name = axis(&scene, UP).name.unwrap();
    let (_, text) = texts(&scene, Part::Title(Edge::Left))[0];
    assert_eq!(text.min[0] - name.min[0], 20.0);
    assert!((name.max[0] - text.max[0] - 11.0).abs() < 0.01);
    let free = axis(&scene, RIGHT);
    assert!(free.is_free);
    let spot = free.name.unwrap();
    assert_eq!(
        [spot.min[0], spot.max[0]],
        [plot.max[0] - 80.0, plot.max[0]]
    );
    assert_eq!([spot.min[1], spot.max[1]], [name.min[1], name.max[1]]);
    // a chart with an axis there has no free place
    let scene = Layout::new().update(&two_sides(), &canvas).unwrap().clone();
    assert!(!axis(&scene, RIGHT).is_free);
}

#[test]
fn every_axis_tells_where_it_is() {
    for (name, chart, size) in all() {
        let scene = lay_out(&chart, size);
        for spot in scene.axes() {
            let edges = match spot.of {
                UP => Edge::Left,
                ACROSS => Edge::Below,
                AxisPart::Second(AxisSide::Across) => Edge::Above,
                _ => Edge::Right,
            };
            for (shape, text) in scene.texts().filter(|(s, _)| s.pane == spot.pane) {
                let [x, y] = text.rect().middle();
                if shape.part == Part::Number(edges) && edges != Edge::Right {
                    let r = spot.numbers;
                    let is_in = r.min[0] - 40.0 <= x
                        && x <= r.max[0] + 40.0
                        && r.min[1] - 1.0 <= y
                        && y <= r.max[1] + 1.0;
                    assert!(is_in, "{name} {:?}: {}", spot.of, scene.text(text.run));
                }
                if shape.part == Part::Title(edges) && edges != Edge::Right {
                    assert!(spot.name.unwrap().holds([x, y]), "{name} {:?}", spot.of);
                }
            }
        }
    }
}

#[test]
fn main_ticks_are_longer_than_the_fine_ones_between() {
    let scene = lay_out(&between(0.0, 1.0), SIZE);
    let plot = scene.panes()[0].rect;
    let mut lengths: Vec<(Ink, f32)> = Vec::new();
    for shape in scene
        .shapes()
        .iter()
        .filter(|s| s.part == Part::Axis(Edge::Below))
    {
        if let Form::Segments { points, stroke } = &shape.form {
            for [a, b] in scene.points(*points).as_chunks::<2>().0 {
                assert_eq!(a[1], plot.max[1], "outward from the plot");
                lengths.push((stroke.ink, b[1] - a[1]));
            }
        }
    }
    let of = |ink: Ink| {
        lengths
            .iter()
            .filter(move |(i, _)| *i == ink)
            .map(|(_, l)| *l)
    };
    let least = of(Ink::Axis).fold(f32::MAX, f32::min);
    let most = of(Ink::Frame).fold(0.0, f32::max);
    assert!(most < least, "{most} {least}");
    assert_eq!(of(Ink::Axis).count(), 6, "one at each number");
    assert!(of(Ink::Frame).count() >= 40);
}

/// Three days from 14 Oct 2026, 00:00 UTC.
fn days() -> Chart {
    let scale = Scale::Time(TimeOrigin::Calendar {
        epoch: 1_791_936_000,
    });
    let time = Axis::new("Time", "s")
        .scale(scale)
        .over(span(0.0, 3.0 * 86_400.0));
    chart(time, Axis::new("Level", "V"))
}

#[test]
fn time_has_two_rows_and_the_day_is_said_once() {
    let scene = lay_out(&days(), SIZE);
    let numbers = words_of(&scene, Part::Number(Edge::Below));
    assert_eq!(numbers[..3], ["00:00", "12:00", "00:00"]);
    let days = words_of(&scene, Part::Group(Edge::Below));
    assert_eq!(days, ["14 Oct 2026", "15 Oct 2026", "16 Oct 2026"]);
    assert_eq!(words_of(&scene, Part::Title(Edge::Below)), ["Time, UTC"]);
    assert_eq!(check(&self::days(), &scene), []);
    // a part of a day keeps its date at the start of the axis
    let mut layout = Layout::new();
    let words = Words::default();
    let mut view = View::default();
    layout
        .update(&self::days(), &Canvas::new(SIZE, &words))
        .unwrap();
    let [x, _] = layout.scene().panes()[0]
        .place
        .px(Side::Left, [90_000.0, 0.0])
        .unwrap();
    view.zoom(
        &self::days(),
        &layout,
        0,
        (&[AxisSide::Across], [x as f32, 100.0]),
        20.0,
    );
    let canvas = Canvas {
        view: &view,
        ..Canvas::new(SIZE, &words)
    };
    let scene = layout.update(&self::days(), &canvas).unwrap();
    assert!(words_of(scene, Part::Group(Edge::Below)).contains(&"15 Oct 2026"));
}

/// The tag of `of` for the pointer at `at`: its text and its place.
fn tag(
    chart: &Chart,
    size: [f32; 2],
    of: (usize, AxisPart),
    at: [f32; 2],
) -> Option<(String, Rect)> {
    let words = Words::default();
    let canvas = Canvas::new(size, &words);
    let mut layout = Layout::new();
    layout.update(chart, &canvas).unwrap();
    let mut spots = layout.scene().axes().iter();
    let spot = spots.find(|a| (a.pane, a.of) == of)?;
    let mut text = String::new();
    let rect = layout.tag((chart, &canvas), spot, at, &mut text)?;
    Some((text, rect))
}

#[test]
fn the_tag_has_the_value_at_the_pointer_as_exact_as_a_point() {
    let chart = between(0.0, 1.0);
    let scene = lay_out(&chart, SIZE);
    let plot = scene.panes()[0].rect;
    let Place::Xy { x, y, .. } = &scene.panes()[0].place else {
        panic!("a plane at a right angle");
    };
    let at = [x.px(40.0).unwrap() as f32, y.px(0.25).unwrap() as f32];
    let of = |part, at| tag(&chart, SIZE, (0, part), at);
    let (text, rect) = of(ACROSS, at).unwrap();
    assert_eq!(text, "40.0 s");
    assert!((rect.middle()[0] - at[0]).abs() < 0.01 && rect.min[1] >= plot.max[1]);
    let (text, rect) = of(UP, at).unwrap();
    assert_eq!(text, "0.250 V");
    assert!((rect.middle()[1] - at[1]).abs() < 0.01 && rect.max[0] <= plot.min[0]);
    // held to the axis, and beside its name
    let (_, rect) = of(UP, [at[0], plot.min[1] + 1.0]).unwrap();
    assert_eq!(rect.min[1], plot.min[1]);
    let name = axis(&scene, ACROSS).name.unwrap();
    let (_, rect) = of(ACROSS, [name.middle()[0], at[1]]).unwrap();
    assert!(rect.max[0] <= name.min[0]);
    assert_eq!(
        of(UP, [plot.min[0] - 5.0, at[1]]),
        None,
        "off the plot there is none"
    );
}

#[test]
fn a_tag_says_dates_decades_and_names_as_their_axes_do() {
    let middle = |chart: &Chart, part| {
        let plot = lay_out(chart, SIZE).panes()[0].rect;
        tag(chart, SIZE, (0, part), plot.middle()).unwrap().0
    };
    assert_eq!(middle(&days(), ACROSS), "15 Oct 2026 12:00 UTC");
    let log = Axis::new("Frequency", "Hz")
        .scale(Scale::Log)
        .over(span(1.0, 1e6));
    let text = middle(&chart(log, Axis::new("Level", "V")), ACROSS);
    assert!(text.ends_with(" kHz") && text.len() <= 9, "{text}");
    assert_eq!(middle(&crate::charts::ladder(), UP), "motor right");
}

#[test]
fn panes_in_line_have_the_tag_at_their_one_axis() {
    let chart = crate::charts::fit();
    let size = [640.0, 460.0];
    let scene = lay_out(&chart, size);
    let above = scene.panes()[0].rect.middle();
    let (text, rect) = tag(&chart, size, (1, ACROSS), above).unwrap();
    assert!(text.ends_with(" s"), "{text}");
    assert!(rect.min[1] > scene.panes()[1].rect.max[1]);
    assert_eq!(
        tag(&chart, size, (1, UP), above),
        None,
        "the other pane has its own values"
    );
    let other = trace_and_values();
    let size = [760.0, 300.0];
    let across = lay_out(&other, size).panes()[1].rect.middle();
    assert_eq!(tag(&other, size, (0, ACROSS), across), None);
    assert!(
        tag(&other, size, (0, UP), across).is_some(),
        "the values up are shared"
    );
}
