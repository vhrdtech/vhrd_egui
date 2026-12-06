//! The loaders (THM-30): they repaint only while animated, run in step, keep a still busy form under reduced
//! motion, and say what they wait for.

use std::cell::Cell;
use std::rc::Rc;

use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::loading::{self, ProgressRing, RunningBar, SkeletonRows, Spinner, TypingDots};

fn harness<'a>(animation_time: f32, animated: bool, phases: Rc<Cell<(f32, f32)>>) -> Harness<'a> {
    let mut h = Harness::builder()
        .with_size(vec2(320.0, 200.0))
        .with_theme(Theme::Dark)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(60)
        .build_ui(move |ui| {
            ui.add(
                Spinner::new()
                    .animated(animated)
                    .waiting_for("the device list"),
            );
            ui.add(
                TypingDots::new()
                    .animated(animated)
                    .waiting_for("the answer"),
            );
            ui.add(
                RunningBar::new()
                    .animated(animated)
                    .waiting_for("the transfer"),
            );
            ui.add(
                SkeletonRows::new(2)
                    .animated(animated)
                    .waiting_for("the nodes"),
            );
            ui.add(ProgressRing::new(0.42).waiting_for("the upload"));
            phases.set((loading::phase(ui), loading::phase(ui)));
        });
    ve_theme::setup(&h.ctx);
    h.ctx.all_styles_mut(|s| s.animation_time = animation_time);
    h.fit_contents();
    h
}

#[test]
fn loaders_repaint_only_while_animated_and_not_reduced() {
    let phases = Rc::new(Cell::new((0.0, 0.0)));
    let mut running = harness(1.0 / 12.0, true, phases.clone());
    assert!(
        running.run_ok().is_none(),
        "an animated loader repaints every frame"
    );

    let mut paused = harness(1.0 / 12.0, false, phases.clone());
    assert!(paused.run_ok().is_some(), "animated(false) settles");

    let mut reduced = harness(0.0, true, phases);
    assert!(
        reduced.run_ok().is_some(),
        "reduced motion shows the still forms and settles"
    );
}

#[test]
fn loaders_share_one_phase_and_slow_motion_slows_it() {
    let phases = Rc::new(Cell::new((0.0, 0.0)));
    let mut h = harness(1.0 / 12.0, true, phases.clone());
    h.run_steps(10);
    let (a, b) = phases.get();
    assert_eq!(a, b, "two loaders read the same clock");
    assert!((0.0..1.0).contains(&a));
    // 1.6 s loop at 60 frames a second: one frame moves the phase by 1/96
    let before = a;
    h.run_steps(1);
    let step = (phases.get().0 - before).rem_euclid(1.0);
    assert!((step - 1.0 / 96.0).abs() < 0.002, "step {step}");
    ve_theme::motion::set_slow(&h.ctx, ve_theme::motion::SLOW_FACTOR);
    h.run_steps(1);
    let before = phases.get().0;
    h.run_steps(1);
    let slow = (phases.get().0 - before).rem_euclid(1.0);
    assert!((slow - 1.0 / 384.0).abs() < 0.002, "slowed step {slow}");
}

#[test]
fn loaders_say_what_they_wait_for() {
    let phases = Rc::new(Cell::new((0.0, 0.0)));
    let mut h = harness(0.0, true, phases);
    h.run();
    for label in [
        "Spinner: waiting for the device list",
        "Typing: waiting for the answer",
        "Running bar: waiting for the transfer",
        "Loading list: waiting for the nodes",
        "Progress: waiting for the upload",
    ] {
        h.get_by_label(label);
    }
    h.get_by_label("Progress: waiting for the upload").hover();
    for _ in 0..60 {
        h.step();
    }
    assert!(h.query_by_label("Waiting for the upload").is_some());
}

#[test]
fn the_progress_ring_reports_its_value() {
    let phases = Rc::new(Cell::new((0.0, 0.0)));
    let mut h = harness(0.0, true, phases);
    h.run();
    let node = h.get_by_label("Progress: waiting for the upload");
    let value = egui_kittest::kittest::NodeT::accesskit_node(&node).numeric_value();
    assert_eq!(value.map(f64::round), Some(42.0));
}
