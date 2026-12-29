//! One armed tool over the windows of an app: several in one context, and a context for each.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use egui::{
    Context, Event, Id, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportId, ViewportInfo,
    pos2, vec2,
};
use ve_picture::{
    Arm, Drawing, Ended, FOCUS_GRACE_SECS, Reason, Tool, arm_tool, armed_tool, tool_ended,
};

const FROM: Pos2 = pos2(10.0, 10.0);
const TO: Pos2 = pos2(80.0, 60.0);

/// Runs a pass of `window` in `ctx`; the events its app gets.
fn pass_of(
    ctx: &Context,
    (window, open): (ViewportId, &[ViewportId]),
    time: f64,
    events: Vec<Event>,
) -> Vec<Event> {
    let input = RawInput {
        viewport_id: window,
        viewports: open
            .iter()
            .map(|id| (*id, ViewportInfo::default()))
            .collect(),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0))),
        time: Some(time),
        events,
        ..Default::default()
    };
    let mut seen = Vec::new();
    let mut output = ctx.run_ui(input, |ui| {
        ui.input(|i| seen.extend(i.raw.events.iter().cloned()));
    });
    output.textures_delta.clear();
    seen
}

fn pass(ctx: &Context, time: f64, events: Vec<Event>) -> Vec<Event> {
    let root = ViewportId::ROOT;
    pass_of(ctx, (root, &[root]), time, events)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn drag() -> Vec<Event> {
    vec![
        button(FROM, true),
        Event::PointerMoved(TO),
        button(TO, false),
    ]
}

/// A window with a context of its own, and how often it was woken.
struct Window {
    ctx: Context,
    woken: Arc<AtomicU32>,
}

impl Window {
    fn of(drawing: &Drawing) -> Self {
        let (ctx, woken) = (Context::default(), Arc::new(AtomicU32::new(0)));
        let count = woken.clone();
        drawing.join(&ctx, move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        Self { ctx, woken }
    }

    fn was_woken(&self) -> bool {
        self.woken.swap(0, Ordering::Relaxed) > 0
    }
}

fn two() -> (Window, Window) {
    let drawing = Drawing::default();
    (Window::of(&drawing), Window::of(&drawing))
}

fn why(ended: Option<Ended>) -> Option<Reason> {
    match ended {
        Some(Ended::GivenBack(given)) => Some(given.why),
        Some(Ended::Drawn(_)) | None => None,
    }
}

#[test]
fn a_tool_armed_in_one_window_draws_in_another_of_its_context() {
    let ctx = Context::default();
    let other = ViewportId(Id::unique("other"));
    let open = [ViewportId::ROOT, other];
    pass_of(&ctx, (ViewportId::ROOT, &open), 0.0, vec![]);
    arm_tool(&ctx, Arm::new(Tool::Stroke, "Draw"));
    let seen = pass_of(&ctx, (other, &open), 0.1, drag());
    assert!(seen.is_empty(), "the app saw {seen:?}");
    let Some(Ended::Drawn(drawn)) = tool_ended(&ctx) else {
        panic!("a drawing");
    };
    assert_eq!(drawn.outline.window, other);
}

#[test]
fn a_window_that_closes_while_drawn_in_gives_the_tool_back() {
    let ctx = Context::default();
    let other = ViewportId(Id::unique("other"));
    let open = [ViewportId::ROOT, other];
    arm_tool(&ctx, Arm::new(Tool::Stroke, "Draw"));
    pass_of(&ctx, (other, &open), 0.0, vec![button(FROM, true)]);
    pass(&ctx, 0.1, vec![]);
    assert_eq!(why(tool_ended(&ctx)), Some(Reason::Focus));
}

#[test]
fn a_tool_draws_over_a_window_with_a_context_of_its_own() {
    let (main, other) = two();
    arm_tool(&main.ctx, Arm::new(Tool::Rectangle, "Draw"));
    assert!(other.was_woken(), "for the hint");
    assert_eq!(armed_tool(&other.ctx), Some(Tool::Rectangle));
    let seen = pass(&other.ctx, 0.0, drag());
    assert!(seen.is_empty(), "the app saw {seen:?}");
    assert!(main.was_woken(), "to take its hint off");
    assert_eq!(armed_tool(&main.ctx), None);
    assert!(tool_ended(&main.ctx).is_none(), "not its drawing");
    assert!(matches!(tool_ended(&other.ctx), Some(Ended::Drawn(_))));
}

#[test]
fn a_tool_given_back_in_another_window_is_told_where_it_was_armed() {
    let (main, other) = two();
    arm_tool(&main.ctx, Arm::new(Tool::Lasso, "Draw").before(7_u8));
    pass(
        &other.ctx,
        0.0,
        vec![button(FROM, true), button(FROM, false)],
    );
    assert!(tool_ended(&other.ctx).is_none());
    assert!(main.was_woken());
    let Some(Ended::GivenBack(given)) = tool_ended(&main.ctx) else {
        panic!("given back");
    };
    assert_eq!(given.before(), Some(7_u8));
}

/// The two windows run on threads: either may tell first.
#[test]
fn the_focus_going_to_another_window_of_the_app_keeps_the_tool() {
    for is_gain_first in [false, true] {
        let (main, other) = two();
        pass(&main.ctx, 0.0, vec![Event::WindowFocused(true)]);
        arm_tool(&main.ctx, Arm::new(Tool::Lasso, "Draw"));
        let mut told = [(&main, false), (&other, true)];
        if is_gain_first {
            told.reverse();
        }
        for (window, is_focused) in told {
            pass(&window.ctx, 0.1, vec![Event::WindowFocused(is_focused)]);
        }
        let late = 0.2 + FOCUS_GRACE_SECS;
        pass(&main.ctx, late, vec![]);
        pass(&other.ctx, late, vec![]);
        assert_eq!(armed_tool(&main.ctx), Some(Tool::Lasso));
        // and then to another app
        pass(&other.ctx, 1.0, vec![Event::WindowFocused(false)]);
        pass(&other.ctx, 1.0 + FOCUS_GRACE_SECS, vec![]);
        assert_eq!(why(tool_ended(&main.ctx)), Some(Reason::Focus));
    }
}

#[test]
fn a_context_that_ends_leaves_the_tool_to_the_others() {
    let (main, other) = two();
    arm_tool(&other.ctx, Arm::new(Tool::Stroke, "Draw"));
    pass(&other.ctx, 0.0, vec![button(FROM, true)]);
    main.was_woken();
    drop(other);
    assert!(main.was_woken());
    assert_eq!(why(tool_ended(&main.ctx)), Some(Reason::Focus));
}
