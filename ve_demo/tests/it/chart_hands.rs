//! A chart whose drag moves it, as a plot in an app has it: the hand, the box with Shift, the numbers of an axis, the
//! wheel's keys of the app, its own colours.

use egui::{Color32, Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use ve_chart::{
    Axis, AxisSide, Cells, Chart, Column, Layer, Look, Mark, Pane, Series, Smith, View,
    WheelPreset, Xy,
};
use ve_chart_ui::{Boxed, ChartView, Drag, Dress, Motion};

struct Tile {
    chart: Chart,
    view: ChartView,
    boxed: Option<Boxed>,
    pointer: Option<(usize, [f64; 2])>,
    origin: Pos2,
    /// How often the ground was painted.
    under: usize,
}

struct Ground<'a>(&'a mut usize);

impl Dress for Ground<'_> {
    fn under(&mut self, painter: &egui::Painter, scene: &ve_chart::Scene, origin: Pos2) {
        assert!(!scene.panes().is_empty());
        painter.circle_filled(origin, 1.0, Color32::RED);
        *self.0 += 1;
    }
}

type Shows = Harness<'static, Tile>;

fn ramp() -> Chart {
    let even = |step| Column::Even {
        start: 0.0,
        step,
        len: 101,
    };
    let line = Mark::Line(Series::new(even(1.0), even(0.1)).expect("as many of each"));
    let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
    Chart::new([Pane::new(plane, [Layer::new("a", line, Look::series(0))])])
}

fn tile(view: ChartView, chart: Chart) -> Shows {
    let tile = Tile {
        chart,
        view,
        boxed: None,
        pointer: None,
        origin: Pos2::ZERO,
        under: 0,
    };
    let mut h = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, tile: &mut Tile| {
                ve_theme::setup(ui.ctx());
                let mut ground = Ground(&mut tile.under);
                let r = tile.view.show_dressed(ui, &tile.chart, &mut ground);
                tile.boxed = r.boxed.or(tile.boxed);
                tile.pointer = r.pointer;
                tile.origin = r.response.rect.min;
            },
            tile,
        );
    h.run_steps(5);
    h
}

fn moving() -> Shows {
    let mut view = ChartView::new("ramp").on_drag(Drag::Pan);
    view.set_view(View::open());
    tile(view, ramp())
}

fn pane(h: &Shows) -> Rect {
    let rect = h.state().view.scene().panes()[0].rect;
    Rect::from_min_max(rect.min.into(), rect.max.into()).translate(h.state().origin.to_vec2())
}

fn strip(h: &Shows, side: AxisSide) -> Pos2 {
    let rect = h.state().view.strip(0, side).expect("it has this axis");
    h.state().origin + Vec2::from(rect.middle())
}

fn part(h: &Shows, side: AxisSide) -> Option<[f64; 2]> {
    let tile = h.state();
    let part = tile.view.view().part(&tile.chart, 0, side)?;
    Some([part.lo(), part.hi()])
}

fn press(h: &mut Shows, pos: Pos2, pressed: bool, modifiers: Modifiers) {
    h.event_modifiers(
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        },
        modifiers,
    );
    h.step();
}

fn drag(h: &mut Shows, [from, to]: [Pos2; 2], held: Modifiers) {
    h.hover_at(from);
    h.step();
    press(h, from, true, held);
    h.hover_at(from.lerp(to, 0.5));
    h.step();
    h.hover_at(to);
    h.step();
    press(h, to, false, held);
    h.run_steps(2);
}

fn wheel(h: &mut Shows, delta: Vec2, held: Modifiers) {
    h.event_modifiers(
        Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Point,
            delta,
            modifiers: held,
            phase: egui::TouchPhase::Move,
        },
        held,
    );
    h.run_steps(30);
}

#[test]
fn a_drag_moves_the_chart_past_its_data() {
    let mut h = moving();
    let middle = pane(&h).center();
    drag(&mut h, [middle, middle + vec2(100.0, 0.0)], Modifiers::NONE);
    let [lo, hi] = part(&h, AxisSide::Across).expect("it moved");
    let by = 100.0 * 100.0 / f64::from(pane(&h).width());
    assert!(
        (lo + by).abs() < 0.5 && (hi - 100.0 + by).abs() < 0.5,
        "{lo} to {hi}"
    );
    assert_eq!(h.state().boxed, None);
    assert!(h.state().under > 0);
}

#[test]
fn shift_draws_a_box_that_the_app_is_told_and_escape_gives_it_up() {
    let mut h = moving();
    let middle = pane(&h).center();
    let ends = [middle - vec2(100.0, 50.0), middle + vec2(100.0, 50.0)];
    let both = Modifiers::SHIFT | Modifiers::COMMAND;
    drag(&mut h, ends, both);
    let boxed = h.state().boxed.expect("a box");
    assert!(boxed.adds && boxed.x[0] < 50.0 && boxed.x[1] > 50.0);
    assert!((boxed.rect.width() - 200.0).abs() < 1.0);
    assert!(h.state().view.view().is_whole(), "it only tells");

    h.state_mut().boxed = None;
    h.hover_at(ends[0]);
    h.step();
    press(&mut h, ends[0], true, Modifiers::SHIFT);
    h.hover_at(ends[1]);
    h.step();
    h.key_press(Key::Escape);
    h.step();
    press(&mut h, ends[1], false, Modifiers::SHIFT);
    assert_eq!(h.state().boxed, None);
}

#[test]
fn a_box_along_one_axis_is_whole_the_other_way() {
    let view = ChartView::new("ramp")
        .on_drag(Drag::Choose)
        .box_along(AxisSide::Across);
    let mut h = tile(view, ramp());
    let middle = pane(&h).center();
    drag(&mut h, [middle, middle + vec2(100.0, 1.0)], Modifiers::NONE);
    let boxed = h.state().boxed.expect("a flat drag is a box too");
    assert!(!boxed.adds);
    assert_eq!(boxed.rect.height(), pane(&h).height());
}

#[test]
fn the_numbers_of_an_axis_stretch_it_and_a_double_click_fits_it() {
    let mut h = moving();
    for (side, by) in [
        (AxisSide::Across, vec2(100.0, 0.0)),
        (AxisSide::Up, vec2(0.0, -100.0)),
    ] {
        let at = strip(&h, side);
        drag(&mut h, [at, at + by], Modifiers::NONE);
        let [lo, hi] = part(&h, side).expect("it was stretched");
        let whole = if side == AxisSide::Across {
            100.0
        } else {
            11.0
        };
        let share = (hi - lo) / whole;
        assert!((share - (-1.0f64).exp()).abs() < 0.02, "{side:?}: {share}");
    }
    let at = strip(&h, AxisSide::Across);
    h.hover_at(at);
    for _ in 0..2 {
        press(&mut h, at, true, Modifiers::NONE);
        press(&mut h, at, false, Modifiers::NONE);
    }
    assert_eq!(part(&h, AxisSide::Across), None);
    assert!(part(&h, AxisSide::Up).is_some(), "the other stays");
}

#[test]
fn the_wheel_takes_the_keys_of_the_app_and_moves_up_when_told() {
    let mut h = moving();
    let preset = WheelPreset::Resolve;
    let view = &mut h.state_mut().view;
    view.set_wheel_keys(preset.keys(), preset.strip_keys());
    let middle = pane(&h).center();
    h.hover_at(middle);
    h.step();
    let down = vec2(0.0, -40.0);
    wheel(&mut h, down, Modifiers::NONE);
    assert!(h.state().view.view().is_whole(), "that turn is the page's");
    wheel(&mut h, -down, Modifiers::ALT);
    let [lo, hi] = part(&h, AxisSide::Across).expect("Alt zooms");
    assert!(hi - lo < 90.0);
    wheel(&mut h, down, Modifiers::COMMAND);
    assert!(
        part(&h, AxisSide::Across).expect("a part")[0] > lo + 1.0,
        "Ctrl moves"
    );
    let before = part(&h, AxisSide::Up).expect("a part");
    h.state_mut().view.set_wheel_moves_up(true);
    wheel(&mut h, down, Modifiers::NONE);
    assert!(part(&h, AxisSide::Up).expect("a part")[0] < before[0]);
}

#[test]
fn a_chart_that_zooms_across_leaves_its_height() {
    let view = ChartView::new("moving").zooms(&[AxisSide::Across]);
    let mut open = tile(view, ramp());
    open.state_mut().view.set_view(View::open());
    let preset = WheelPreset::Resolve;
    let view = &mut open.state_mut().view;
    view.set_wheel_keys(preset.keys(), preset.strip_keys());
    let middle = pane(&open).center();
    open.hover_at(middle);
    open.step();
    wheel(&mut open, vec2(0.0, 40.0), Modifiers::ALT);
    wheel(&mut open, vec2(0.0, -40.0), Modifiers::COMMAND);
    assert!(part(&open, AxisSide::Across).is_some());
    assert_eq!(part(&open, AxisSide::Up), None);
}

#[test]
fn the_pointer_is_told_where_no_mark_is_near() {
    let mut h = moving();
    let corner = pane(&h).left_top() + vec2(10.0, 10.0);
    h.hover_at(corner);
    h.run_steps(3);
    let (pane, [x, y]) = h.state().pointer.expect("it is in the pane");
    assert!(pane == 0 && x < 5.0 && y > 9.0, "{x} {y}");
}

#[test]
fn a_map_takes_colours_of_the_app() {
    let axis = |len| Column::Even {
        start: 0.0,
        step: 1.0,
        len,
    };
    let values: Vec<f64> = (0..100).map(f64::from).collect();
    let cells = Cells::new(axis(11), axis(11), values, Axis::new("Level", "V"));
    let mark = Mark::Cells {
        cells: cells.expect("a value a cell"),
        written: false,
    };
    let plane = Xy::new(Axis::new("x", ""), Axis::new("y", ""));
    let chart = Chart::new([Pane::new(plane, [Layer::new("m", mark, Look::series(0))])]);
    let mut view = ChartView::new("map");
    view.set_heat(Some(vec![[255, 0, 0], [0, 255, 0], [0, 0, 255]]));
    let mut h = tile(view, chart);
    let area = pane(&h);
    let image = h.render().expect("a picture");
    let of = |share: Vec2| {
        let at = area.lerp_inside(share);
        image.get_pixel(at.x as u32, at.y as u32).0
    };
    let low = of(vec2(0.05, 0.95));
    let high = of(vec2(0.95, 0.05));
    assert!(low[0] > 240 && low[2] < 20, "{low:?}");
    assert!(high[2] > 240 && high[0] < 20, "{high:?}");
}

#[test]
fn a_chart_without_a_title_says_what_it_is() {
    let mut view = ChartView::new("ramp").without_controls();
    view.set_name("Plot of ramp");
    let h = tile(view, ramp());
    h.get_by_label("Plot of ramp");
}

#[test]
fn a_mark_is_followed_into_rows_that_were_read_anew() {
    let mut h = moving();
    let middle = pane(&h).center();
    h.hover_at(middle);
    h.run_steps(3);
    h.key_press(Key::P);
    // the pin is for a chart with the keyboard, which a press gives it
    press(&mut h, middle, true, Modifiers::NONE);
    press(&mut h, middle, false, Modifiers::NONE);
    h.key_press(Key::P);
    h.run_steps(2);
    let row = h.state().view.pins()[0].row.expect("a point has a row");
    let to = |hit: &ve_chart::Hit| {
        let row = hit.row.map(|row| row / 2);
        Some(ve_chart::Hit { row, ..*hit })
    };
    h.state_mut().view.follow(to);
    assert_eq!(h.state().view.pins()[0].row, Some(row / 2));
    h.state_mut().view.follow(|_| None);
    assert!(h.state().view.pins().is_empty());
}

#[test]
fn a_box_is_told_while_it_is_drawn() {
    let mut h = moving();
    let from = pane(&h).center();
    h.hover_at(from);
    h.step();
    press(&mut h, from, true, Modifiers::SHIFT);
    h.hover_at(from + vec2(60.0, 40.0));
    h.run_steps(2);
    assert!(h.state().view.is_boxing());
    press(&mut h, from + vec2(60.0, 40.0), false, Modifiers::SHIFT);
    h.run_steps(2);
    assert!(!h.state().view.is_boxing());
}

/// Frames in which a device asks for `motion`.
fn push(h: &mut Shows, motion: Motion, frames: usize) {
    for _ in 0..frames {
        h.state_mut().view.steer(motion);
        h.step();
    }
}

#[test]
fn a_motion_moves_the_chart_with_the_hand_and_zooms_about_the_middle() {
    let mut h = moving();
    let slid = Motion {
        pan_px_per_s: vec2(-600.0, 600.0),
        zoom_per_s: 0.0,
    };
    push(&mut h, slid, 6);
    let across = part(&h, AxisSide::Across).expect("it moved across");
    assert!(across[0] > 0.0 && across[1] > 100.0, "{across:?}");
    let up = part(&h, AxisSide::Up).expect("it moved up");
    assert!(up[1] > 10.6, "moved down, greater values come in: {up:?}");

    let pushed = Motion {
        pan_px_per_s: Vec2::ZERO,
        zoom_per_s: 3.0,
    };
    push(&mut h, pushed, 6);
    let closer = part(&h, AxisSide::Across).expect("a part");
    assert!(closer[1] - closer[0] < across[1] - across[0], "{closer:?}");
    let middle = |[lo, hi]: [f64; 2]| (lo + hi) / 2.0;
    assert!((middle(closer) - middle(across)).abs() < 0.5);
    h.run_steps(5);
    assert_eq!(part(&h, AxisSide::Across), Some(closer), "at rest it stays");
}

#[test]
fn a_motion_zooms_about_the_pointer_and_over_the_numbers_one_axis() {
    let mut h = moving();
    let pushed = Motion {
        pan_px_per_s: Vec2::ZERO,
        zoom_per_s: 3.0,
    };
    let at = pane(&h).left_center() + vec2(2.0, 0.0);
    h.hover_at(at);
    h.step();
    push(&mut h, pushed, 6);
    let [lo, hi] = part(&h, AxisSide::Across).expect("it came closer");
    assert!(lo.abs() < 2.0 && hi < 90.0, "{lo} to {hi}");

    let mut h = moving();
    let at = strip(&h, AxisSide::Up);
    h.hover_at(at);
    h.step();
    push(&mut h, pushed, 6);
    assert!(part(&h, AxisSide::Up).is_some());
    assert_eq!(part(&h, AxisSide::Across), None);
}

#[test]
fn a_motion_that_slides_and_pushes_does_both() {
    let mut h = moving();
    let both = Motion {
        pan_px_per_s: vec2(-600.0, 0.0),
        zoom_per_s: 3.0,
    };
    push(&mut h, both, 6);
    let [lo, hi] = part(&h, AxisSide::Across).expect("it moved");
    assert!(hi - lo < 90.0, "closer: {lo} to {hi}");
    assert!((lo + hi) / 2.0 > 55.0, "and on: {lo} to {hi}");
}

#[test]
fn a_motion_stays_within_a_chart_that_is_not_open() {
    let mut h = tile(ChartView::new("ramp"), ramp());
    let slid = Motion {
        pan_px_per_s: vec2(-600.0, 0.0),
        zoom_per_s: 0.0,
    };
    push(&mut h, slid, 6);
    assert!(h.state().view.view().is_whole(), "all of it is shown");
    assert!(!h.state().view.is_always_whole(), "but it could move");
}

#[test]
fn a_chart_that_is_always_whole_takes_no_motion_and_says_so() {
    let [real, imaginary] = Smith::reflection([0.5, 0.2]).map(|v| Column::from(vec![v, 0.0]));
    let trace = Mark::Line(Series::new(real, imaginary).expect("as many of each"));
    let chart = Chart::new([Pane::new(
        Smith::in_ohms(50.0),
        [Layer::new("a", trace, Look::series(0))],
    )]);
    let mut h = tile(ChartView::new("smith"), chart);
    let pushed = Motion {
        pan_px_per_s: vec2(600.0, 600.0),
        zoom_per_s: 3.0,
    };
    push(&mut h, pushed, 6);
    assert!(h.state().view.is_always_whole());
    assert!(h.state().view.view().is_whole());
}
