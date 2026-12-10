//! The layout settles, keeps clusters apart and nodes from overlapping, and keeps places across changes.

use egui::pos2;

use super::*;
use crate::model::{Cluster, Edge, Member, Node};

/// `clusters` clusters of `per` nodes: a parent tree inside each, a few edges across, one hyperedge over the
/// first node of every cluster, one node outside clusters tied to the roots. The demo's agent graph in small.
fn agents(clusters: usize, per: usize) -> Graph {
    let mut g = Graph::new();
    g.node(Node::new("person", "person").radius(12.0));
    for c in 0..clusters {
        g.cluster(Cluster::new(format!("pc{c}"), format!("PC {c}")));
        for s in 0..per {
            let id = format!("s{c}.{s}");
            g.node(
                Node::new(id.as_str(), id.as_str())
                    .cluster(format!("pc{c}"))
                    .radius(if s == 0 { 11.0 } else { 8.0 }),
            );
            if s == 0 {
                g.edge(Edge::new(id.as_str(), "person").directed());
            } else {
                g.edge(Edge::new(id.as_str(), format!("s{c}.{}", (s - 1) / 2)).directed());
            }
            if s % 3 == 2 && c + 1 < clusters {
                g.edge(Edge::new(id.as_str(), format!("s{}.{s}", c + 1)).dashed());
            }
        }
    }
    g.hyperedge(
        Node::new("#land", "#land"),
        (0..clusters).map(|c| Member::new(format!("s{c}.1"))),
    );
    g
}

/// The demo's size: 5 clusters, 49 nodes in them, the person and one group: 51 nodes in all.
fn fifty() -> Graph {
    let g = agents(5, 9);
    assert_eq!(g.nodes().len(), 47);
    let mut g = agents(5, 9);
    g.node(Node::new("convo", "conversation"))
        .edge(Edge::new("convo", "person"))
        .node(Node::new("idle", "idle session").cluster("pc4"))
        .node(Node::new("idle2", "idle session").cluster("pc3"))
        .edge(Edge::new("idle", "s4.0"));
    assert_eq!(g.nodes().len(), 50);
    g
}

fn settled(g: &Graph) -> (Layout, u32) {
    let mut l = Layout::default();
    assert!(l.sync(g));
    let steps = l.run(STEPS_MAX);
    (l, steps)
}

fn radius_of(g: &Graph, id: &NodeId) -> f32 {
    g.node_by(id)
        .expect("the layout's node is in the graph")
        .drawn_radius()
}

/// Fails with the pair when two nodes overlap; `slack` points of the gap may be missing.
fn assert_no_overlap(g: &Graph, l: &Layout, slack: f32) {
    let nodes: Vec<_> = l.positions().collect();
    for (i, (a, pa)) in nodes.iter().enumerate() {
        for (b, pb) in &nodes[i + 1..] {
            let min = radius_of(g, a) + radius_of(g, b) + l.params().node_gap - slack;
            let d = pa.distance(*pb);
            assert!(d >= min, "{a} and {b} are {d:.1} apart, under {min:.1}");
        }
    }
}

/// Fails when two cluster outlines come closer than half the gap, or a node outside clusters sits in one.
fn assert_clusters_apart(g: &Graph, l: &Layout) {
    let gap = l.params().cluster_gap * 0.5;
    let hulls: Vec<_> = l.hulls().filter(|(_, h)| h.members > 0).collect();
    assert_eq!(hulls.len(), g.clusters().len(), "every cluster holds nodes");
    for (i, (a, ha)) in hulls.iter().enumerate() {
        for (b, hb) in &hulls[i + 1..] {
            let d = ha.center.distance(hb.center) - ha.radius - hb.radius;
            assert!(
                d >= gap,
                "outlines of {a} and {b} are {d:.1} apart, under {gap:.1}"
            );
        }
    }
    for n in g.nodes().iter().filter(|n| n.cluster.is_none()) {
        let p = l.position(&n.id).expect("every node has a place");
        for (c, h) in &hulls {
            let d = h.center.distance(p) - h.radius - n.drawn_radius();
            assert!(d >= 0.0, "{} sits {:.1} inside cluster {c}", n.id, -d);
        }
    }
}

#[test]
fn fifty_nodes_in_five_clusters_settle_within_300_steps() {
    let g = fifty();
    let (mut l, steps) = settled(&g);
    assert_eq!(l.phase(), Phase::Settled, "after {steps} steps");
    assert!(steps <= 300, "settled after {steps} steps");
    assert!(
        l.motion() < l.params().settle_motion,
        "the last step moved {:.2} points in all",
        l.motion()
    );
    // Settled means still: 50 more steps move no node by a point.
    let before: Vec<Pos2> = l.positions().map(|(_, p)| p).collect();
    for _ in 0..50 {
        l.step();
    }
    let moved = l
        .positions()
        .zip(&before)
        .map(|((_, p), b)| p.distance(*b))
        .fold(0.0, f32::max);
    assert!(moved < 1.0, "a node moved {moved:.2} points after settling");
}

#[test]
fn settled_clusters_stay_apart_and_nodes_do_not_overlap() {
    let g = fifty();
    let (l, _) = settled(&g);
    assert_clusters_apart(&g, &l);
    assert_no_overlap(&g, &l, 0.5);
}

#[test]
fn larger_graphs_settle_apart_too() {
    for (clusters, per) in [(1, 30), (2, 3), (8, 20), (12, 4)] {
        let g = agents(clusters, per);
        let (l, steps) = settled(&g);
        assert_eq!(l.phase(), Phase::Settled, "{clusters}x{per}: {steps} steps");
        assert_clusters_apart(&g, &l);
        assert_no_overlap(&g, &l, 0.5);
    }
}

#[test]
fn a_cluster_lies_inside_its_outline() {
    let g = fifty();
    let (l, _) = settled(&g);
    for n in g.nodes() {
        let Some(c) = &n.cluster else { continue };
        let h = l.hull(c).expect("the node's cluster has an outline");
        let p = l.position(&n.id).expect("every node has a place");
        assert!(
            h.center.distance(p) + n.drawn_radius() <= h.radius + 1e-3,
            "{} is outside {c}",
            n.id
        );
    }
}

#[test]
fn the_same_graph_gives_the_same_layout() {
    let g = fifty();
    let (a, sa) = settled(&g);
    let (b, sb) = settled(&g);
    assert_eq!(sa, sb);
    assert!(a.positions().eq(b.positions()));
}

#[test]
fn a_new_node_leaves_the_others_near_their_places() {
    let mut g = fifty();
    let (mut l, _) = settled(&g);
    let before: HashMap<NodeId, Pos2> = l.positions().map(|(id, p)| (id.clone(), p)).collect();
    g.node(Node::new("new", "new session").cluster("pc2"))
        .edge(Edge::new("new", "s2.0"));
    assert!(l.sync(&g), "a new node is a change");
    assert!(!l.sync(&g), "the same graph again is none");
    assert!(l.is_moving());
    for (id, p) in l.positions() {
        if let Some(b) = before.get(id) {
            assert_eq!(*b, p, "{id} keeps its place until the layout steps");
        }
    }
    let hull = l.hull(&"pc2".into()).expect("pc2 holds nodes");
    let new = l.position(&"new".into()).expect("the new node has a place");
    assert!(
        hull.center.distance(new) < hull.radius,
        "the new node starts in its cluster"
    );
    l.run(STEPS_MAX);
    assert_eq!(l.phase(), Phase::Settled);
    let mean = l
        .positions()
        .filter_map(|(id, p)| before.get(id).map(|b| b.distance(p)))
        .sum::<f32>()
        / before.len() as f32;
    assert!(
        mean < 20.0,
        "the old nodes moved {mean:.1} points on average"
    );
    assert_clusters_apart(&g, &l);
    assert_no_overlap(&g, &l, 0.5);
}

#[test]
fn a_pinned_node_stays_where_it_is_held() {
    let g = fifty();
    let (mut l, _) = settled(&g);
    let id: NodeId = "s1.0".into();
    let at = pos2(500.0, -300.0);
    l.pin(&id, Some(at));
    assert!(l.is_moving(), "a drag warms the layout");
    for _ in 0..100 {
        l.step();
    }
    assert_eq!(l.position(&id), Some(at));
    assert!(l.is_moving(), "a held node keeps the layout warm");
    l.pin(&id, None);
    l.run(STEPS_MAX);
    assert_eq!(l.phase(), Phase::Settled, "let go, it settles again");
}

#[test]
fn advance_runs_the_steps_a_frame_asks_for_within_the_budget() {
    let g = fifty();
    let mut l = Layout::default();
    l.sync(&g);
    assert_eq!(
        l.advance(1.0 / 60.0),
        10,
        "600 steps a second at 60 frames a second"
    );
    assert_eq!(
        l.advance(1.0),
        STEPS_PER_FRAME_MAX,
        "a long frame runs at most the cap"
    );
    assert_eq!(
        l.advance(0.0),
        1,
        "a moving layout steps at least once a frame"
    );
    l.run(STEPS_MAX);
    assert_eq!(l.advance(1.0 / 60.0), 0, "a settled layout costs nothing");
}

#[test]
fn restart_lays_out_again_from_the_start() {
    let g = fifty();
    let (mut l, steps) = settled(&g);
    l.restart();
    assert!(l.is_moving());
    assert_eq!(l.run(STEPS_MAX), steps, "the same start, the same steps");
}

#[test]
fn empty_and_single_graphs_settle_at_once() {
    let mut l = Layout::default();
    assert!(l.sync(&Graph::new()));
    l.run(10);
    assert!(!l.is_moving());
    assert_eq!(l.bounds(), Rect::NOTHING);
    let mut g = Graph::new();
    g.node(Node::new("a", "A"));
    assert!(l.sync(&g));
    l.run(STEPS_MAX);
    assert_eq!(l.phase(), Phase::Settled);
}

#[test]
fn held_heat_keeps_the_layout_moving_past_the_step_limit() {
    let g = fifty();
    let mut l = Layout::default();
    l.sync(&g);
    l.hold_heat(0.3);
    assert_eq!(l.run(STEPS_MAX + 10), STEPS_MAX + 10);
    assert_eq!(l.phase(), Phase::Moving);
    l.hold_heat(0.0);
    l.run(STEPS_MAX);
    assert_eq!(l.phase(), Phase::Settled, "let go, it settles");
}
