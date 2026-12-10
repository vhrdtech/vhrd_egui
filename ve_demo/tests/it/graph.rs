//! The graph canvas driven as a person would: hover for tooltips, click to select, Esc to clear, scroll to zoom,
//! the problems under their fold; and the demo's 50 nodes settling within a second at 60 frames a second.

use egui::accesskit::Role;
use egui::{Key, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use ve_graph::{Cluster, Edge, Graph, GraphView, Item, Node, NodeId};

/// Frames at 60 a second, as the done-criterion counts them.
const STEP_DT: f32 = 1.0 / 60.0;

/// Two nodes in a cluster, one outside, an edge to each.
fn small() -> Graph {
    let mut g = Graph::new();
    g.cluster(Cluster::new("pc1", "pc1").tooltip("12 cores"))
        .node(
            Node::new("a", "fix-io")
                .cluster("pc1")
                .tooltip("working, opus"),
        )
        .node(Node::new("b", "io-i2c").cluster("pc1"))
        .node(Node::new("c", "person"))
        .edge(
            Edge::new("a", "b")
                .directed()
                .tooltip("parent: spawned by it"),
        )
        .edge(Edge::new("a", "c"));
    g
}

/// A canvas on `graph`, run until its layout has settled.
fn canvas(graph: Graph) -> Harness<'static, GraphView> {
    let mut h = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        .with_step_dt(STEP_DT)
        .build_ui_state(
            move |ui, view: &mut GraphView| {
                ve_theme::setup(ui.ctx());
                view.show(ui, &graph);
            },
            GraphView::new("test"),
        );
    for _ in 0..120 {
        h.step();
        if !h.state().layout().is_moving() {
            break;
        }
    }
    h.run_steps(30);
    assert!(
        !h.state().layout().is_moving(),
        "the small graph settles in two seconds"
    );
    h
}

/// Where node `id` is drawn.
fn screen_of(h: &Harness<'_, GraphView>, id: &str) -> Pos2 {
    let rect = h.get_by_label_contains("graph:").rect();
    let at = h
        .state()
        .layout()
        .position(&NodeId::from(id))
        .expect("the node is laid out");
    h.state().camera().to_screen(rect, at)
}

#[test]
fn hovering_a_node_shows_its_tooltip() {
    let mut h = canvas(small());
    h.get(by().role(Role::Button).label("fix-io")).hover();
    h.run_steps(60);
    h.get_by_label("working, opus");
    h.get_by_label_contains("drag to move it, click to select");
}

#[test]
fn a_click_selects_a_node_and_esc_clears_it() {
    let mut h = canvas(small());
    h.get(by().role(Role::Button).label("io-i2c")).click();
    h.run_steps(2);
    assert_eq!(h.state().selected(), Some(&Item::Node("b".into())));
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().selected(), None);
}

#[test]
fn hovering_an_edge_shows_its_ends_and_tooltip() {
    let mut h = canvas(small());
    let middle = screen_of(&h, "a").lerp(screen_of(&h, "b"), 0.5);
    h.hover_at(middle);
    h.run_steps(60);
    h.get_by_label("fix-io → io-i2c");
    h.get_by_label("parent: spawned by it");
}

#[test]
fn scrolling_zooms_at_the_pointer_and_stops_following() {
    let mut h = canvas(small());
    let before = h.state().camera().zoom;
    let rect = h.get_by_label_contains("graph:").rect();
    h.hover_at(rect.center() + vec2(40.0, 30.0));
    h.run();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(10);
    assert!(
        h.state().camera().zoom > before * 1.2,
        "zoomed in: {before} to {}",
        h.state().camera().zoom
    );
    assert!(
        !h.state().is_following(),
        "a zoom of one's own stops the view following the layout"
    );
    h.get(by().role(Role::Button).label("Fit")).click();
    h.run_steps(60);
    assert!(h.state().is_following(), "Fit follows again");
}

#[test]
fn problems_are_listed_under_a_fold() {
    let mut g = small();
    g.edge(Edge::new("a", "nowhere"))
        .node(Node::new("a", "again"));
    let mut h = canvas(g);
    h.get_by_label_contains("2 problems in the graph's data")
        .click();
    h.run_steps(3);
    h.get_by_label_contains("nowhere");
    h.get_by_label_contains("node a is given twice");
}

#[test]
fn the_demo_graph_settles_within_a_second_at_sixty_frames() {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 800.0))
        .with_step_dt(STEP_DT)
        .build_ui_state(
            |ui, page: &mut ve_demo::pages::graph::Page| {
                ve_theme::setup(ui.ctx());
                page.ui(ui);
            },
            ve_demo::pages::graph::Page::new(),
        );
    h.run_steps(60);
    h.get_by_label_contains("graph: 50 nodes");
    let settle = h.state().last.expect("the layout settled within 60 frames");
    assert!(settle.secs < 1.0, "{settle:?}");
    h.get_by_label_contains("settled in");
}
