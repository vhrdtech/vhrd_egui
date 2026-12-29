//! *View → Scale* (CHR-24) and the scroll speeds (CHR-25): the zoom actions set egui's zoom factor by one step
//! each, the scale survives a restart, and the speeds multiply a smooth scroll and a wheel notch.

use egui::{Event, Key, Modifiers, MouseWheelUnit, Theme, TouchPhase, Vec2, vec2};
use egui_kittest::Harness;
use ve_shell::{Load, MemoryStorage, ScrollSpeed, Shell, Slots, ZOOM_IN};

use crate::review::options;
use crate::{harness, harness_with};

fn zoom(h: &Harness<'_, crate::App>) -> f32 {
    h.ctx.zoom_factor()
}

fn scale(h: &Harness<'_, crate::App>) -> f32 {
    h.state().review().shell.view_settings().scale
}

/// Ctrl with `key`, then run until the zoom has taken effect.
fn chord(h: &mut Harness<'_, crate::App>, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    h.run();
}

/// One press is one step: egui's own zoom keys are off, so the shell's action is the only one that runs.
#[test]
fn the_zoom_keys_step_the_scale_once_per_press() {
    let mut h = harness();
    assert!(
        !h.ctx.options(|o| o.zoom_with_keyboard),
        "egui's own zoom keys are off"
    );
    assert_eq!(zoom(&h), 1.0);
    chord(&mut h, Key::Equals);
    assert_eq!((scale(&h), zoom(&h)), (1.1, 1.1), "Ctrl+= one step up");
    chord(&mut h, Key::Plus);
    assert_eq!((scale(&h), zoom(&h)), (1.25, 1.25), "Ctrl++ one step up");
    chord(&mut h, Key::Minus);
    chord(&mut h, Key::Minus);
    chord(&mut h, Key::Minus);
    assert_eq!((scale(&h), zoom(&h)), (0.9, 0.9), "Ctrl+- three steps down");
    chord(&mut h, Key::Num0);
    assert_eq!((scale(&h), zoom(&h)), (1.0, 1.0), "Ctrl+0 back to 100 %");
}

#[test]
fn zoom_in_stops_at_the_largest_step_and_says_why() {
    let mut h = harness();
    for _ in 0..10 {
        chord(&mut h, Key::Equals);
    }
    assert_eq!(zoom(&h), 2.0);
    let actions = h.state_mut().review_mut().shell.actions_mut();
    let enabled = actions.get(ZOOM_IN).map(|a| a.enabled);
    assert_eq!(enabled, Some(Err("Already at the largest scale, 200 %")));
}

/// The scale picked in *View → Scale* is saved with the shell's state and applied again at the next start.
#[test]
fn the_scale_from_the_menu_survives_a_restart() {
    let mut h = harness();
    crate::click(&mut h, "View");
    crate::click(&mut h, "Scale");
    crate::click(&mut h, "150 %");
    assert_eq!((scale(&h), zoom(&h)), (1.5, 1.5));

    let mut storage = MemoryStorage::new();
    h.state().review().shell.save(&mut storage);
    let h = harness_with(options(), Some(storage), vec2(1600.0, 900.0), Theme::Dark);
    assert_eq!((scale(&h), zoom(&h)), (1.5, 1.5), "restored");
}

/// A shell whose centre records the scroll egui hands to widgets each frame, before anything takes it.
struct Scroll {
    shell: Option<Shell>,
    /// The speeds to set before the next frame.
    speed: Option<ScrollSpeed>,
    seen: Vec<Vec2>,
}

fn scroll_harness() -> Harness<'static, Scroll> {
    let mut h = Harness::builder()
        .with_size(vec2(1000.0, 600.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, s: &mut Scroll| {
                let shell = s
                    .shell
                    .get_or_insert_with(|| Shell::new(ui.ctx(), None::<&dyn Load>, options()));
                if let Some(speed) = s.speed.take() {
                    shell.view_settings_mut().scroll = speed;
                }
                s.seen.push(ui.ctx().input(|i| i.smooth_scroll_delta));
                let _ = shell.show(ui, Slots::new());
            },
            Scroll {
                shell: None,
                speed: None,
                seen: Vec::new(),
            },
        );
    h.run();
    h
}

/// The whole scroll egui hands out after `events`, one per frame, and the frames to settle.
fn scrolled(h: &mut Harness<'_, Scroll>, events: &[(MouseWheelUnit, f32, TouchPhase)]) -> f32 {
    h.state_mut().seen.clear();
    for &(unit, dy, phase) in events {
        h.event(Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit,
            delta: vec2(0.0, dy),
            phase,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    for _ in 0..120 {
        h.step();
    }
    h.state().seen.iter().map(|d| d.y).sum()
}

/// A trackpad's smooth scroll: fingers down, two moves of 4 points, fingers up.
fn swipe() -> [(MouseWheelUnit, f32, TouchPhase); 4] {
    use MouseWheelUnit::Point;
    [
        (Point, 0.0, TouchPhase::Start),
        (Point, 4.0, TouchPhase::Move),
        (Point, 4.0, TouchPhase::Move),
        (Point, 0.0, TouchPhase::End),
    ]
}

#[test]
fn the_trackpad_speed_multiplies_a_smooth_scroll() {
    let mut h = scroll_harness();
    let default = scrolled(&mut h, &swipe());
    assert!(
        (default - 8.0 * ve_shell::TRACKPAD_SPEED_DEFAULT).abs() < 1e-3,
        "8 points at the default speed scroll {default}"
    );
    h.state_mut().speed = Some(ScrollSpeed {
        trackpad: 1.0,
        ..ScrollSpeed::default()
    });
    h.step();
    let plain = scrolled(&mut h, &swipe());
    assert!((plain - 8.0).abs() < 1e-3, "egui's own speed: {plain}");
}

#[test]
fn the_wheel_speed_multiplies_a_notch() {
    let notch = [(MouseWheelUnit::Line, 1.0, TouchPhase::Move)];
    let mut h = scroll_harness();
    let default = scrolled(&mut h, &notch);
    assert!(
        (default - 40.0).abs() < 1e-2,
        "a notch at the default speed scrolls egui's 40 points: {default}"
    );
    h.state_mut().speed = Some(ScrollSpeed {
        wheel: 2.0,
        ..ScrollSpeed::default()
    });
    h.step();
    let fast = scrolled(&mut h, &notch);
    assert!((fast - 80.0).abs() < 1e-2, "twice as far: {fast}");
}
