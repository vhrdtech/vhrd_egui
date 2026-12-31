//! Brand red is a thin mark of what is picked, never its text, its icon or a scroll bar (THM-61, THM-62).

use egui::{Color32, Rect, Shape, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::Tokens;
use ve_theme::menu::{IconButton, LinkButton, Picture};
use ve_theme::props::{ListRow, ListView, TextField, ToggleChip, filter_field};
use ve_theme::segments::{Segment, Segments};

/// A thin mark is at most this thick, in points.
const THIN: f32 = 3.0;

fn walk(shape: &Shape, see: &mut dyn FnMut(&Shape)) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, see)),
        shape => see(shape),
    }
}

/// The filled rectangles of the last frame.
pub(crate) fn fills<S>(h: &Harness<'_, S>) -> Vec<(Rect, Color32)> {
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut |s| {
            if let Shape::Rect(r) = s {
                out.push((r.rect, r.fill));
            }
        });
    }
    out
}

/// The rectangles edged in `color`.
pub(crate) fn edges<S>(h: &Harness<'_, S>, color: Color32) -> Vec<Rect> {
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut |s| {
            if let Shape::Rect(r) = s
                && r.stroke.color == color
                && r.stroke.width > 0.0
            {
                out.push(r.rect);
            }
        });
    }
    out
}

/// Every text of the last frame that has a part in one of `colors`.
fn texts_in<S>(h: &Harness<'_, S>, colors: &[Color32]) -> Vec<String> {
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut |s| {
            let Shape::Text(t) = s else { return };
            let ink = |own: Color32| match t.override_text_color {
                Some(color) => color,
                None if own == Color32::PLACEHOLDER => t.fallback_color,
                None => own,
            };
            let is_in = |color| colors.contains(&ink(color));
            if t.galley.job.sections.iter().any(|s| is_in(s.format.color)) {
                out.push(t.galley.text().to_owned());
            }
        });
    }
    out
}

pub(crate) fn harness<S: 'static>(
    theme: Theme,
    state: S,
    add: impl FnMut(&mut Ui, &mut S) + 'static,
) -> Harness<'static, S> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(320.0, 240.0))
        .with_theme(theme)
        .build_ui_state(add, state);
    h.run();
    h
}

/// A picture as a text, so its ink shows among the texts.
fn picture() -> Picture {
    Picture::painted(vec2(12.0, 12.0), |painter, rect, ink| {
        let font = egui::FontId::proportional(12.0);
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, "P", font, ink);
    })
}

/// Picked things of every sort have neutral text, and the red left on them is thin.
#[test]
fn what_is_picked_has_neutral_text_and_a_thin_red_mark() {
    for theme in [Theme::Dark, Theme::Light] {
        let h = harness(theme, (), |ui, ()| {
            let _ = ui.selectable_label(true, "Picked label");
            ui.add(LinkButton::new("Show all").on(true));
            ui.add(IconButton::new(picture(), "Pin").on(true));
            ui.add(ToggleChip::new(&mut true, "Pads"));
            ve_theme::theme_picker(ui);
            let held = Segment::text("Follow", "Held back").held_back(true);
            Segments::new("view")
                .toggles([
                    (0, Segment::text("Grid", "Shows the grid"), true),
                    (1, held, true),
                ])
                .show(ui);
            ListView::new("rows").show(ui, |list| {
                list.row(ListRow::new("Picked row").selected(true));
            });
        });
        let t = Tokens::of(&h.ctx, theme);
        let c = t.colors;
        let reds = [
            c.primary,
            t.legible(c.primary, c.surface),
            t.legible(c.primary, c.selection),
        ];
        assert_eq!(texts_in(&h, &reds), Vec::<String>::new(), "{theme:?}");
        let marks: Vec<Rect> = fills(&h)
            .into_iter()
            .filter(|(_, color)| *color == c.primary)
            .map(|(rect, _)| rect)
            .collect();
        // a button that holds a state is turned round, without red
        let picked = match theme {
            Theme::Dark => "🌙 Dark",
            Theme::Light => "☀ Light",
        };
        for name in ["Show all", "Pin", "Pads", picked, "Grid", "Follow"] {
            let button = h.get_by_label(name).rect().expand(0.5);
            assert!(
                !marks.iter().any(|m| button.contains_rect(*m)),
                "{theme:?}: {name} has no red"
            );
            let is_turned =
                |(rect, color): &(Rect, Color32)| *color == c.text && button.contains_rect(*rect);
            assert!(
                fills(&h).iter().any(is_turned),
                "{theme:?}: {name} has the ground of what is on"
            );
        }
        assert!(
            marks.iter().all(|m| m.width().min(m.height()) <= THIN),
            "{theme:?}: {marks:?}"
        );
    }
}

/// The scroll bar of a list is neutral and stands off the list's fill.
#[test]
fn the_scroll_bar_of_a_list_is_neutral() {
    for theme in [Theme::Dark, Theme::Light] {
        let h = harness(theme, (), |ui, ()| {
            ListView::new("rows").max_height(80.0).show(ui, |list| {
                for i in 0..30 {
                    list.row(ListRow::new(format!("Row {i}")));
                }
            });
        });
        let c = Tokens::of(&h.ctx, theme).colors;
        let list = ve_theme::props::input_fill(&Tokens::of(&h.ctx, theme), theme);
        let handles: Vec<Color32> = fills(&h)
            .into_iter()
            .filter(|(r, color)| {
                r.width() < 8.0 && r.height() >= 20.0 && color.a() == 255 && *color != list
            })
            .map(|(_, color)| color)
            .collect();
        assert!(!handles.is_empty(), "{theme:?}: the list scrolls");
        for handle in handles {
            assert_ne!(handle, c.focus, "{theme:?}");
            let r = ve_theme::contrast::contrast(handle, list);
            assert!(r >= 3.0, "{theme:?}: {handle:?} is {r:.2} on the list");
        }
    }
}

/// The field that is typed in has a thin neutral edge, also after a click.
#[test]
fn a_field_with_the_keyboard_has_a_neutral_edge() {
    for theme in [Theme::Dark, Theme::Light] {
        let mut h = harness(theme, String::new(), |ui, filter| {
            let _ = TextField::new("bench").label("Name").show(ui);
            let field = filter_field(ui, filter, "Filter rows");
            ui.ctx()
                .accesskit_node_builder(field.id, |node| node.set_label("Filter"));
        });
        let c = Tokens::of(&h.ctx, theme).colors;
        for name in ["Name", "Filter"] {
            h.get_by_label(name).click();
            h.run();
            let field = h.get_by_label(name);
            assert!(field.accesskit_node().is_focused(), "{name}");
            let around = field.rect().expand(3.0);
            let has = |color| {
                let marked = edges(&h, color);
                marked.iter().any(|r| around.contains_rect(*r))
            };
            assert!(has(c.focus), "{theme:?}: {name}");
            assert!(!has(c.primary), "{theme:?}: {name}");
        }
    }
}
