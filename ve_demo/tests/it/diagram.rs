//! The layered diagram driven as a person would, on its demo page: hover for tooltips, click to select, Esc to
//! clear, fold a node, ask a switch, find a node from the list; and its look as snapshots in both themes.

use egui::accesskit::{Role, Toggled};
use egui::{Key, Vec2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _, by};
use egui_kittest::{Harness, Node, SnapshotOptions, SnapshotResults};
use ve_demo::pages::diagram::{Page, Shown};
use ve_diagram::Item;

/// Longer than the bench takes to answer a switch, in steps of [`STEP_DT`].
const ANSWER_STEPS: usize = 50;
const STEP_DT: f32 = 1.0 / 60.0;

fn page_on(theme: egui::Theme, shown: Shown, size: Vec2) -> Harness<'static, Page> {
    let page = Page {
        shown,
        ..Page::default()
    };
    let mut h = Harness::builder()
        .with_size(size)
        .with_step_dt(STEP_DT)
        .with_theme(theme)
        .build_ui_state(
            |ui, page: &mut Page| {
                ve_theme::setup(ui.ctx());
                page.ui(ui);
            },
            page,
        );
    // The camera glides to its fit.
    h.run_steps(60);
    h
}

fn page() -> Harness<'static, Page> {
    page_on(egui::Theme::Dark, Shown::Bench, vec2(1200.0, 640.0))
}

/// Everything left of it is the list, not the canvas.
const CANVAS_LEFT: f32 = 200.0;

/// The node drawn for `title`, not its line in the list.
fn node<'h>(h: &'h Harness<'_, Page>, title: &'h str) -> Node<'h> {
    h.get_all(by().role(Role::Button).label(title))
        .find(|n| n.rect().left() > CANVAS_LEFT)
        .unwrap_or_else(|| panic!("{title} is on the canvas"))
}

#[test]
fn snapshots_in_every_state() {
    let shows = [
        (Shown::Bench, "live"),
        (Shown::Unread, "unread"),
        (Shown::Gone, "gone"),
        (Shown::Large, "large"),
    ];
    let mut results = SnapshotResults::new();
    for (theme, theme_name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        for (shown, name) in shows {
            let mut h = page_on(theme, shown, vec2(1200.0, 640.0));
            h.snapshot_options(
                format!("diagram_{name}_{theme_name}"),
                &SnapshotOptions::new().max_failed_pixels(40),
            );
            results.extend(h.take_snapshot_results());
        }
    }
}

#[test]
fn hovering_a_node_and_a_switch_shows_their_tooltips() {
    let mut h = page();
    node(&h, "Battery").hover();
    h.run_steps(60);
    h.get_by_label_contains("takes over when the plug is pulled");
    h.get(by().role(Role::Switch).label_contains("Motor"))
        .hover();
    h.run_steps(60);
    h.get_by_label_contains("Click to open it");
}

#[test]
fn a_click_selects_a_node_and_esc_clears_it() {
    let mut h = page();
    node(&h, "Converter").click();
    h.run_steps(2);
    assert_eq!(h.state().view.selected(), Some(&Item::Node("buck".into())));
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().view.selected(), None);
}

#[test]
fn a_fold_makes_the_node_smaller_and_keeps_its_edges() {
    let mut h = page();
    let open = node(&h, "Converter").rect().height();
    let edges = h.state().bench.diagram(Shown::Bench).edges().len();
    h.get_by_label("Fold Converter").click();
    h.run_steps(4);
    assert!(h.state().bench.folded, "the page keeps the fold");
    let folded = node(&h, "Converter").rect().height();
    assert!(folded < open, "{folded} high folded, {open} open");
    assert_eq!(
        h.state().bench.diagram(Shown::Bench).edges().len(),
        edges,
        "a fold leaves no edge out"
    );
    h.get_by_label("Open Converter").click();
    h.run_steps(4);
    assert!(!h.state().bench.folded, "a second click opens it");
}

#[test]
fn a_switch_only_asks_and_moves_when_the_bench_answers() {
    let mut h = page();
    let motor = |h: &Harness<'_, Page>| {
        h.get(by().role(Role::Switch).label_contains("Motor"))
            .accesskit_node()
            .toggled()
    };
    let before = node(&h, "Motor").rect();
    assert_eq!(motor(&h), Some(Toggled::True));
    h.get(by().role(Role::Switch).label_contains("Motor"))
        .click();
    h.run_steps(3);
    assert_eq!(h.state().bench.closed, [true, false], "asked, not moved");
    h.run_steps(ANSWER_STEPS);
    assert_eq!(h.state().bench.closed, [false, false]);
    assert_eq!(motor(&h), Some(Toggled::False));
    assert_eq!(node(&h, "Motor").rect(), before, "nothing jumps");
}

#[test]
fn a_switch_of_a_bench_away_does_not_ask() {
    let mut h = page_on(egui::Theme::Dark, Shown::Gone, vec2(1200.0, 640.0));
    h.get(by().role(Role::Switch).label_contains("Motor"))
        .click();
    h.run_steps(ANSWER_STEPS + 3);
    assert_eq!(h.state().bench.closed, [true, false]);
}

#[test]
fn the_list_lights_a_node_on_the_canvas() {
    let mut h = page();
    assert_eq!(h.state().view.dimming(), 0.0, "nothing is dimmed at rest");
    h.get_all_by_label("Radio")
        .find(|n| n.rect().left() < CANVAS_LEFT)
        .expect("Radio is in the list")
        .hover();
    h.run_steps(60);
    assert!(
        h.state().view.dimming() > 0.9,
        "the rest of the diagram steps back"
    );
}

#[test]
fn scroll_zooms_at_the_pointer_and_fit_returns() {
    let mut h = page();
    let first = h.state().view.camera();
    node(&h, "Controller").hover();
    h.run_steps(1);
    h.event(egui::Event::MouseWheel {
        source: egui::MouseWheelSource::Wheel,
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 120.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    });
    h.run_steps(20);
    assert!(
        h.state().view.camera().zoom > first.zoom,
        "scrolling up zooms in"
    );
    h.get_by_label("Fit").click();
    h.run_steps(90);
    let zoom = h.state().view.camera().zoom;
    assert!((zoom - first.zoom).abs() < 1e-3, "{zoom} after Fit");
}

#[test]
fn copy_as_svg_puts_the_picture_on_the_clipboard() {
    let mut h = page();
    h.get_by_label("Copy as SVG").click();
    let mut copied = None;
    for _ in 0..4 {
        h.step();
        copied = copied.or_else(|| {
            h.output()
                .platform_output
                .commands
                .iter()
                .find_map(|c| match c {
                    egui::OutputCommand::CopyText(text) => Some(text.clone()),
                    _ => None,
                })
        });
    }
    let svg = copied.expect("the button copies");
    assert!(svg.starts_with("<svg"), "an SVG document");
    for title in ["Mains plug", "Power board", "Motor"] {
        assert!(svg.contains(title), "{title} is in it");
    }
}
