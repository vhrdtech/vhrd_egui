//! A group as a card (THM-52): the raised fill, a thick edge in a tone or in the line colour, and an edge that
//! comes and goes moves nothing.

use egui::{Color32, Rect, Stroke, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::props::Group;
use ve_theme::{Tokens, Tone};

/// What a group draws: `(raised, edge)`; `edge` `None` is the default thin edge.
type Look = (bool, Option<Option<Tone>>);

fn harness(look: Look) -> Harness<'static, Look> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(300.0, 120.0))
        .build_ui_state(
            |ui, look: &mut Look| {
                let (raised, edge) = *look;
                let mut g = Group::untitled();
                if raised {
                    g = g.raised();
                }
                if let Some(tone) = edge {
                    g = g.edge(tone);
                }
                g.show(ui, |ui| ui.label("body"));
            },
            look,
        );
    h.run();
    h
}

/// The fill and stroke of the frame the group painted.
fn frame(h: &Harness<'_, Look>) -> (Color32, Stroke) {
    h.output()
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            // The panel behind it has a fill and no stroke.
            egui::Shape::Rect(r) if r.stroke.width > 0.0 => Some((r.fill, r.stroke)),
            _ => None,
        })
        .expect("the group paints its frame")
}

fn body(h: &Harness<'_, Look>) -> Rect {
    h.get_by_label("body").rect()
}

#[test]
fn a_plain_group_fills_with_surface_and_a_raised_one_with_surface_raised() {
    let t = Tokens::dark();
    let (fill, stroke) = frame(&harness((false, None)));
    assert_eq!(fill, t.colors.surface);
    assert_eq!(stroke, Stroke::new(t.stroke.thin, t.colors.line));
    let (fill, _) = frame(&harness((true, None)));
    assert_eq!(fill, t.colors.surface_raised);
}

#[test]
fn an_edge_is_thick_in_its_tone_and_keeps_its_width_without_one() {
    let t = Tokens::dark();
    let mut h = harness((true, Some(Some(Tone::Warn))));
    assert_eq!(frame(&h).1, Stroke::new(t.stroke.thick, t.colors.warn));
    let lit = body(&h);
    h.state_mut().1 = Some(None);
    h.run();
    assert_eq!(frame(&h).1, Stroke::new(t.stroke.thick, t.colors.line));
    assert_eq!(body(&h), lit, "the edge going off moves nothing");
}
