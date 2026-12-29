//! The split between two areas (CHR-12, zyablik's G5): a drag moves the divider and the ratio is kept, double
//! click resets, the arrows step with the handle focused, both areas keep their minimum, and the share follows
//! the window as it is resized.

use egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::split::{Split, SplitAxis, SplitState};

struct App {
    axis: SplitAxis,
    state: SplitState,
    first: egui::Rect,
    second: egui::Rect,
}

fn harness(axis: SplitAxis, size: egui::Vec2) -> Harness<'static, App> {
    let app = App {
        axis,
        state: SplitState::default(),
        first: egui::Rect::NOTHING,
        second: egui::Rect::NOTHING,
    };
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(size)
        .with_step_dt(1.0 / 40.0)
        .build_ui_state(
            |ui, app: &mut App| {
                let r = Split::new("test", app.axis)
                    .names("Frames", "Timeline")
                    .default_ratio(0.4)
                    .min_sizes(100.0, 120.0)
                    .show(
                        ui,
                        &mut app.state,
                        |ui| {
                            ui.label("frames here");
                        },
                        |ui| {
                            ui.label("timeline here");
                        },
                    );
                app.first = r.first;
                app.second = r.second;
            },
            app,
        );
    h.run();
    h
}

fn handle(h: &Harness<'_, App>) -> egui::Pos2 {
    h.get_by_label("Resize Frames and Timeline").rect().center()
}

fn drag(h: &mut Harness<'_, App>, from: egui::Pos2, by: egui::Vec2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(from + by);
    h.step();
    h.drop_at(from + by);
    h.run();
}

/// The default share, then a drag along the split moves the divider by as much and the ratio is kept; both
/// axes.
#[test]
fn a_drag_moves_the_divider_and_keeps_the_ratio() {
    for (axis, by) in [
        (SplitAxis::Horizontal, vec2(100.0, 0.0)),
        (SplitAxis::Vertical, vec2(0.0, 100.0)),
    ] {
        let mut h = harness(axis, vec2(800.0, 600.0));
        let len = |r: egui::Rect| match axis {
            SplitAxis::Horizontal => r.width(),
            SplitAxis::Vertical => r.height(),
        };
        let before = len(h.state().first);
        let room = len(h.state().first) + len(h.state().second);
        assert!(
            (before / room - 0.4).abs() < 0.01,
            "{axis:?}: default 0.4, got {}",
            before / room
        );
        let at = handle(&h);
        drag(&mut h, at, by);
        let after = len(h.state().first);
        assert!(
            (after - before - 100.0).abs() <= 1.0,
            "{axis:?}: moved {}",
            after - before
        );
        let ratio = h.state().state.ratio.expect("a drag stores the ratio");
        assert!((ratio - after / room).abs() < 0.01);
        h.get_by_label("frames here");
        h.get_by_label("timeline here");
    }
}

/// Dragged far, each area stops at its minimum.
#[test]
fn both_areas_keep_their_minimum() {
    let mut h = harness(SplitAxis::Horizontal, vec2(800.0, 400.0));
    let at = handle(&h);
    drag(&mut h, at, vec2(-700.0, 0.0));
    assert_eq!(h.state().first.width().round(), 100.0);
    let at = handle(&h);
    drag(&mut h, at, vec2(900.0, 0.0));
    assert_eq!(h.state().second.width().round(), 120.0);
}

/// Double click resets to the default ratio.
#[test]
fn double_click_resets() {
    let mut h = harness(SplitAxis::Vertical, vec2(600.0, 800.0));
    let at = handle(&h);
    drag(&mut h, at, vec2(0.0, 150.0));
    assert!(h.state().state.ratio.is_some());
    // Two clicks, each press and release a frame apart (egui decides click or drag at the release).
    let at = handle(&h);
    h.hover_at(at);
    h.step();
    for _ in 0..2 {
        h.drag_at(at);
        h.step();
        h.drop_at(at);
        h.step();
    }
    h.run();
    assert_eq!(h.state().state.ratio, None);
}

/// With the handle focused the arrows along the split step by 16 points.
#[test]
fn arrows_step_with_the_handle_focused() {
    let mut h = harness(SplitAxis::Horizontal, vec2(800.0, 400.0));
    let before = h.state().first.width();
    h.get_by_label("Resize Frames and Timeline").focus();
    h.run();
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!((h.state().first.width() - before).round(), 16.0);
    h.key_press(Key::ArrowLeft);
    h.key_press(Key::ArrowLeft);
    h.run();
    assert_eq!((before - h.state().first.width()).round(), 16.0);
    h.key_press(Key::ArrowDown);
    h.run();
    assert_eq!(
        (before - h.state().first.width()).round(),
        16.0,
        "the other axis does not step"
    );
}

/// The share is a ratio: the window grows, the divider follows.
#[test]
fn the_share_follows_the_window() {
    let mut h = harness(SplitAxis::Horizontal, vec2(800.0, 400.0));
    let share = |h: &Harness<'_, App>| {
        h.state().first.width() / (h.state().first.width() + h.state().second.width())
    };
    let at = handle(&h);
    drag(&mut h, at, vec2(80.0, 0.0));
    let s = share(&h);
    h.set_size(vec2(1600.0, 400.0));
    h.run();
    assert!((share(&h) - s).abs() < 0.01, "{} then {}", s, share(&h));
}
