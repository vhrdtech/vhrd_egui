//! The axes of a chart on screen: a tag on each at the pointer, the whole of a cut name, a button of the app over a name.

use egui::{Modifiers, Pos2, Rect, Shape, Vec2, vec2};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotOptions};
use ve_chart::{
    Axis, AxisPart, AxisSide, Chart, Column, Layer, Look, Mark, NameRoom, Pane, Series, Xy,
};
use ve_chart_ui::{AxisSpot, ChartView};

struct Tile {
    chart: Chart,
    view: ChartView,
    /// A button over the name of the axis up.
    has_button: bool,
    pressed: usize,
    boxed: usize,
}

type Shows = Harness<'static, Tile>;

/// How long a pointer rests before a tooltip, in steps of a sixtieth of a second.
const REST: usize = 60;

fn chart(name: &str) -> Chart {
    let line = |by: f64| {
        let y = (0..101).map(|i| f64::from(i) * by).collect::<Column>();
        let x = Column::Even {
            start: 0.0,
            step: 1.0,
            len: 101,
        };
        Mark::Line(Series::new(x, y).expect("as many of each"))
    };
    let plane =
        Xy::new(Axis::new("Time", "s"), Axis::new(name, "V")).right(Axis::new("Temperature", "°C"));
    let layers = [
        Layer::new("level", line(0.1), Look::series(0)),
        Layer::new("heat", line(0.4), Look::series(1)).right(),
    ];
    Chart::new([Pane::new(plane, layers)])
}

fn tile(name: &str, size: Vec2) -> Shows {
    let tile = Tile {
        chart: chart(name),
        view: ChartView::new("axes").without_controls(),
        has_button: false,
        pressed: 0,
        boxed: 0,
    };
    let mut h = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 60.0)
        .with_theme(egui::Theme::Dark)
        .build_ui_state(
            |ui, tile: &mut Tile| {
                ve_theme::setup(ui.ctx());
                let r = tile.view.show(ui, &tile.chart);
                tile.boxed += usize::from(r.boxed.is_some());
                let up = AxisPart::Axis(AxisSide::Up);
                let name = tile.view.axes().find(|a| a.of == up).and_then(|a| a.name);
                if let Some(name) = name.filter(|_| tile.has_button) {
                    let button = ui.put(name, egui::Button::new("Axis menu"));
                    tile.pressed += usize::from(button.clicked());
                }
            },
            tile,
        );
    h.run_steps(5);
    h
}

fn spot(h: &Shows, side: AxisSide) -> AxisSpot {
    let mut axes = h.state().view.axes();
    axes.find(|a| a.of == AxisPart::Axis(side))
        .expect("it has this axis")
}

/// Every text painted, with where it is.
fn texts(h: &Shows) -> Vec<(String, Rect)> {
    fn of(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| of(s, out)),
            Shape::Text(t) => out.push((t.galley.text().to_owned(), t.visual_bounding_rect())),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        of(&clipped.shape, &mut out);
    }
    out
}

/// The texts painted over the numbers of an axis, with the pointer there and not without it.
fn tags(h: &Shows, still: &[(String, Rect)]) -> Vec<String> {
    let new = texts(h).into_iter().filter(|t| !still.contains(t));
    let sides = [AxisSide::Across, AxisSide::Up, AxisSide::Right];
    let numbers = sides.map(|s| spot(h, s).numbers.expand(3.0));
    new.filter(|(_, r)| numbers.iter().any(|n| n.intersects(*r)))
        .map(|(t, _)| t)
        .collect()
}

fn point(h: &mut Shows, at: Pos2) {
    h.hover_at(at);
    h.run_steps(REST);
}

fn middle(h: &Shows) -> Pos2 {
    let numbers = spot(h, AxisSide::Across).numbers;
    let up = spot(h, AxisSide::Up).numbers;
    Pos2::new(numbers.center().x, up.center().y)
}

#[test]
fn each_axis_has_a_tag_at_the_pointer_and_nothing_else_moves() {
    let mut h = tile("Level", vec2(600.0, 360.0));
    let still = texts(&h);
    let shapes = h.state().view.scene().shapes().to_vec();
    let at = middle(&h) + vec2(3.0, -30.0);
    point(&mut h, at);
    let found = tags(&h, &still);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.iter().any(|t| t.ends_with("s")), "{found:?}");
    assert_eq!(h.state().view.scene().shapes(), shapes);
    // no number is left half under a tag
    let all = texts(&h);
    let tagged: Vec<Rect> = all
        .iter()
        .filter(|t| found.contains(&t.0) && !still.contains(t))
        .map(|t| t.1)
        .collect();
    for (text, rect) in all.iter().filter(|t| still.contains(t)) {
        assert!(!tagged.iter().any(|t| t.intersects(*rect)), "{text}");
    }
    h.snapshot_options("chart_tags", &SnapshotOptions::new().max_failed_pixels(40));
    h.hover_at(Pos2::new(1.0, 1.0));
    h.run_steps(REST);
    assert_eq!(tags(&h, &still), [""; 0]);
}

#[test]
fn a_cut_name_is_whole_in_its_tooltip() {
    let name = "Voltage between the two ends of the shunt at the input of the board, averaged";
    let mut h = tile(name, vec2(420.0, 300.0));
    let up = spot(&h, AxisSide::Up);
    assert!(up.is_cut);
    let whole = h.state().view.scene().text(up.whole).to_owned();
    assert!(whole.starts_with(name) && whole.ends_with('V'), "{whole}");
    let is_shown = |h: &Shows| texts(h).iter().any(|(t, _)| *t == whole);
    assert!(!is_shown(&h));
    point(&mut h, up.name.expect("it has room").center());
    assert!(is_shown(&h));
    let at = middle(&h);
    point(&mut h, at);
    assert!(!is_shown(&h));
}

#[test]
fn a_very_small_chart_names_its_axis_over_the_numbers() {
    let mut h = tile("Level", vec2(150.0, 100.0));
    let up = spot(&h, AxisSide::Up);
    assert_eq!((up.name, up.is_cut), (None, true));
    let whole = h.state().view.scene().text(up.whole).to_owned();
    assert!(!texts(&h).iter().any(|(t, _)| *t == whole));
    point(&mut h, up.numbers.center());
    assert!(texts(&h).iter().any(|(t, _)| *t == whole), "{whole}");
}

#[test]
fn a_name_can_be_a_button_of_the_app() {
    let mut h = tile("Level", vec2(600.0, 360.0));
    let before = spot(&h, AxisSide::Up).name.expect("it has room");
    let mut room = NameRoom::default();
    room.after = 14.0;
    h.state_mut().view.set_name_room(room);
    h.run_steps(2);
    let after = spot(&h, AxisSide::Up).name.expect("it has room");
    assert_eq!(after.min, before.min);
    assert!((after.width() - before.width() - 14.0).abs() < 0.1);
    h.state_mut().has_button = true;
    h.run_steps(2);
    h.get_by_label("Axis menu").click();
    h.run_steps(3);
    assert_eq!((h.state().pressed, h.state().boxed), (1, 0));
}

#[test]
fn the_wheel_over_a_name_zooms_its_axis_alone() {
    let mut h = tile("Level", vec2(600.0, 360.0));
    let name = spot(&h, AxisSide::Up).name.expect("it has room");
    h.hover_at(name.center());
    h.step();
    h.event_modifiers(
        egui::Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 60.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        },
        Modifiers::NONE,
    );
    h.run_steps(30);
    let tile = h.state();
    let part = |side| tile.view.view().part(&tile.chart, 0, side);
    assert!(part(AxisSide::Up).is_some());
    assert_eq!(part(AxisSide::Across), None);
    assert_eq!(part(AxisSide::Right), None);
}
