//! Where everything lands on the screen, what the pointer is on, and the drawing.

use std::collections::HashMap;

use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, TextStyle, Ui, Vec2, vec2,
};
use ve_theme::Tokens;

use super::{Camera, EDGE_HIT, Item, LABELS_ZOOM_MIN, flow};
use crate::layout::Layout;
use crate::model::{Cluster, Edge, Graph, NodeKind, Resolved};

/// Bend between two edges joining the same two nodes, in screen points.
const BEND_STEP: f32 = 14.0;

/// Points of a drawn edge's curve.
const CURVE_POINTS: usize = 12;

/// How much of its colour a node or edge outside the lit ones keeps.
const DIM: f32 = 0.22;

/// The graph in screen positions for one frame.
pub(super) struct Geometry {
    /// Centre of each drawn node.
    pub nodes: Vec<Pos2>,
    /// Radius of each drawn node, in screen points.
    pub radii: Vec<f32>,
    /// Each drawn edge as a polyline from the outline of one end to the outline of the other.
    pub edges: Vec<Vec<Pos2>>,
    /// Each drawn cluster's outline: centre, radius; `None` for a cluster without nodes.
    pub hulls: Vec<Option<(Pos2, f32)>>,
}

impl Geometry {
    pub fn new(graph: &Graph, r: &Resolved, layout: &Layout, camera: Camera, rect: Rect) -> Self {
        let nodes: Vec<Pos2> = r
            .nodes
            .iter()
            .map(|&gi| {
                let p = layout.position(&graph.nodes()[gi].id).unwrap_or(Pos2::ZERO);
                camera.to_screen(rect, p)
            })
            .collect();
        let radii: Vec<f32> = r
            .nodes
            .iter()
            .map(|&gi| graph.nodes()[gi].drawn_radius() * camera.zoom)
            .collect();
        // Edges between the same two nodes, either way, bend apart.
        let mut pairs: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        for &(_, a, b) in &r.edges {
            pairs.entry((a.min(b), a.max(b))).or_default().1 += 1;
        }
        let edges = r
            .edges
            .iter()
            .map(|&(_, a, b)| {
                let (nth, count) = pairs.get_mut(&(a.min(b), a.max(b))).map_or((0, 1), |e| {
                    e.0 += 1;
                    (e.0 - 1, e.1)
                });
                let mut bend = (nth as f32 - (count as f32 - 1.0) * 0.5) * BEND_STEP;
                if a > b {
                    // The normal flips with the direction; keep each edge on its own side.
                    bend = -bend;
                }
                curve(nodes[a], radii[a], nodes[b], radii[b], bend)
            })
            .collect();
        let hulls = r
            .clusters
            .iter()
            .map(|&ci| {
                layout
                    .hull(&graph.clusters()[ci].id)
                    .map(|h| (camera.to_screen(rect, h.center), h.radius * camera.zoom))
            })
            .collect();
        Self {
            nodes,
            radii,
            edges,
            hulls,
        }
    }

    /// The edge within reach of `p`, the nearest one; else the cluster whose outline holds `p`.
    pub fn item_at(&self, graph: &Graph, r: &Resolved, p: Pos2) -> Option<Item> {
        let mut best: Option<(f32, usize)> = None;
        for (k, line) in self.edges.iter().enumerate() {
            let width = graph.edges()[r.edges[k].0].width;
            let reach = EDGE_HIT.max(width * 0.5 + 3.0);
            let d = distance_to_line(line, p);
            if d <= reach && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, k));
            }
        }
        if let Some((_, k)) = best {
            return Some(Item::Edge(Resolved::edge_id(graph, r.edges[k].0)));
        }
        // The smallest outline that holds the point: the one drawn on top where outlines meet.
        self.hulls
            .iter()
            .enumerate()
            .filter_map(|(c, h)| h.map(|(at, rad)| (c, at, rad)))
            .filter(|&(_, at, rad)| at.distance(p) <= rad)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(c, _, _)| Item::Cluster(graph.clusters()[r.clusters[c]].id.clone()))
    }

    /// How far `p` is from `item`'s body, in screen points; 0 on it, infinite for a cluster or an unknown item.
    pub fn off(&self, graph: &Graph, r: &Resolved, item: &Item, p: Pos2) -> f32 {
        match item {
            Item::Node(id) => r.index.get(id).map_or(f32::INFINITY, |&i| {
                (self.nodes[i].distance(p) - self.radii[i].max(4.0)).max(0.0)
            }),
            Item::Edge(id) => (0..self.edges.len())
                .find(|&k| Resolved::edge_id(graph, r.edges[k].0) == *id)
                .map_or(f32::INFINITY, |k| distance_to_line(&self.edges[k], p)),
            Item::Cluster(_) => f32::INFINITY,
        }
    }

    /// Draws outlines, edges, nodes and labels; what `lit` refers to and its neighbours in full colour, the rest
    /// dimmed by `level` (0 to 1), `selected` ringed. `phases` holds each edge's flow phase.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &self,
        painter: Painter,
        graph: &Graph,
        r: &Resolved,
        look: &Look,
        lit: Option<&Item>,
        level: f32,
        phases: &[Option<f32>],
        selected: Option<&Item>,
    ) {
        let dim = 1.0 - level.clamp(0.0, 1.0) * (1.0 - DIM);
        let focus = lit.map(|item| Focus::of(item, graph, r));
        let node_on = |i: usize| focus.as_ref().is_none_or(|f| f.nodes[i]);
        let edge_on = |k: usize| focus.as_ref().is_none_or(|f| f.edges[k]);

        for (c, hull) in self.hulls.iter().enumerate() {
            let Some((at, rad)) = *hull else { continue };
            let cluster = &graph.clusters()[r.clusters[c]];
            let color = cluster.color.unwrap_or(look.cluster);
            let item = Item::Cluster(cluster.id.clone());
            let width = if lit == Some(&item) { 2.0 } else { 1.0 };
            painter.circle(
                at,
                rad,
                color.gamma_multiply(0.07),
                Stroke::new(width, color.gamma_multiply(0.7)),
            );
            if selected == Some(&item) {
                painter.circle_stroke(at, rad + 3.0, Stroke::new(2.0, look.focus));
            }
            painter.text(
                at - vec2(0.0, rad + 2.0),
                Align2::CENTER_BOTTOM,
                &cluster.label,
                look.cluster_font.clone(),
                color,
            );
        }

        for (k, line) in self.edges.iter().enumerate() {
            let e = &graph.edges()[r.edges[k].0];
            let mut color = e.color.unwrap_or(look.edge);
            if !edge_on(k) {
                color = color.gamma_multiply(dim);
            }
            let is_selected = matches!(selected, Some(Item::Edge(id)) if graph.edge_by(id).is_some_and(|x| std::ptr::eq(x, e)));
            let width = e.width.clamp(0.5, 12.0) * look.scale;
            if is_selected {
                painter.add(Shape::line(
                    line.clone(),
                    Stroke::new(width + 4.0, look.focus),
                ));
            }
            let stroke = Stroke::new(width, color);
            if e.dashed {
                painter.extend(Shape::dashed_line(line, stroke, 6.0, 4.0));
            } else {
                painter.add(Shape::line(line.clone(), stroke));
            }
            if e.directed
                && let [.., before, end] = line.as_slice()
            {
                arrow(&painter, *before, *end, width, color);
            }
            if let Some(phase) = phases[k] {
                let mut ink = e.color.unwrap_or(look.text);
                if !edge_on(k) {
                    ink = ink.gamma_multiply(dim);
                }
                let radius = width * 0.5 + 1.3;
                flow::dots(line, e.flow, phase, |p| {
                    painter.circle_filled(p, radius, ink);
                });
            }
        }

        for (i, &gi) in r.nodes.iter().enumerate() {
            let node = &graph.nodes()[gi];
            let at = self.nodes[i];
            let rad = self.radii[i];
            let mut color = node.color.unwrap_or(look.node);
            let on = node_on(i);
            if !on {
                color = color.gamma_multiply(dim);
            }
            match node.kind {
                NodeKind::Point => {
                    painter.circle(at, rad, color, Stroke::new(1.5, look.bg));
                }
                NodeKind::Group => {
                    let rect = Rect::from_center_size(at, Vec2::splat(rad * 2.0));
                    painter.rect(
                        rect,
                        rad * 0.35,
                        look.surface,
                        Stroke::new(2.0, color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            let item = Item::Node(node.id.clone());
            if selected == Some(&item) {
                painter.circle_stroke(at, rad + 4.0, Stroke::new(2.0, look.focus));
            } else if lit == Some(&item) {
                painter.circle_stroke(at, rad + 3.0, Stroke::new(1.5, look.text));
            }
            let labelled = look.all_labels || focus.as_ref().is_some_and(|f| f.nodes[i]);
            if labelled && !node.label.is_empty() {
                let ink = if on {
                    look.text
                } else {
                    look.text.gamma_multiply((dim * 1.5).min(1.0))
                };
                painter.text(
                    at + vec2(0.0, rad + 2.0),
                    Align2::CENTER_TOP,
                    &node.label,
                    look.font.clone(),
                    ink,
                );
            }
        }
    }
}

/// The colours and fonts of a frame, from the theme.
pub(super) struct Look {
    node: Color32,
    edge: Color32,
    cluster: Color32,
    text: Color32,
    focus: Color32,
    bg: Color32,
    surface: Color32,
    font: FontId,
    cluster_font: FontId,
    /// Stroke widths grow and shrink with the zoom, within limits.
    scale: f32,
    all_labels: bool,
}

impl Look {
    pub fn new(tokens: &Tokens, ui: &Ui, zoom: f32) -> Self {
        let c = &tokens.colors;
        Self {
            node: c.cat[0],
            edge: c.line_strong,
            cluster: c.text_muted,
            text: c.text,
            focus: c.focus,
            bg: c.bg,
            surface: c.surface,
            font: TextStyle::Small.resolve(ui.style()),
            cluster_font: TextStyle::Body.resolve(ui.style()),
            scale: zoom.clamp(0.5, 2.0),
            all_labels: zoom >= LABELS_ZOOM_MIN,
        }
    }
}

/// The nodes and edges lit with an item: a node with its neighbours and edges, an edge with its ends, a
/// cluster with its nodes and their edges.
struct Focus {
    nodes: Vec<bool>,
    edges: Vec<bool>,
}

impl Focus {
    fn of(item: &Item, graph: &Graph, r: &Resolved) -> Self {
        let mut f = Self {
            nodes: vec![false; r.nodes.len()],
            edges: vec![false; r.edges.len()],
        };
        match item {
            Item::Node(id) => {
                if let Some(&i) = r.index.get(id) {
                    f.nodes[i] = true;
                    for (k, &(_, a, b)) in r.edges.iter().enumerate() {
                        if a == i || b == i {
                            f.edges[k] = true;
                            f.nodes[a] = true;
                            f.nodes[b] = true;
                        }
                    }
                }
            }
            Item::Edge(id) => {
                let edge = graph.edge_by(id);
                for (k, &(e, a, b)) in r.edges.iter().enumerate() {
                    if edge.is_some_and(|x| std::ptr::eq(x, &graph.edges()[e])) {
                        f.edges[k] = true;
                        f.nodes[a] = true;
                        f.nodes[b] = true;
                    }
                }
            }
            Item::Cluster(id) => {
                let c = r
                    .clusters
                    .iter()
                    .position(|&ci| &graph.clusters()[ci].id == id);
                for (i, &ci) in r.cluster_of.iter().enumerate() {
                    f.nodes[i] = c.is_some() && ci == c;
                }
                for (k, &(_, a, b)) in r.edges.iter().enumerate() {
                    f.edges[k] = f.nodes[a] || f.nodes[b];
                }
            }
        }
        f
    }
}

/// A curve from the outline of the node at `a` to the outline of the node at `b`, its middle `bend` points off
/// the straight line, to one side for a positive bend and the other for a negative one.
fn curve(a: Pos2, ra: f32, b: Pos2, rb: f32, bend: f32) -> Vec<Pos2> {
    let chord = b - a;
    let len = chord.length();
    if len < 1e-3 {
        return vec![a, b];
    }
    let normal = chord.rot90() / len;
    // A quadratic Bézier's middle lies half way to its control point.
    let control = a + chord * 0.5 + normal * (bend * 2.0);
    let start = a + (control - a).normalized() * ra;
    let end = b + (control - b).normalized() * rb;
    if bend == 0.0 {
        return vec![start, end];
    }
    (0..=CURVE_POINTS)
        .map(|s| {
            let t = s as f32 / CURVE_POINTS as f32;
            let u = 1.0 - t;
            (start.to_vec2() * (u * u)
                + control.to_vec2() * (2.0 * u * t)
                + end.to_vec2() * (t * t))
                .to_pos2()
        })
        .collect()
}

/// An arrow head at `end`, pointing the way from `before`.
fn arrow(painter: &Painter, before: Pos2, end: Pos2, width: f32, color: Color32) {
    let dir = (end - before).normalized();
    let size = 4.0 + width * 2.0;
    let back = end - dir * size;
    let side = dir.rot90() * (size * 0.5);
    painter.add(Shape::convex_polygon(
        vec![end, back + side, back - side],
        color,
        Stroke::NONE,
    ));
}

/// The distance from `p` to the nearest point of a polyline.
fn distance_to_line(line: &[Pos2], p: Pos2) -> f32 {
    line.windows(2)
        .map(|w| distance_to_segment(w[0], w[1], p))
        .fold(f32::INFINITY, f32::min)
}

fn distance_to_segment(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 < 1e-6 {
        return a.distance(p);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

/// An edge's tooltip: its ends, the caller's text, what a click does.
pub(super) fn edge_tooltip(ui: &mut Ui, graph: &Graph, e: &Edge) {
    let name = |id| {
        graph
            .node_by(id)
            .map_or_else(|| id.to_string(), |n| n.label.clone())
    };
    let way = if e.directed { "→" } else { "–" };
    ui.strong(format!("{} {way} {}", name(&e.from), name(&e.to)));
    if !e.tooltip.is_empty() {
        ui.label(&e.tooltip);
    }
    let what = if e.is_member() { "member edge" } else { "edge" };
    ui.weak(format!("{what}: click to select"));
}

/// A cluster's tooltip: its label, the caller's text, how many nodes it holds.
pub(super) fn cluster_tooltip(ui: &mut Ui, c: &Cluster, members: usize) {
    ui.strong(&c.label);
    if !c.tooltip.is_empty() {
        ui.label(&c.tooltip);
    }
    ui.weak(format!(
        "cluster {}: {members} {}, click to select",
        c.id,
        if members == 1 { "node" } else { "nodes" }
    ));
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    #[test]
    fn a_curve_runs_between_the_outlines() {
        let c = curve(pos2(0.0, 0.0), 5.0, pos2(100.0, 0.0), 10.0, 0.0);
        assert_eq!(c, vec![pos2(5.0, 0.0), pos2(90.0, 0.0)]);
        let bent = curve(pos2(0.0, 0.0), 5.0, pos2(100.0, 0.0), 10.0, 14.0);
        assert_eq!(bent.len(), CURVE_POINTS + 1);
        let middle = bent[CURVE_POINTS / 2];
        assert!(
            (middle.y.abs() - 14.0).abs() < 2.5,
            "the middle sits about the bend off the chord: {middle:?}"
        );
    }

    #[test]
    fn the_distance_to_a_line_is_to_its_nearest_segment() {
        let line = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)];
        assert_eq!(distance_to_line(&line, pos2(5.0, 3.0)), 3.0);
        assert_eq!(distance_to_line(&line, pos2(13.0, 5.0)), 3.0);
        assert_eq!(distance_to_line(&line, pos2(-4.0, -3.0)), 5.0);
    }
}
