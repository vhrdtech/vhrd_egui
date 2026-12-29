//! The gallery's motion section (THM-23): a click starts a glide that repaints only while it moves, slow motion
//! makes it last longer, reduced motion shows the end at once; a scroll carries the plate with its strip.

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
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(520.0, 1000.0))
        .with_theme(Theme::Dark)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_ui(move |ui| gallery.ui(ui));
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
    // The 0.12 s glide time at 60 frames a second, with a frame or two of slack either side.
    assert!((6..=11).contains(&normal), "normal glide: {normal} frames");

    motion::set_slow(&h.ctx, motion::SLOW_FACTOR);
    let slowed = pick(&mut h, "Logic");
    assert!((28..=33).contains(&slowed), "×4 glide: {slowed} frames");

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

/// The glide's plate, painted in the selection colour as wide as a cell less its inset.
fn plate(h: &Harness<'_>, cell: egui::Rect) -> egui::Rect {
    fn walk(s: &egui::Shape, fill: egui::Color32, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, fill, out)),
            egui::Shape::Rect(r) if r.fill == fill => out.push(r.rect),
            _ => {}
        }
    }
    let t = ve_theme::Tokens::dark();
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, t.colors.selection, &mut out);
    }
    let width = cell.width() - 2.0 * t.space.xs;
    out.into_iter()
        .find(|r| (r.width() - width).abs() < 1.0)
        .expect("the glide's plate")
}

/// The plate glides within the strip: a scroll mid-glide carries it with the cells instead of leaving it where
/// it was on the screen.
#[test]
fn a_scroll_mid_glide_carries_the_plate_with_the_strip() {
    use std::cell::Cell;
    use std::rc::Rc;
    let offset = Rc::new(Cell::new(0.0_f32));
    let scroll = offset.clone();
    let mut demo = motion::MotionDemo::default();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(520.0, 300.0))
        .with_theme(Theme::Dark)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_ui(move |ui| {
            egui::ScrollArea::vertical()
                .vertical_scroll_offset(scroll.get())
                .show(ui, |ui| {
                    ui.add_space(150.0);
                    demo.ui(ui);
                    ui.add_space(600.0);
                });
        });
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    h.run();
    h.get_by_label("USB").click();
    h.step();
    h.step();
    offset.set(100.0);
    h.step();
    let can = h.get_by_label("CAN").rect();
    let usb = h.get_by_label("USB").rect();
    let p = plate(&h, usb);
    let inset = ve_theme::Tokens::dark().space.xs;
    assert!(
        (p.top() - (usb.top() + inset)).abs() <= 1.0,
        "the plate stays on the strip after the scroll: plate {p:?}, cell {usb:?}"
    );
    assert!(
        p.left() > can.left() && p.left() < usb.left(),
        "still on its way from CAN to USB: {p:?}"
    );
    h.run();
    let p = plate(&h, usb);
    assert!(
        (p.left() - (usb.left() + inset)).abs() <= 1.0,
        "arrives on USB: {p:?}"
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
