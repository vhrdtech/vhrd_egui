//! The one disabled look (THM-41): a segment, a card or a chip that is off is hatched, takes no hover ground and
//! no click, and still says why on hover.

use egui::epaint::ClippedShape;
use egui::{Rect, Shape, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::Tokens;
use ve_theme::props::{Segmented, ToggleChip};

fn flatten<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
        s => out.push(s),
    }
}

fn shapes(h: &Harness<'_, impl Sized>) -> Vec<Shape> {
    let mut out = Vec::new();
    for ClippedShape { shape, .. } in &h.output().shapes {
        flatten(shape, &mut out);
    }
    out.into_iter().cloned().collect()
}

/// The hatch lines painted inside `rect`.
fn hatch_lines(h: &Harness<'_, impl Sized>, rect: Rect) -> usize {
    shapes(h)
        .iter()
        .filter(|s| match s {
            Shape::LineSegment { points, .. } => {
                points.iter().all(|p| rect.expand(0.5).contains(*p))
            }
            _ => false,
        })
        .count()
}

/// The colour a label painted inside `rect` shows in.
fn label_color(h: &Harness<'_, impl Sized>, rect: Rect) -> Option<egui::Color32> {
    shapes(h).iter().find_map(|s| match s {
        Shape::Text(t) if rect.contains(t.visual_bounding_rect().center()) => {
            let c = t.galley.job.sections.first()?.format.color;
            Some(if c == egui::Color32::PLACEHOLDER {
                t.fallback_color
            } else {
                c
            })
        }
        _ => None,
    })
}

fn segmented(theme: Theme) -> Harness<'static, u8> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(300.0, 60.0))
        .with_theme(theme)
        .build_ui_state(
            move |ui, v: &mut u8| {
                let bg = Tokens::of(ui.ctx(), theme).colors.surface;
                ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
                ui.add_space(8.0);
                Segmented::new(v)
                    .item(0, "Normal", "plain")
                    .item(1, "Multiply", "dark where both are")
                    .item_if(2, "Screen", "", Some("needs the wgpu renderer"))
                    .show(ui);
            },
            0,
        );
    h.run();
    h
}

/// A disabled segment is hatched, gets no hover ground, ignores a click and names its reason on hover
#[test]
fn a_disabled_segment_is_hatched_and_not_clickable() {
    let mut h = segmented(Theme::Dark);
    let screen = h.get_by_label("Screen").rect();
    let normal = h.get_by_label("Multiply").rect();
    assert!(hatch_lines(&h, screen) >= 3, "Screen has no hatch");
    assert_eq!(hatch_lines(&h, normal), 0, "an enabled segment is hatched");
    let rest = label_color(&h, normal).expect("Multiply has a label");
    let muted = label_color(&h, screen).expect("Screen has a label");
    assert_ne!(muted, rest, "the label of a disabled segment is not muted");

    h.get_by_label("Screen").hover();
    h.run();
    let hover = Tokens::dark().colors.hover;
    let grounds = shapes(&h)
        .iter()
        .filter(|s| matches!(s, Shape::Rect(r) if r.fill == hover && r.rect.intersects(screen)))
        .count();
    assert_eq!(grounds, 0, "a disabled segment takes a hover ground");
    for _ in 0..8 {
        h.step();
    }
    h.get_by_label("Off: needs the wgpu renderer");

    h.get_by_label("Screen").click();
    h.run();
    assert_eq!(*h.state(), 0);
}

#[test]
fn segmented_disabled_dark_snapshot() {
    segmented(Theme::Dark).snapshot("segmented_disabled_dark");
}

#[test]
fn segmented_disabled_light_snapshot() {
    segmented(Theme::Light).snapshot("segmented_disabled_light");
}

/// A disabled toggle chip wears the same hatch
#[test]
fn a_disabled_chip_is_hatched() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(200.0, 40.0))
        .build_ui(|ui| {
            let mut off = false;
            ui.add(ToggleChip::new(&mut off, "Fab").disabled_because(Some("no fab layer")));
        });
    h.run();
    let chip = h.get_by_label("Fab").rect();
    assert!(hatch_lines(&h, chip) >= 3, "the chip has no hatch");
}
