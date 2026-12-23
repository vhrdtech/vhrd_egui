use egui::{Rect, Vec2};

use super::*;
use crate::model::{Edge, Frame, Port, Row};

/// Every letter as wide as the next.
fn seven(text: &str, _: Font) -> f32 {
    text.chars().count() as f32 * 7.0
}

fn lay_out(d: &Diagram) -> Layout {
    Layout::new(d, &Style::default(), &mut seven)
}

/// Numbers that look random and are the same on every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides
    }
}

/// `count` nodes with rows and ports in nested frames, joined mostly to later ones and sometimes back.
fn tangle(seed: u64, count: usize) -> Diagram {
    let mut dice = Dice(seed);
    let mut d = Diagram::new();
    let frames = count / 12;
    for f in 0..frames {
        let frame = Frame::new(format!("f{f}"), format!("frame {f}"));
        d.frame(if f > 0 && dice.roll(3) == 0 {
            frame.parent(format!("f{}", dice.roll(f)))
        } else {
            frame
        });
    }
    for i in 0..count {
        let mut n = Node::new(format!("n{i}"), format!("node {i}"))
            .port(Port::left("in"))
            .port(Port::left("back").at(PortPlace::Title))
            .port(Port::right("out"))
            .port(Port::right("aux"));
        for r in 0..dice.roll(4) {
            n = n.row(Row::new(format!("row {r}"), "12.5 mA"));
        }
        if frames > 0 && dice.roll(3) > 0 {
            // Neighbours in the list are mostly in the same frame.
            n = n.frame(format!("f{}", (i / 12 + dice.roll(2)) % frames));
        }
        if dice.roll(10) == 0 {
            n = n.folded(true);
        }
        d.node(n);
    }
    for _ in 0..count * 5 / 4 {
        let a = dice.roll(count);
        let b = (a + 1 + dice.roll(20)).min(count - 1);
        let (a, b) = if dice.roll(12) == 0 { (b, a) } else { (a, b) };
        let from = ["out", "aux", "in"][dice.roll(9).saturating_sub(6)];
        let to = ["in", "back", "out"][dice.roll(9).saturating_sub(6)];
        d.edge(Edge::new((format!("n{a}"), from), (format!("n{b}"), to)));
    }
    d
}

fn is_apart(a: Rect, b: Rect) -> bool {
    a.max.x <= b.min.x || b.max.x <= a.min.x || a.max.y <= b.min.y || b.max.y <= a.min.y
}

/// What no picture may have, whatever the diagram.
fn check(d: &Diagram, l: &Layout, what: &str) {
    let r = &l.resolved;
    let p = &*l.placing;
    let around = |node: usize| -> Vec<usize> {
        std::iter::successors(r.nodes[node].1, |&f| r.frames[f].1).collect()
    };
    for a in 0..p.nodes.len() {
        for b in 0..a {
            let gap = p.nodes[a].expand(5.0);
            assert!(is_apart(gap, p.nodes[b]), "{what}: nodes {a} and {b} meet");
        }
        for (f, &frame) in p.frames.iter().enumerate() {
            if around(a).contains(&f) {
                assert!(
                    frame.contains_rect(p.nodes[a]),
                    "{what}: node {a} leaves frame {f}"
                );
            } else {
                assert!(
                    is_apart(frame, p.nodes[a]),
                    "{what}: node {a} is in frame {f}"
                );
            }
        }
    }
    for a in 0..p.frames.len() {
        for b in 0..a {
            let nested = r.frames_above(a).any(|f| f == b) || r.frames_above(b).any(|f| f == a);
            assert!(
                nested || is_apart(p.frames[a], p.frames[b]),
                "{what}: frames {a}, {b} meet"
            );
        }
    }
    assert_eq!(l.left_out(), 0, "{what}: every edge has a way");
    for (way, link) in p.ways.iter().zip(&r.links) {
        let id = &d.edges[link.edge].id;
        for (end, (node, port), side) in [
            (way[0], link.from, Side::Right),
            (way[way.len() - 1], link.to, Side::Left),
        ] {
            let side = port.map_or(side, |p| d.nodes[r.nodes[node].0].ports[p].side);
            let rect = p.nodes[node];
            let x = if side == Side::Left {
                rect.min.x
            } else {
                rect.max.x
            };
            assert!(
                end.x == x && rect.y_range().contains(end.y),
                "{what}: {id} ends off the side of its node"
            );
        }
        for s in way.windows(2) {
            assert!(
                (s[0].x == s[1].x) != (s[0].y == s[1].y),
                "{what}: {id} has a slanted or empty piece {s:?}"
            );
            let line = Rect::from_two_pos(s[0], s[1]);
            for (n, node) in p.nodes.iter().enumerate() {
                assert!(
                    is_apart(line, node.shrink(1.0)),
                    "{what}: {id} runs through node {n}"
                );
            }
            for (f, frame) in p.frames.iter().enumerate() {
                let own = around(link.from.0).contains(&f) || around(link.to.0).contains(&f);
                assert!(
                    own || is_apart(line, *frame),
                    "{what}: {id} runs through frame {f}, where it has no end"
                );
            }
        }
    }
}

/// How many pairs of edges from different ports, to different ports, lie on each other.
fn overlaps(l: &Layout) -> usize {
    let p = &*l.placing;
    let links = &l.resolved.links;
    let ends = |i: usize| [p.ways[i][0], p.ways[i][p.ways[i].len() - 1]];
    let mut count = 0;
    for a in 0..links.len() {
        for b in 0..a {
            // Edges of one port, or of a folded node's title, may share their way.
            if p.nets[a] == p.nets[b] || ends(a).iter().any(|e| ends(b).contains(e)) {
                continue;
            }
            let on = p.ways[a].windows(2).any(|s| {
                p.ways[b].windows(2).any(|t| {
                    let (s, t) = (
                        Rect::from_two_pos(s[0], s[1]),
                        Rect::from_two_pos(t[0], t[1]),
                    );
                    let both = s.intersect(t);
                    let along = |s: Rect, t: Rect| {
                        (s.width() == 0.0) == (t.width() == 0.0)
                            && both.width() + both.height() > 0.0
                    };
                    both.width() >= 0.0 && both.height() >= 0.0 && along(s, t)
                })
            });
            count += usize::from(on);
        }
    }
    count
}

/// The nodes by column (their middles), from top to bottom.
fn column_of(l: &Layout, id: &str) -> Rect {
    l.nodes()
        .find(|(n, _)| n.as_str() == id)
        .map_or(Rect::NOTHING, |n| n.1)
}

#[test]
fn nothing_overlaps_and_no_edge_runs_through_a_node() {
    for seed in 0..60 {
        for count in [2, 7, 30, 80] {
            let d = tangle(seed, count);
            let l = lay_out(&d);
            let what = format!("seed {seed}, {count} nodes");
            check(&d, &l, &what);
            assert_eq!(
                overlaps(&l),
                0,
                "{what}: edges of different ports lie on each other"
            );
        }
    }
}

#[test]
fn edges_lead_from_left_to_right() {
    let mut d = Diagram::new();
    for id in ["load", "rail", "source", "converter"] {
        d.node(Node::new(id, id));
    }
    d.edge(Edge::new("source", "converter"))
        .edge(Edge::new("converter", "rail"))
        .edge(Edge::new("rail", "load"))
        .edge(Edge::new("source", "load"));
    let l = lay_out(&d);
    let x = ["source", "converter", "rail", "load"].map(|id| column_of(&l, id).min.x);
    assert!(
        x.is_sorted_by(|a, b| a < b),
        "each after the one before: {x:?}"
    );
    let straight = l.edges().filter(|e| e.1.len() == 2).count();
    assert!(
        straight >= 3,
        "the chain is one straight line, {straight} edges are"
    );
}

#[test]
fn a_node_can_be_held_in_the_first_or_the_last_column() {
    let mut d = Diagram::new();
    d.node(Node::new("a", "a"))
        .node(Node::new("b", "b"))
        .node(Node::new("c", "c"))
        .node(Node::new("late", "late").column(Column::First))
        .node(Node::new("lamp", "lamp").column(Column::Last))
        .edge(Edge::new("a", "b"))
        .edge(Edge::new("b", "c"))
        .edge(Edge::new("c", "late"))
        .edge(Edge::new("a", "lamp"));
    let l = lay_out(&d);
    check(&d, &l, "held columns");
    let x = |id: &str| column_of(&l, id).center().x;
    assert_eq!(
        x("late"),
        x("a"),
        "held in the first column against its edge"
    );
    assert_eq!(x("lamp"), x("c"), "held in the last column");
}

#[test]
fn edges_from_one_port_share_their_way_until_they_part() {
    let mut d = Diagram::new();
    d.node(Node::new("rail", "rail").port(Port::right("out")));
    for i in 0..4 {
        d.node(Node::new(format!("load{i}"), "load"));
        d.edge(Edge::new(("rail", "out"), format!("load{i}").as_str()));
    }
    let l = lay_out(&d);
    let turns: Vec<f32> = l
        .edges()
        .filter(|e| e.1.len() > 2)
        .map(|e| e.1[1].x)
        .collect();
    assert!(
        turns.len() >= 3 && turns.iter().all(|&x| x == turns[0]),
        "all turn at the same place: {turns:?}"
    );
    assert_eq!(
        l.placing.marks.len(),
        2,
        "a dot at the two inner loads, one of them straight ahead, none at the corners: {:?}",
        l.placing.marks
    );
}

#[test]
fn a_tree_and_a_ladder_have_no_crossing() {
    let mut d = Diagram::new();
    for i in 0..15 {
        d.node(Node::new(format!("t{i}"), "tree"));
    }
    // Given from the last to the first, so the order has work to do.
    for i in (1..15).rev() {
        d.edge(Edge::new(
            format!("t{}", (i - 1) / 2).as_str(),
            format!("t{i}").as_str(),
        ));
    }
    for i in 0..6 {
        d.node(Node::new(format!("a{i}"), "a"))
            .node(Node::new(format!("b{}", 5 - i), "b"));
        d.edge(Edge::new(
            format!("a{i}").as_str(),
            format!("b{i}").as_str(),
        ));
    }
    let l = lay_out(&d);
    assert_eq!(crossings(&l), 0, "both can be drawn without one");
}

/// How often two edges cross.
fn crossings(l: &Layout) -> usize {
    let ways = &l.placing.ways;
    let mut count = 0;
    for a in 0..ways.len() {
        for b in (0..ways.len()).filter(|&b| l.placing.nets[a] != l.placing.nets[b]) {
            for s in ways[a].windows(2).filter(|s| s[0].x == s[1].x) {
                for t in ways[b].windows(2).filter(|t| t[0].y == t[1].y) {
                    let (s, t) = (
                        Rect::from_two_pos(s[0], s[1]),
                        Rect::from_two_pos(t[0], t[1]),
                    );
                    count += usize::from(
                        t.min.x < s.min.x
                            && s.min.x < t.max.x
                            && s.min.y < t.min.y
                            && t.min.y < s.max.y,
                    );
                }
            }
        }
    }
    count
}

#[test]
fn a_switch_has_a_straight_piece_at_the_end_of_its_edge() {
    for seed in 0..20 {
        let mut d = tangle(seed, 30);
        for e in d.edges.iter_mut().step_by(3) {
            e.switch = Some(crate::Switch::Open);
        }
        let l = lay_out(&d);
        check(&d, &l, "with switches");
        let style = Style::default();
        let least = style.arrow_room() + style.switch;
        for (link, way) in l.resolved.links.iter().zip(&l.placing.ways) {
            let e = &d.edges[link.edge];
            let [.., before, last] = way[..] else {
                continue;
            };
            let long = (last - before).length();
            assert!(
                e.switch.is_none() || (before.y == last.y && long >= least),
                "seed {seed}: {} ends in {long} points",
                e.id
            );
        }
    }
}

#[test]
fn a_state_moves_nothing() {
    let mut d = tangle(4, 30);
    for n in &mut d.nodes {
        n.flow = Some(crate::Flow::Live);
    }
    let first = lay_out(&d);
    d.nodes[3].state = crate::State::trouble("tripped", "too much current");
    d.nodes[4].state = crate::State::unread("not read yet");
    d.nodes[5].flow = Some(crate::Flow::Idle);
    d.edges[2].state = crate::State::warning("near", "close to its limit");
    let next = first.next(&d, &Style::default(), &mut seven);
    assert!(next.is_placed_as(&first), "a state changes the look only");
}

#[test]
fn the_same_diagram_gives_the_same_picture() {
    let d = tangle(5, 80);
    let (a, b) = (lay_out(&d), lay_out(&d));
    assert_eq!(a.placing, b.placing, "to the last point");
}

/// The share of node pairs that keep their order from left to right and from top to bottom.
fn kept(a: &Layout, b: &Layout) -> f32 {
    let after: BTreeMap<&NodeId, Rect> = b.nodes().collect();
    let both: Vec<(Rect, Rect)> = a
        .nodes()
        .filter_map(|(id, r)| Some((r, *after.get(id)?)))
        .collect();
    let (mut same, mut all) = (0, 0);
    for (i, x) in both.iter().enumerate() {
        for y in &both[..i] {
            let order = |a: Rect, b: Rect| {
                let d = a.center() - b.center();
                // Side by side counts as either.
                [d.x, d.y].map(|v| if v.abs() < 20.0 { 0.0 } else { v.signum() })
            };
            let (before, after) = (order(x.0, y.0), order(x.1, y.1));
            all += 2;
            for i in 0..2 {
                same += usize::from(before[i] * after[i] >= 0.0);
            }
        }
    }
    same as f32 / all as f32
}

#[test]
fn a_small_change_moves_little() {
    let mut worst = (1.0, String::new());
    let mut sum = 0.0;
    let mut runs = 0;
    for seed in 0..30 {
        let d = tangle(seed, 60);
        let before = lay_out(&d);
        let mut leaf = d.clone();
        leaf.node(Node::new("new", "new"));
        leaf.edge(Edge::new("n20", "new"));
        let mut edge = d.clone();
        edge.edge(Edge::new("n10", "n25"));
        let mut gone = d.clone();
        gone.edges.remove(30);
        for (what, d) in [("a leaf", leaf), ("an edge", edge), ("an edge less", gone)] {
            let k = kept(&before, &lay_out(&d));
            sum += k;
            runs += 1;
            if k < worst.0 {
                worst = (k, format!("{what}, seed {seed}"));
            }
        }
    }
    let mean = sum / runs as f32;
    assert!(
        mean > 0.93 && worst.0 > 0.75,
        "pairs of nodes that keep their order: {mean:.3} on average, {} with {}",
        worst.0,
        worst.1
    );
}

#[test]
fn folding_a_node_keeps_every_order() {
    for seed in 0..20 {
        let mut d = tangle(seed, 60);
        for n in &mut d.nodes {
            n.folded = Some(false);
        }
        let before = lay_out(&d);
        d.nodes[17].folded = Some(true);
        let after = lay_out(&d);
        let place = |l: &Layout, n: usize| l.placing.nodes[n].center();
        for a in 0..d.nodes.len() {
            for b in 0..a {
                let nodes = &before.resolved.nodes;
                let (x, y) = (place(&before, a), place(&before, b));
                if nodes[a].1 != nodes[b].1 || x.x != y.x {
                    continue;
                }
                let (x2, y2) = (place(&after, a), place(&after, b));
                assert!(
                    x2.x == y2.x && (x.y < y.y) == (x2.y < y2.y),
                    "seed {seed}: nodes {a} and {b} change their order in the column"
                );
            }
        }
    }
}

#[test]
fn a_changed_number_moves_nothing() {
    let with = |value: &str| {
        let mut d = tangle(3, 30);
        d.node(Node::new("meter", "meter").row(Row::new("current", value)));
        d.edge(Edge::new("n1", "meter"));
        d
    };
    let first = lay_out(&with("1250.5 mA"));
    let mut style = Style::default();
    let next = first.next(&with("9 mA"), &style, &mut seven);
    assert!(next.is_placed_as(&first), "a shorter one keeps the width");
    style.node_gap += 4.0;
    let other = next.next(&with("9 mA"), &style, &mut seven);
    assert!(
        !other.is_placed_as(&next),
        "another style lays it out again"
    );
}

#[test]
fn an_edge_crosses_a_frame_at_its_pin() {
    let mut d = Diagram::new();
    d.frame(Frame::new("board", "board"))
        .frame(Frame::new("part", "part").parent("board"))
        .node(Node::new("in", "in"))
        .node(Node::new("chip", "chip").frame("part"))
        .edge(Edge::new("in", "chip"));
    let l = lay_out(&d);
    check(&d, &l, "nested");
    let frames: Vec<Rect> = l.frames().map(|f| f.1).collect();
    let xs: Vec<f32> = l.placing.marks.iter().map(|p| p.at.x).collect();
    assert_eq!(
        xs,
        [frames[0].min.x, frames[1].min.x],
        "a pin on the left line of each"
    );
    assert_eq!(
        l.edges().next().map(|e| e.1.len()),
        Some(2),
        "straight through both"
    );
}

#[test]
fn odd_diagrams_have_a_picture_too() {
    let empty = lay_out(&Diagram::new());
    assert_eq!(empty.bounds(), None, "nothing to show");
    let mut d = Diagram::new();
    d.frame(Frame::new("f", "an empty frame with a long title"))
        .node(
            Node::new("a", "a")
                .port(Port::left("in"))
                .port(Port::right("out")),
        )
        .edge(Edge::new(("a", "out"), ("a", "in")))
        .edge(Edge::new("a", "a"));
    let l = lay_out(&d);
    check(&d, &l, "an edge to itself");
    let frame = l.frames().next().map_or(Vec2::ZERO, |f| f.1.size());
    assert!(frame.x > 200.0, "wide enough for its title: {frame}");
    assert!(
        l.bounds()
            .is_some_and(|b| b.min.y == 0.0 && (0.0..40.0).contains(&b.min.x)),
        "starts near the origin: {:?}",
        l.bounds()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a native test measures the layout's time; no wasm build runs it"
)]
fn three_hundred_nodes_take_under_fifty_milliseconds() {
    let d = tangle(1, 300);
    // The best of a few runs: a busy machine only ever adds time.
    let best = (0..10)
        .map(|_| {
            let start = std::time::Instant::now();
            std::hint::black_box(lay_out(&d));
            start.elapsed()
        })
        .min();
    let limit = std::time::Duration::from_millis(50);
    assert!(best.is_some_and(|b| b < limit), "took {best:?}");
}
