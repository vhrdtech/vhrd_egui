//! The armed tool in one window: what it takes from the app, and how it ends.

use egui::{Color32, Event, Id, Key, Modifiers, PointerButton, Pos2, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_picture::{
    Arm, Drawn, Ended, FOCUS_GRACE_SECS, GivenBack, Outline, Reason, Tool, What, arm_tool,
    armed_tool, give_tool_back, tool_ended,
};

use super::{BLANK, PIXELS_MAX, app, names, pixel, shot};

const TOOLS: [Tool; 3] = [Tool::Rectangle, Tool::Lasso, Tool::Stroke];

/// What the app of a test had picked before, of its own type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picked {
    Range,
    Stroke,
}

/// What came through to the app.
#[derive(Default)]
struct Seen {
    clicks: u32,
    events: Vec<Event>,
}

/// A window that is one button.
fn window() -> Harness<'static, Seen> {
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .with_step_dt(0.1)
        .build_ui_state(
            |ui, seen: &mut Seen| {
                let button = egui::Button::new("All").min_size(ui.available_size());
                seen.clicks += u32::from(ui.add(button).clicked());
                ui.input(|i| seen.events.extend(i.raw.events.iter().cloned()));
            },
            Seen::default(),
        );
    h.run();
    h.state_mut().events.clear();
    h
}

fn arm<T>(h: &mut Harness<'_, T>, tool: Tool) {
    arm_tool(&h.ctx, Arm::new(tool, "Draw").before(Picked::Range));
    h.step();
}

fn button<T>(h: &mut Harness<'_, T>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

fn press_along<T>(h: &mut Harness<'_, T>, line: &[Pos2]) {
    h.event(Event::PointerMoved(line[0]));
    h.step();
    button(h, line[0], true);
    for at in line {
        h.event(Event::PointerMoved(*at));
        h.step();
    }
}

fn drag<T>(h: &mut Harness<'_, T>, line: &[Pos2]) {
    press_along(h, line);
    button(h, line[line.len() - 1], false);
}

fn drawn<T>(h: &Harness<'_, T>) -> Drawn {
    match tool_ended(&h.ctx) {
        Some(Ended::Drawn(drawn)) => drawn,
        other => panic!("a drawing: {other:?}"),
    }
}

fn given_back<T>(h: &Harness<'_, T>) -> GivenBack {
    match tool_ended(&h.ctx) {
        Some(Ended::GivenBack(given)) => given,
        other => panic!("a tool given back: {other:?}"),
    }
}

const LINE: [Pos2; 3] = [pos2(50.0, 50.0), pos2(200.0, 60.0), pos2(300.0, 200.0)];

#[test]
fn each_tool_takes_one_drag_and_the_next_press_is_the_apps() {
    for tool in TOOLS {
        let mut h = window();
        arm(&mut h, tool);
        assert_eq!(armed_tool(&h.ctx), Some(tool));
        drag(&mut h, &LINE);
        assert_eq!(armed_tool(&h.ctx), None);
        let outline = drawn(&h).outline;
        assert_eq!((outline.tool, outline.window), (tool, ViewportId::ROOT));
        match tool {
            Tool::Rectangle => assert_eq!(
                (outline.points()[0], outline.points()[2]),
                (LINE[0], LINE[2])
            ),
            Tool::Lasso | Tool::Stroke => assert_eq!(outline.points(), LINE),
        }
        assert!(tool_ended(&h.ctx).is_none(), "told once");
        let seen = &h.state().events;
        assert!(seen.is_empty(), "the app saw {seen:?}");
        drag(&mut h, &LINE[..1]);
        assert_eq!(h.state().clicks, 1, "the button has the next press");
        assert!(tool_ended(&h.ctx).is_none());
    }
}

#[test]
fn escape_gives_back_what_the_app_had_and_never_reaches_it() {
    for is_drawing in [false, true] {
        let mut h = window();
        arm(&mut h, Tool::Stroke);
        if is_drawing {
            press_along(&mut h, &LINE);
        }
        h.key_press(Key::Escape);
        h.step();
        let given = given_back(&h);
        assert_eq!((given.tool, given.why), (Tool::Stroke, Reason::Escape));
        assert_eq!(given.before(), Some(Picked::Range));
        assert_eq!(given.before::<u8>(), None, "of another type");
        assert_eq!(armed_tool(&h.ctx), None);
        if is_drawing {
            button(&mut h, LINE[2], false);
        }
        let seen = &h.state().events;
        assert!(seen.is_empty(), "the app saw {seen:?}");
        h.key_press(Key::Escape);
        h.step();
        assert!(!h.state().events.is_empty(), "the next Esc is the app's");
    }
}

#[test]
fn a_click_without_a_drag_gives_it_back() {
    for tool in TOOLS {
        let mut h = window();
        arm(&mut h, tool);
        drag(&mut h, &[pos2(100.0, 100.0), pos2(102.0, 101.0)]);
        let given = given_back(&h);
        assert_eq!((given.tool, given.why), (tool, Reason::Click));
        assert_eq!(given.before(), Some(Picked::Range));
        assert_eq!(h.state().clicks, 0);
    }
}

fn focus<T>(h: &mut Harness<'_, T>, is_focused: bool) {
    h.event(Event::WindowFocused(is_focused));
    h.step();
}

/// Steps until `secs` of the harness's clock have gone by.
fn wait<T>(h: &mut Harness<'_, T>, secs: f64) {
    let now = |h: &Harness<'_, T>| h.ctx.input(|i| i.time);
    let end = now(h) + secs;
    while now(h) < end {
        h.step();
    }
}

#[test]
fn the_loss_of_the_focus_gives_it_back() {
    let mut h = window();
    arm(&mut h, Tool::Lasso);
    focus(&mut h, false);
    assert_eq!(armed_tool(&h.ctx), Some(Tool::Lasso), "not at once");
    wait(&mut h, FOCUS_GRACE_SECS + 0.1);
    let given = given_back(&h);
    assert_eq!(given.why, Reason::Focus);
    assert_eq!(given.before(), Some(Picked::Range));
}

#[test]
fn the_focus_back_in_time_keeps_it() {
    let mut h = window();
    arm(&mut h, Tool::Lasso);
    focus(&mut h, false);
    focus(&mut h, true);
    wait(&mut h, 2.0 * FOCUS_GRACE_SECS);
    assert_eq!(armed_tool(&h.ctx), Some(Tool::Lasso));
}

#[test]
fn a_window_that_loses_the_focus_ends_its_drawing_at_once() {
    let mut h = window();
    arm(&mut h, Tool::Rectangle);
    press_along(&mut h, &LINE);
    focus(&mut h, false);
    assert_eq!(given_back(&h).why, Reason::Focus);
}

#[test]
fn a_tool_in_place_of_another_keeps_what_was_there_first() {
    let mut h = window();
    arm(&mut h, Tool::Stroke);
    arm_tool(&h.ctx, Arm::new(Tool::Lasso, "Draw").before(Picked::Stroke));
    let given = give_tool_back(&h.ctx).expect("armed");
    assert_eq!((given.tool, given.why), (Tool::Lasso, Reason::App));
    assert_eq!(given.before(), Some(Picked::Range));
    assert!(give_tool_back(&h.ctx).is_none());
    assert!(tool_ended(&h.ctx).is_none(), "the app has it already");
}

#[test]
fn what_armed_the_tool_is_told_again() {
    let timeline = Id::unique("timeline");
    let mut h = window();
    arm_tool(&h.ctx, Arm::new(Tool::Stroke, "Draw").by(timeline));
    h.step();
    drag(&mut h, &LINE);
    assert_eq!(drawn(&h).by, Some(timeline));
    arm_tool(&h.ctx, Arm::new(Tool::Stroke, "Draw").by(timeline));
    h.step();
    drag(&mut h, &LINE[..1]);
    assert_eq!(given_back(&h).by, Some(timeline));
}

/// A key arms a tool while the app has a drag: that one ends in the app.
#[test]
fn a_button_that_was_down_before_is_let_go_in_the_app() {
    let mut h = window();
    button(&mut h, LINE[0], true);
    arm(&mut h, Tool::Stroke);
    h.state_mut().events.clear();
    button(&mut h, LINE[0], false);
    assert_eq!(h.state().events.len(), 1);
    assert_eq!(armed_tool(&h.ctx), Some(Tool::Stroke));
}

#[test]
fn a_lasso_gives_what_is_inside_it() {
    let mut h = app();
    arm(&mut h, Tool::Lasso);
    let red = [
        pos2(230.0, 20.0),
        pos2(330.0, 20.0),
        pos2(330.0, 80.0),
        pos2(230.0, 80.0),
    ];
    drag(&mut h, &red);
    let outline = drawn(&h).outline;
    let picture = shot(&mut h)
        .picture(What::Outline(&outline), 1.0, PIXELS_MAX)
        .expect("its area");
    assert_eq!(pixel(&picture, pos2(50.0, 38.0)), Color32::RED);
    let corner = pixel(&picture, pos2(0.0, 0.0));
    assert_eq!(corner, BLANK, "the corner is outside");
    let red_or_blank = |c: &Color32| *c == Color32::RED || *c == BLANK;
    assert!(
        picture.image.pixels().iter().all(red_or_blank),
        "the drawn line is not on it"
    );
    assert!(!names(&picture).contains(&"Sign in"));
}

#[test]
fn a_rectangle_is_its_own_picture() {
    let mut h = app();
    arm(&mut h, Tool::Rectangle);
    drag(&mut h, &[pos2(330.0, 80.0), pos2(230.0, 20.0)]);
    let outline = drawn(&h).outline;
    let picture = shot(&mut h)
        .picture(What::Outline(&outline), 1.0, PIXELS_MAX)
        .expect("its area");
    assert_eq!(picture.size(), [100, 60]);
    assert!(picture.image.pixels().iter().all(|c| *c == Color32::RED));
}

#[test]
fn a_line_over_a_button_names_it() {
    for tool in [Tool::Lasso, Tool::Stroke] {
        let mut h = app();
        let button = h.get_by_label("Sign in").rect();
        arm(&mut h, tool);
        drag(
            &mut h,
            &[button.left_center(), button.center(), button.right_center()],
        );
        let outline = drawn(&h).outline;
        let picture = shot(&mut h)
            .picture(What::Outline(&outline), 1.0, PIXELS_MAX)
            .expect("its area");
        let names = names(&picture);
        assert!(names.contains(&"Sign in"), "{tool:?}: {names:?}");
    }
}

#[test]
fn a_mark_shows_the_lasso_with_its_name() {
    let line: Vec<Pos2> = (0..=40_u8)
        .map(|i| f32::from(i) / 40.0 * std::f32::consts::TAU)
        .map(|a| pos2(200.0 + 80.0 * a.cos(), 150.0 + 50.0 * a.sin()))
        .collect();
    let outline = Outline::new(ViewportId::ROOT, Tool::Lasso, &line).expect("a lasso");
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui_state(
            move |ui, clicked: &mut bool| {
                let mark = ve_picture::Mark::new(Id::unique("m"), &outline, "sw:31");
                let shown = mark.show(ui.ctx(), |_, _| ()).expect("its window");
                *clicked |= shown.response.clicked();
            },
            false,
        );
    h.run();
    h.get_by_label("sw:31").click();
    h.run();
    assert!(*h.state());
    h.snapshot("mark");
}

#[test]
fn the_hint_and_each_line_as_it_is_drawn() {
    let mut h = window();
    arm(&mut h, Tool::Rectangle);
    h.snapshot("tool_hint");
    let line = [pos2(60.0, 60.0), pos2(220.0, 90.0), pos2(320.0, 230.0)];
    for (tool, picture) in TOOLS
        .into_iter()
        .zip(["tool_rectangle", "tool_lasso", "tool_stroke"])
    {
        arm(&mut h, tool);
        press_along(&mut h, &line);
        h.snapshot(picture);
        button(&mut h, line[2], false);
    }
}

/// A rectangle and a lasso are closed, a stroke is not.
#[test]
fn marks_of_a_rectangle_and_a_stroke() {
    let bend = |x: f32| [pos2(x, 80.0), pos2(x + 120.0, 80.0), pos2(x + 120.0, 220.0)];
    let outlines = [(Tool::Rectangle, 40.0), (Tool::Stroke, 220.0)]
        .map(|(tool, x)| Outline::new(ViewportId::ROOT, tool, &bend(x)).expect("a drawing"));
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui(move |ui| {
            for (outline, name) in outlines.iter().zip(["1", "2"]) {
                ve_picture::Mark::new(Id::unique(name), outline, name).show(ui.ctx(), |_, _| ());
            }
        });
    h.run();
    h.snapshot("marks");
}
