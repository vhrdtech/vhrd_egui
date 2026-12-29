//! The button off with its reason (THM-49): each role clicks while on; while off it is disabled for screen
//! readers, ignores a click, says why on hover, and wears the one disabled look, never its role's fill.

use egui::epaint::ClippedShape;
use egui::{Color32, Rect, Shape, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::{ActionButton, Tokens};

const WHY: &str = "Nothing to save: the draft has no edits";

/// One button of each role and an icon, off while `off` is set; the state counts clicks per button.
fn harness(theme: Theme) -> Harness<'static, (bool, [u32; 4])> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(420.0, 60.0))
        .with_theme(theme)
        .build_ui_state(
            move |ui, (off, clicks): &mut (bool, [u32; 4])| {
                let why = off.then_some(WHY);
                ui.horizontal(|ui| {
                    let buttons = [
                        ActionButton::new("Save", "Writes the draft").primary(),
                        ActionButton::new("Undo", "Takes back the last change"),
                        ActionButton::new("Delete", "Throws the draft away").danger(),
                        ActionButton::icon("×", "Close", "Closes the draft"),
                    ];
                    for (i, b) in buttons.into_iter().enumerate() {
                        if ui.add(b.disabled_because(why)).clicked() {
                            clicks[i] += 1;
                        }
                    }
                });
            },
            (false, [0; 4]),
        );
    h.run();
    h
}

const LABELS: [&str; 4] = ["Save", "Undo", "Delete", "Close"];

fn hover_shows(h: &mut Harness<'_, (bool, [u32; 4])>, label: &str, text: &str) {
    h.get_by_label(label).hover();
    for _ in 0..8 {
        h.step();
    }
    assert!(
        h.query_by_label(text).is_some(),
        "hovering {label:?} must show {text:?}"
    );
}

fn shapes(h: &Harness<'_, impl Sized>) -> Vec<Shape> {
    fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
            s => out.push(s.clone()),
        }
    }
    let mut out = Vec::new();
    for ClippedShape { shape, .. } in &h.output().shapes {
        flatten(shape, &mut out);
    }
    out
}

/// The fills of the rectangles painted inside `rect`.
fn fills(h: &Harness<'_, impl Sized>, rect: Rect) -> Vec<Color32> {
    shapes(h)
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if rect.expand(0.5).contains_rect(r.rect) => Some(r.fill),
            _ => None,
        })
        .collect()
}

fn hatch_lines(h: &Harness<'_, impl Sized>, rect: Rect) -> usize {
    shapes(h)
        .iter()
        .filter(|s| matches!(s, Shape::LineSegment { points, .. } if points.iter().all(|p| rect.expand(0.5).contains(*p))))
        .count()
}

/// Each button is a button named by its label (the icon by its name), clicks and shows its tooltip
#[test]
fn on_buttons_click_and_say_what_they_do() {
    let mut h = harness(Theme::Dark);
    for (i, label) in LABELS.into_iter().enumerate() {
        let node = h.get_by_label(label);
        assert_eq!(node.accesskit_node().role(), egui::accesskit::Role::Button);
        assert!(!node.accesskit_node().is_disabled(), "{label} is off");
        node.click();
        h.run();
        assert_eq!(h.state().1[i], 1, "{label} did not click");
    }
    hover_shows(&mut h, "Save", "Writes the draft");
    hover_shows(&mut h, "Close", "Closes the draft");
}

/// Off, every role is disabled, takes no click and says why on hover instead of its tooltip
#[test]
fn off_buttons_ignore_clicks_and_say_why() {
    let mut h = harness(Theme::Dark);
    h.state_mut().0 = true;
    h.run();
    for label in LABELS {
        let node = h.get_by_label(label);
        assert!(node.accesskit_node().is_disabled(), "{label} is on");
        node.click();
        h.run();
    }
    assert_eq!(h.state().1, [0; 4]);
    for label in LABELS {
        hover_shows(&mut h, label, &format!("Off: {WHY}"));
    }
    assert!(h.query_by_label("Writes the draft").is_none());
}

/// A primary or danger button that is off is not filled with its role's colour: it is hatched on the plain
/// rest fill, as every other surface that is off (THM-41)
#[test]
fn off_buttons_lose_their_fill_and_are_hatched() {
    for theme in [Theme::Dark, Theme::Light] {
        let mut h = harness(theme);
        let t = Tokens::of(&h.ctx, theme);
        let save = h.get_by_label("Save").rect();
        let delete = h.get_by_label("Delete").rect();
        assert!(
            fills(&h, save).contains(&t.colors.primary),
            "{theme:?}: Save not primary"
        );
        assert!(
            fills(&h, delete).contains(&t.colors.crit),
            "{theme:?}: Delete not crit"
        );
        assert_eq!(hatch_lines(&h, save), 0, "{theme:?}: Save on is hatched");
        h.state_mut().0 = true;
        h.run();
        for (label, role) in [("Save", t.colors.primary), ("Delete", t.colors.crit)] {
            let rect = h.get_by_label(label).rect();
            assert!(
                !fills(&h, rect).contains(&role),
                "{theme:?}: {label} off keeps its fill"
            );
            assert!(
                hatch_lines(&h, rect) >= 2,
                "{theme:?}: {label} off is not hatched"
            );
        }
    }
}

/// Turning a button off moves nothing beside it: off it is as wide and high as on
#[test]
fn off_buttons_keep_their_size() {
    let mut h = harness(Theme::Dark);
    let on: Vec<Rect> = LABELS.iter().map(|l| h.get_by_label(l).rect()).collect();
    h.state_mut().0 = true;
    h.run();
    for (label, on) in LABELS.iter().zip(on) {
        let off = h.get_by_label(label).rect();
        assert!(
            (off.size() - on.size()).length() < 0.5,
            "{label}: {:?} on, {:?} off",
            on.size(),
            off.size()
        );
    }
}

/// A button in a disabled `Ui` is off too, and its tooltip still shows
#[test]
fn a_button_in_a_disabled_ui_is_off() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(200.0, 60.0))
        .build_ui_state(
            |ui, clicks: &mut u32| {
                ui.add_enabled_ui(false, |ui| {
                    if ui
                        .add(ActionButton::new("Apply", "Applies the change"))
                        .clicked()
                    {
                        *clicks += 1;
                    }
                });
            },
            0,
        );
    h.run();
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    h.get_by_label("Apply").click();
    h.run();
    assert_eq!(*h.state(), 0);
    h.get_by_label("Apply").hover();
    for _ in 0..8 {
        h.step();
    }
    assert!(h.query_by_label("Applies the change").is_some());
}
