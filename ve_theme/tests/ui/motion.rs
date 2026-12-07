//! The gallery's motion section (THM-23): a click starts a glide that repaints only while it moves, slow motion
//! makes it last longer, reduced motion shows the end at once.

use egui::accesskit::Toggled;
use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::gallery::Gallery;
use ve_theme::motion;

/// Frames of 1/60 s, so the step count measures how long a glide repaints.
fn harness() -> Harness<'static> {
    let mut gallery = Gallery::default();
    let mut h = Harness::builder()
        .with_size(vec2(520.0, 1000.0))
        .with_theme(Theme::Dark)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_ui(move |ui| gallery.ui(ui));
    ve_theme::setup(&h.ctx);
    // kittest starts with animations off (reduced motion); egui's default is 1/12 s.
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    h.fit_contents();
    h.run();
    h
}

fn picked(h: &Harness<'_>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().toggled() == Some(Toggled::True)
}

/// Pick `label` and count the frames until nothing moves.
fn pick(h: &mut Harness<'_>, label: &str) -> u64 {
    h.get_by_label(label).click();
    let steps = h.run();
    assert!(picked(h, label), "{label} is picked");
    steps
}

#[test]
fn a_glide_repaints_while_it_moves_slower_when_slowed_never_when_reduced() {
    let mut h = harness();
    assert!(picked(&h, "CAN"), "the first cell starts picked");

    let normal = pick(&mut h, "USB");
    // 0.18 s at 60 frames a second, with a frame or two of slack either side.
    assert!((9..=14).contains(&normal), "normal glide: {normal} frames");

    motion::set_slow(&h.ctx, motion::SLOW_FACTOR);
    let slowed = pick(&mut h, "Logic");
    assert!((42..=47).contains(&slowed), "×4 glide: {slowed} frames");

    motion::set_slow(&h.ctx, 1.0);
    h.ctx.all_styles_mut(|s| s.animation_time = 0.0);
    let reduced = pick(&mut h, "CAN");
    // A click alone settles in 3 frames: press, release, the repaint egui asks after it.
    assert!(reduced <= 3, "reduced motion: no glide, {reduced} frames");
}

#[test]
fn the_slow_switch_and_the_cells_say_what_they_do() {
    let mut h = harness();
    let slow = format!("Slow motion ×{}", motion::SLOW_FACTOR);
    h.get_by_label(&slow).click();
    h.run();
    assert_eq!(motion::slow_factor(&h.ctx), motion::SLOW_FACTOR);
    h.get_by_label_contains("slowed ×4");

    h.get_by_label("Analog").hover();
    for _ in 0..40 {
        h.step(); // tooltips show after a short delay
    }
    assert!(
        h.query_by_label_contains("the plate slides here").is_some(),
        "the cell's tooltip says what it shows"
    );
}

/// The fade swatch and the toggle knob beside *Animate* are controls of their own: a click flips all three.
#[test]
fn the_swatch_and_the_knob_flip_animate() {
    let mut h = harness();
    assert!(picked(&h, "Animate"), "Animate starts on");
    h.get_by_label("Toggle knob").click();
    h.run();
    assert!(!picked(&h, "Animate"), "a click on the knob turns it off");
    assert!(!picked(&h, "Toggle knob"));
    assert!(!picked(&h, "Fade swatch"));
    h.get_by_label("Fade swatch").click();
    h.run();
    assert!(picked(&h, "Animate"), "a click on the swatch turns it on");
    assert!(picked(&h, "Toggle knob"));
}
