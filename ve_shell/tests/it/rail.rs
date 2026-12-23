//! The left panel's rail of tabs: each tab's icon as big as the top bar's switch of the panel and under it, an
//! SVG icon in its slots' colours, and a tab that is off drawn off with its reason on the hover card.

use egui::epaint::{Shape, TextShape};
use egui::{Color32, Rect, TextureId, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_shell::{Shell, Slots, Tab};
use ve_theme::Tokens;
use ve_theme::icons::{own, ph};

use crate::review::options;

/// The tab that is off, and why.
const OFF_TAB: &str = "Tape";
const OFF_WHY: &str = "No tape is open: open one from Files";

#[derive(Default)]
struct Railed {
    shell: Option<Shell>,
}

impl Railed {
    fn frame(&mut self, ui: &mut egui::Ui) {
        let shell = self
            .shell
            .get_or_insert_with(|| Shell::new(ui.ctx(), None, options()));
        let tabs = vec![
            Tab::new("files", ph::FOLDER, "Files"),
            Tab::new("probe", &own::PROBE, "Probe"),
            Tab::new("tape", &own::TAPE, OFF_TAB).off(OFF_WHY),
        ];
        let slots = Slots::new().left_tabs("Side", tabs, |ui, id| {
            ui.label(format!("content of {id}"));
        });
        let _ = shell.show(ui, slots);
    }
}

fn harness(theme: Theme) -> Harness<'static, Railed> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 700.0))
        .with_theme(theme)
        .build_ui_state(|ui, app: &mut Railed| app.frame(ui), Railed::default());
    h.run();
    h
}

/// Where the button labelled `label` is drawn.
fn button_rect(h: &Harness<'_, Railed>, label: &str) -> Rect {
    let p = crate::button(h, label).unwrap_or_else(|| panic!("no button {label}"));
    h.query_all_by_label(label)
        .map(|n| n.rect())
        .find(|r| r.contains(p))
        .expect("the button's node")
}

/// The textured meshes (an SVG icon's slot masks) painted inside `area` last frame: their bounds and tints.
fn masks(h: &Harness<'_, Railed>, area: Rect) -> Vec<(Rect, Color32)> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Mesh(m) if m.texture_id != TextureId::default() => {
                Some((m.calc_bounds(), m.vertices[0].color))
            }
            _ => None,
        })
        .filter(|(r, _)| area.contains_rect(*r))
        .collect()
}

/// The text painted inside `area` last frame.
fn texts(h: &Harness<'_, Railed>, area: Rect) -> Vec<TextShape> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) if area.contains(t.pos) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// The width of the switch's glyph: the window frame it strokes inside `area`.
fn switch_glyph_width(h: &Harness<'_, Railed>, area: Rect) -> f32 {
    h.output()
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if r.stroke.width > 0.0 && area.contains_rect(r.rect) => {
                Some(r.rect.width())
            }
            _ => None,
        })
        .expect("the switch strokes its window frame")
}

/// The least side of a button on the rail.
const TARGET: f32 = 28.0;

#[test]
fn a_tabs_icon_on_the_rail_is_as_big_as_the_panels_switch() {
    for theme in [Theme::Light, Theme::Dark] {
        let h = harness(theme);
        let switch = button_rect(&h, "Left panel");
        let frame = switch_glyph_width(&h, switch);
        // the live area of an icon's 24-unit square: its middle 18 units
        let live = |side: f32| side * 18.0 / 24.0;
        for tab in ["Probe", OFF_TAB] {
            let rect = button_rect(&h, tab);
            assert!(
                rect.width() >= TARGET && rect.height() >= TARGET,
                "{tab}'s button {rect:?} is at least {TARGET} pt each way in {theme:?}"
            );
            let drawn = masks(&h, rect);
            assert!(!drawn.is_empty(), "{tab}'s SVG icon is painted");
            for (r, _) in drawn {
                assert!(
                    live(r.width()) >= frame,
                    "{tab}'s icon {r:?} has a live area as wide as the switch's {frame} pt glyph in {theme:?}"
                );
            }
        }
        let files = texts(&h, button_rect(&h, "Files"));
        let [glyph] = &files[..] else {
            panic!("the Files tab's glyph is one text: {files:?}");
        };
        let size = glyph.galley.job.sections[0].format.font_id.size;
        assert!(
            live(size) >= frame,
            "the Phosphor glyph at {size} pt is as wide as the switch's {frame} pt glyph"
        );
    }
}

#[test]
fn an_off_tab_is_drawn_off_says_why_and_still_opens() {
    let mut h = harness(Theme::Dark);
    let tokens = Tokens::of(&h.ctx, Theme::Dark);
    let probe = button_rect(&h, "Probe");
    let ink = masks(&h, probe);
    assert!(
        ink.iter().any(|(_, c)| *c == tokens.colors.text_muted),
        "a tab at rest has its ink muted, as the switch does"
    );
    assert!(
        ink.iter().any(|(_, c)| *c != tokens.colors.text_muted),
        "and its other slots in their colours"
    );
    let off = button_rect(&h, OFF_TAB);
    let greyed = masks(&h, off);
    assert!(
        greyed.iter().all(|(_, c)| *c == tokens.colors.off),
        "every slot of an off tab's icon is off: {greyed:?}"
    );
    assert!(
        h.query_by_label(&format!("Off: {OFF_WHY}")).is_none(),
        "the reason waits for the hover"
    );
    h.hover_at(off.center());
    h.run();
    assert!(
        h.query_by_label(&format!("Off: {OFF_WHY}")).is_some(),
        "the hover card says why"
    );
    h.hover_at(probe.center());
    h.run();
    assert!(
        masks(&h, probe)
            .iter()
            .any(|(_, c)| *c == tokens.colors.text),
        "a hovered tab's ink is the text's"
    );
    crate::click(&mut h, OFF_TAB);
    assert!(
        h.query_by_label("content of tape").is_some(),
        "a click still opens it"
    );
}

/// The centre x of the switch's glyph: the window frame it strokes inside `area`.
fn switch_glyph_centre(h: &Harness<'_, Railed>, area: Rect) -> f32 {
    h.output()
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if r.stroke.width > 0.0 && area.contains_rect(r.rect) => {
                Some(r.rect.center().x)
            }
            _ => None,
        })
        .expect("the switch strokes its window frame")
}

/// Every tab's icon on the rail, open and collapsed, both schemes: its button's centre and its painted icon's
/// centre stand on the switch's vertical through its glyph's centre.
#[test]
fn the_rails_icons_stand_under_the_panels_switch() {
    for theme in [Theme::Light, Theme::Dark] {
        let mut h = harness(theme);
        for shown in ["open", "collapsed"] {
            let switch = button_rect(&h, "Left panel");
            let x = switch.center().x;
            assert_eq!(
                switch_glyph_centre(&h, switch),
                x,
                "the switch's glyph is centred in its button, {shown}, {theme:?}"
            );
            for tab in ["Files", "Probe", OFF_TAB] {
                let rect = button_rect(&h, tab);
                assert_eq!(
                    rect.center().x,
                    x,
                    "{tab}'s button {rect:?} under the switch {switch:?}, panel {shown}, {theme:?}"
                );
            }
            for tab in ["Probe", OFF_TAB] {
                for (r, _) in masks(&h, button_rect(&h, tab)) {
                    assert_eq!(
                        r.center().x,
                        x,
                        "{tab}'s icon {r:?} under the switch at {x}, panel {shown}, {theme:?}"
                    );
                }
            }
            let files = texts(&h, button_rect(&h, "Files"));
            let [glyph] = &files[..] else {
                panic!("the Files tab's glyph is one text: {files:?}");
            };
            let ink = glyph.visual_bounding_rect();
            assert!(
                (ink.center().x - x).abs() <= 0.5,
                "the Files glyph {ink:?} under the switch at {x}, panel {shown}, {theme:?}"
            );
            crate::click(&mut h, "Left panel");
            assert!(h.query_by_label("content of files").is_none());
        }
    }
}
