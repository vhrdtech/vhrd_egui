//! The card a button shows on hover (THM-64): when it opens, what it says while on and off, how wide it gets.

use egui::epaint::ClippedShape;
use egui::{Button, Shape, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::segments::{Segment, Segments};
use ve_theme::{ActionButton, Tip};

const NAME: &str = "Loop the selection";
const TEXT: &str = "Plays the selected stretch again and again.";
const WHY: &str = "nothing is selected. Drag on the ruler to select a stretch.";

/// A frame of the harness, seconds: egui's delay of half a second is ten of them.
const FRAME: f32 = 0.05;

/// The button "Loop" with the card `tip` makes; the state is whether it is off.
fn harness(tip: impl Fn(bool) -> Tip<'static> + 'static) -> Harness<'static, bool> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(600.0, 300.0))
        .with_step_dt(FRAME)
        .build_ui_state(
            move |ui, off: &mut bool| {
                tip(*off).show(ui.add_enabled(!*off, Button::new("Loop")));
            },
            false,
        );
    h.run();
    h
}

fn looped(off: bool) -> Tip<'static> {
    Tip::new(NAME)
        .key("Ctrl+L")
        .text(TEXT)
        .off_because(off.then_some(WHY))
}

/// Rests the pointer on the button until its card is up.
fn rest(h: &mut Harness<'_, bool>) {
    h.get_by_label("Loop").hover();
    h.run_steps(30);
}

/// Every text painted, with its rectangle.
fn painted(h: &Harness<'_, bool>) -> Vec<(String, egui::Rect)> {
    let shapes = h.output().shapes.iter();
    let texts = shapes.filter_map(|ClippedShape { shape, .. }| match shape {
        Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
        _ => None,
    });
    texts.collect()
}

fn times(h: &Harness<'_, bool>, text: &str) -> usize {
    painted(h).iter().filter(|(t, _)| t == text).count()
}

#[test]
fn a_card_opens_after_half_a_second_of_rest() {
    let mut h = harness(looped);
    h.get_by_label("Loop").hover();
    h.run_steps(6);
    assert_eq!(times(&h, NAME), 0, "0.3 s is too soon");
    h.run_steps(12);
    assert_eq!(times(&h, NAME), 1, "0.9 s is enough");
}

#[test]
fn a_card_has_the_name_the_key_and_what_a_click_does() {
    let mut h = harness(looped);
    rest(&mut h);
    for text in [NAME, "Ctrl+L", TEXT] {
        assert_eq!(times(&h, text), 1, "{text:?}");
    }
    assert!(h.query_by_label(NAME).is_none(), "the button has its name");
}

#[test]
fn off_the_reason_takes_the_place_of_the_text() {
    let mut h = harness(looped);
    *h.state_mut() = true;
    h.run();
    rest(&mut h);
    assert_eq!(times(&h, NAME), 1);
    assert_eq!(times(&h, "Ctrl+L"), 1);
    assert_eq!(times(&h, &format!("Off: {WHY}")), 1);
    assert_eq!(times(&h, TEXT), 0, "it does not do that now");
}

#[test]
fn the_keyboard_opens_the_card_of_a_control_that_is_off() {
    let mut h = Harness::builder()
        .with_size(vec2(600.0, 300.0))
        .build_ui(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(60.0, 20.0), egui::Sense::hover());
            let id = ui.scope_id().with("off");
            let r = ui.interact(rect, id, egui::Sense::focusable_noninteractive());
            r.request_focus();
            looped(true).show(r);
        });
    h.run_steps(4);
    assert!(h.query_by_label(&format!("Off: {WHY}")).is_some());
}

#[test]
fn a_text_that_repeats_the_name_is_left_out() {
    let mut h = harness(|_| Tip::new(NAME).text(NAME));
    rest(&mut h);
    assert_eq!(times(&h, NAME), 1);
}

#[test]
fn a_long_text_wraps() {
    let long = "A text that goes on. ".repeat(20);
    let text = long.clone();
    let mut h = harness(move |_| {
        Tip::new(NAME)
            .text(text.clone())
            .foot(Some("Right-click: more"))
    });
    rest(&mut h);
    let shown = painted(&h);
    let width = |t: &str| {
        let found = shown.iter().find(|(s, _)| s == t);
        found.map(|(_, r)| r.width())
    };
    assert!(width(&long).is_some_and(|w| (200.0..=302.0).contains(&w)));
    assert!(width("Right-click: more").is_some());
}

#[test]
fn a_button_and_a_segment_show_the_key_they_are_given() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(600.0, 200.0))
        .build_ui_state(
            |ui, _: &mut bool| {
                ui.add(ActionButton::new("Save", "Writes the draft").key("Ctrl+S"));
                let fit = Segment::text("Fit", "Shows everything").key("Shift+F");
                Segments::new("tools").actions([((), fit)]).show(ui);
            },
            false,
        );
    h.run();
    for (name, key) in [("Save", "Ctrl+S"), ("Fit", "Shift+F")] {
        assert_eq!(times(&h, key), 0, "{key} waits for the pointer");
        h.get_by_label(name).hover();
        h.run_steps(60);
        assert_eq!(times(&h, key), 1, "{key} on {name}'s card");
    }
}
