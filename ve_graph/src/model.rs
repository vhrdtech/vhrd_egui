//! What the caller gives: nodes, edges, hyperedges and clusters, each with its id, label, colour, size and
//! tooltip (GRAPH-1).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use egui::Color32;

/// Most nodes a graph lays out; the view shows the rest as a problem and leaves them out.
///
/// The layout's repulsion compares every pair of nodes, so a step costs the square of the count.
pub const NODES_MAX: usize = 2_000;

/// Most edges a graph draws; the view shows the rest as a problem and leaves them out.
pub const EDGES_MAX: usize = 20_000;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(Arc<str>);

        impl $name {
            /// The id as the caller gave it.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.into())
            }
        }

        impl From<String> for $name {
            fn from(s: String) -> Self {
                Self(s.into())
            }
        }

        impl From<&String> for $name {
            fn from(s: &String) -> Self {
                Self(s.as_str().into())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// A node's id: the caller's key, kept across refreshes so a node keeps its place in the layout.
    NodeId
);
id_type!(
    /// A cluster's id: the caller's key for a group of nodes laid out together (a PC and its sessions).
    ClusterId
);

/// What a node stands for in the drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// A thing: drawn as a filled circle.
    #[default]
    Point,
    /// The hub of a hyperedge: a group drawn as a hollow rounded square with an edge to each member.
    Group,
}

/// One node: id, label, tooltip, colour, size, kind and cluster.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// The caller's key.
    pub id: NodeId,
    /// The name under the node.
    pub label: String,
    /// What hovering the node shows under its label.
    pub tooltip: String,
    /// Fill (a point) or outline (a group); `None` takes the theme's first categorical colour.
    pub color: Option<Color32>,
    /// Radius in points at 100 % zoom.
    pub radius: f32,
    /// Point or hyperedge hub.
    pub kind: NodeKind,
    /// The cluster it is laid out in; `None` lets it float between clusters.
    pub cluster: Option<ClusterId>,
}

/// The radius of a node that sets none, in points at 100 % zoom.
pub const RADIUS_DEFAULT: f32 = 9.0;

/// The smallest and largest radius a node may set, in points at 100 % zoom.
pub const RADIUS_RANGE: std::ops::RangeInclusive<f32> = 2.0..=80.0;

impl Node {
    /// A point node of the default size and colour, in no cluster.
    pub fn new(id: impl Into<NodeId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tooltip: String::new(),
            color: None,
            radius: RADIUS_DEFAULT,
            kind: NodeKind::Point,
            cluster: None,
        }
    }

    /// What hovering the node shows under its label.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    /// Its colour.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Its radius in points at 100 % zoom; the view keeps it within [`RADIUS_RANGE`].
    #[must_use]
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Its kind.
    #[must_use]
    pub fn kind(mut self, kind: NodeKind) -> Self {
        self.kind = kind;
        self
    }

    /// The cluster it is laid out in.
    #[must_use]
    pub fn cluster(mut self, cluster: impl Into<ClusterId>) -> Self {
        self.cluster = Some(cluster.into());
        self
    }

    /// The radius the view uses: the node's own, within [`RADIUS_RANGE`]; a radius that is no number takes
    /// [`RADIUS_DEFAULT`].
    pub(crate) fn drawn_radius(&self) -> f32 {
        if self.radius.is_nan() {
            RADIUS_DEFAULT
        } else {
            self.radius
                .clamp(*RADIUS_RANGE.start(), *RADIUS_RANGE.end())
        }
    }
}

/// One edge between two nodes: tooltip, colour, width and how strongly it pulls.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// One end.
    pub from: NodeId,
    /// The other end; the arrow points here when [`Edge::directed`] is set.
    pub to: NodeId,
    /// What hovering the edge shows.
    pub tooltip: String,
    /// Its colour; `None` takes the theme's strong line colour.
    pub color: Option<Color32>,
    /// Stroke width in points.
    pub width: f32,
    /// Draws an arrow head at `to`.
    pub directed: bool,
    /// Draws the edge dashed, for a weaker kind of link.
    pub dashed: bool,
    /// How strongly the edge pulls its ends together, 1 the default, 0 not at all; the layout keeps it within
    /// 0 to [`STRENGTH_MAX`].
    pub strength: f32,
    /// How many events a minute pass along the edge, from `from` to `to`; the caller decides what it counts.
    /// The canvas moves dots along an edge with a rate above 0, faster and denser as it grows (log scale,
    /// capped at [`FLOW_RATE_CAP`](crate::FLOW_RATE_CAP)); 0 draws a still edge.
    pub flow: f32,
    /// Whether the edge joins a member to a hyperedge's hub ([`Graph::hyperedge`]).
    pub(crate) member: bool,
}

/// Strongest pull an edge may set.
pub const STRENGTH_MAX: f32 = 4.0;

impl Edge {
    /// An undirected solid edge of width 1.5 and strength 1.
    pub fn new(from: impl Into<NodeId>, to: impl Into<NodeId>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            tooltip: String::new(),
            color: None,
            width: 1.5,
            directed: false,
            dashed: false,
            strength: 1.0,
            flow: 0.0,
            member: false,
        }
    }

    /// What hovering the edge shows.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    /// Its colour.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Its stroke width in points.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// An arrow head at `to`.
    #[must_use]
    pub fn directed(mut self) -> Self {
        self.directed = true;
        self
    }

    /// Dashed, for a weaker kind of link.
    #[must_use]
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }

    /// How strongly it pulls its ends together (1 the default).
    #[must_use]
    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }

    /// Events a minute along the edge, from `from` to `to`: dots move that way, faster and denser as it grows.
    #[must_use]
    pub fn flow(mut self, per_minute: f32) -> Self {
        self.flow = per_minute;
        self
    }

    /// Whether the edge joins a member to a hyperedge's hub.
    pub fn is_member(&self) -> bool {
        self.member
    }

    /// The strength the layout uses: within 0 to [`STRENGTH_MAX`], 0 for one that is no number.
    pub(crate) fn used_strength(&self) -> f32 {
        if self.strength.is_nan() {
            0.0
        } else {
            self.strength.clamp(0.0, STRENGTH_MAX)
        }
    }
}

/// A member of a hyperedge: the node and what hovering its edge to the hub shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    /// The member node.
    pub node: NodeId,
    /// What hovering the edge between the member and the hub shows.
    pub tooltip: String,
    /// Stroke width of that edge in points.
    pub width: f32,
}

impl Member {
    /// A member whose edge has no tooltip of its own and width 1.
    pub fn new(node: impl Into<NodeId>) -> Self {
        Self {
            node: node.into(),
            tooltip: String::new(),
            width: 1.0,
        }
    }

    /// What hovering the member's edge shows.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    /// The member edge's stroke width in points.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

/// A cluster: nodes laid out together inside one outline, with its label, tooltip and colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// The caller's key, named by [`Node::cluster`].
    pub id: ClusterId,
    /// The name on the outline.
    pub label: String,
    /// What hovering the cluster's background shows.
    pub tooltip: String,
    /// Outline and label colour; `None` takes the theme's muted text colour.
    pub color: Option<Color32>,
}

impl Cluster {
    /// A cluster in the theme's muted colour.
    pub fn new(id: impl Into<ClusterId>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tooltip: String::new(),
            color: None,
        }
    }

    /// What hovering the cluster shows.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    /// Its colour.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
}

/// Something in the graph's data the view cannot draw as given; the canvas lists each one.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// A second node with an id already taken; the first one is drawn.
    DuplicateNode(NodeId),
    /// A second cluster with an id already taken; the first one is drawn.
    DuplicateCluster(ClusterId),
    /// An edge names a node the graph does not hold; the edge is not drawn.
    UnknownNode {
        /// The edge's ends, as given.
        edge: (NodeId, NodeId),
        /// The end that is missing.
        missing: NodeId,
    },
    /// A node names a cluster the graph does not hold; it is laid out as if in none.
    UnknownCluster {
        /// The node.
        node: NodeId,
        /// The cluster it names.
        cluster: ClusterId,
    },
    /// An edge from a node to itself; it is not drawn.
    SelfLoop(NodeId),
    /// More nodes than [`NODES_MAX`]; the ones after it are not drawn.
    TooManyNodes {
        /// How many the graph holds.
        count: usize,
    },
    /// More edges than [`EDGES_MAX`]; the ones after it are not drawn.
    TooManyEdges {
        /// How many the graph holds.
        count: usize,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNode(id) => {
                write!(f, "node {id} is given twice; the first one is shown")
            }
            Self::DuplicateCluster(id) => {
                write!(f, "cluster {id} is given twice; the first one is shown")
            }
            Self::UnknownNode { edge, missing } => write!(
                f,
                "edge {} - {} is not shown: no node {missing}",
                edge.0, edge.1
            ),
            Self::UnknownCluster { node, cluster } => write!(
                f,
                "node {node} names cluster {cluster}, which is not given; it is laid out outside clusters"
            ),
            Self::SelfLoop(id) => write!(f, "edge from {id} to itself is not shown"),
            Self::TooManyNodes { count } => write!(
                f,
                "{count} nodes, over the limit of {NODES_MAX}: the {} after it are not shown",
                count - NODES_MAX
            ),
            Self::TooManyEdges { count } => write!(
                f,
                "{count} edges, over the limit of {EDGES_MAX}: the {} after it are not shown",
                count - EDGES_MAX
            ),
        }
    }
}

/// The caller's graph: nodes, edges and clusters, rebuilt by the caller whenever its data changes.
///
/// Ids tie it to the layout: a node that keeps its id keeps its place across rebuilds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    clusters: Vec<Cluster>,
}

impl Graph {
    /// An empty graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a node.
    pub fn node(&mut self, node: Node) -> &mut Self {
        self.nodes.push(node);
        self
    }

    /// Adds an edge.
    pub fn edge(&mut self, edge: Edge) -> &mut Self {
        self.edges.push(edge);
        self
    }

    /// Adds a cluster.
    pub fn cluster(&mut self, cluster: Cluster) -> &mut Self {
        self.clusters.push(cluster);
        self
    }

    /// Adds a hyperedge: `hub` drawn as a group node (its kind set to [`NodeKind::Group`]) with an edge to each
    /// member in the hub's colour. A group of ten is ten edges, not forty-five.
    pub fn hyperedge(&mut self, hub: Node, members: impl IntoIterator<Item = Member>) -> &mut Self {
        let hub = hub.kind(NodeKind::Group);
        for m in members {
            let mut e = Edge::new(m.node, hub.id.clone())
                .tooltip(m.tooltip)
                .width(m.width)
                .strength(0.5);
            e.color = hub.color;
            e.member = true;
            self.edges.push(e);
        }
        self.nodes.push(hub);
        self
    }

    /// The nodes, in the order given.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The edges, in the order given (a hyperedge's member edges in their members' order).
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The clusters, in the order given.
    pub fn clusters(&self) -> &[Cluster] {
        &self.clusters
    }

    /// The node of id `id`.
    pub fn node_by(&self, id: &NodeId) -> Option<&Node> {
        self.nodes.iter().find(|n| &n.id == id)
    }

    /// The edge of id `id`.
    pub fn edge_by(&self, id: &EdgeId) -> Option<&Edge> {
        self.edges
            .iter()
            .filter(|e| e.from == id.from && e.to == id.to)
            .nth(id.nth as usize)
    }

    /// The cluster of id `id`.
    pub fn cluster_by(&self, id: &ClusterId) -> Option<&Cluster> {
        self.clusters.iter().find(|c| &c.id == id)
    }

    /// What the view cannot draw as given, in the order found: duplicates, unknown ends and clusters, loops, the
    /// node limit.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut clusters = HashSet::new();
        for c in &self.clusters {
            if !clusters.insert(&c.id) {
                out.push(Problem::DuplicateCluster(c.id.clone()));
            }
        }
        let mut nodes = HashSet::new();
        for n in self.nodes.iter().take(NODES_MAX) {
            if !nodes.insert(&n.id) {
                out.push(Problem::DuplicateNode(n.id.clone()));
            }
            if let Some(c) = &n.cluster
                && !clusters.contains(c)
            {
                out.push(Problem::UnknownCluster {
                    node: n.id.clone(),
                    cluster: c.clone(),
                });
            }
        }
        for e in self.edges.iter().take(EDGES_MAX) {
            if e.from == e.to {
                out.push(Problem::SelfLoop(e.from.clone()));
                continue;
            }
            for end in [&e.from, &e.to] {
                if !nodes.contains(end) {
                    out.push(Problem::UnknownNode {
                        edge: (e.from.clone(), e.to.clone()),
                        missing: end.clone(),
                    });
                    break;
                }
            }
        }
        if self.nodes.len() > NODES_MAX {
            out.push(Problem::TooManyNodes {
                count: self.nodes.len(),
            });
        }
        if self.edges.len() > EDGES_MAX {
            out.push(Problem::TooManyEdges {
                count: self.edges.len(),
            });
        }
        out
    }
}

/// An edge's id: its ends and which of the edges between them in the same direction it is, counted in the
/// order given (0 the first).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EdgeId {
    /// The edge's `from`.
    pub from: NodeId,
    /// The edge's `to`.
    pub to: NodeId,
    /// Its place among the edges from `from` to `to`.
    pub nth: u32,
}

/// The graph as the view and the layout use it: indices instead of ids, only what can be drawn.
#[derive(Debug, Default)]
pub(crate) struct Resolved {
    /// Index into [`Graph::nodes`] of each drawn node.
    pub nodes: Vec<usize>,
    /// Index of each drawn node by id.
    pub index: HashMap<NodeId, usize>,
    /// Each drawn edge: index into [`Graph::edges`], ends as indices into `nodes`.
    pub edges: Vec<(usize, usize, usize)>,
    /// Cluster of each drawn node, as an index into `clusters`.
    pub cluster_of: Vec<Option<usize>>,
    /// Index into [`Graph::clusters`] of each drawn cluster.
    pub clusters: Vec<usize>,
}

impl Resolved {
    pub fn new(graph: &Graph) -> Self {
        let mut cluster_index = HashMap::new();
        let mut clusters = Vec::new();
        for (i, c) in graph.clusters.iter().enumerate() {
            if !cluster_index.contains_key(&c.id) {
                cluster_index.insert(c.id.clone(), clusters.len());
                clusters.push(i);
            }
        }
        let mut r = Self {
            clusters,
            ..Self::default()
        };
        for (i, n) in graph.nodes.iter().enumerate().take(NODES_MAX) {
            if r.index.contains_key(&n.id) {
                continue;
            }
            r.index.insert(n.id.clone(), r.nodes.len());
            r.nodes.push(i);
            r.cluster_of.push(
                n.cluster
                    .as_ref()
                    .and_then(|c| cluster_index.get(c).copied()),
            );
        }
        for (i, e) in graph.edges.iter().enumerate().take(EDGES_MAX) {
            if e.from == e.to {
                continue;
            }
            if let (Some(&a), Some(&b)) = (r.index.get(&e.from), r.index.get(&e.to)) {
                r.edges.push((i, a, b));
            }
        }
        r
    }

    /// The id of edge `edge` (an index into [`Graph::edges`]).
    pub fn edge_id(graph: &Graph, edge: usize) -> EdgeId {
        let e = &graph.edges[edge];
        let nth = graph.edges[..edge]
            .iter()
            .filter(|o| o.from == e.from && o.to == e.to)
            .count();
        EdgeId {
            from: e.from.clone(),
            to: e.to.clone(),
            nth: u32::try_from(nth).expect("an edge's place is under EDGES_MAX"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_name_what_is_not_drawn() {
        let mut g = Graph::new();
        g.cluster(Cluster::new("pc", "PC"))
            .cluster(Cluster::new("pc", "PC again"))
            .node(Node::new("a", "A").cluster("pc"))
            .node(Node::new("a", "A again"))
            .node(Node::new("b", "B").cluster("nowhere"))
            .edge(Edge::new("a", "b"))
            .edge(Edge::new("a", "a"))
            .edge(Edge::new("a", "c"));
        let p = g.problems();
        assert_eq!(
            p,
            vec![
                Problem::DuplicateCluster("pc".into()),
                Problem::DuplicateNode("a".into()),
                Problem::UnknownCluster {
                    node: "b".into(),
                    cluster: "nowhere".into()
                },
                Problem::SelfLoop("a".into()),
                Problem::UnknownNode {
                    edge: ("a".into(), "c".into()),
                    missing: "c".into()
                },
            ]
        );
        let r = Resolved::new(&g);
        assert_eq!(r.nodes, vec![0, 2], "the first `a` and `b`");
        assert_eq!(r.edges, vec![(0, 0, 1)], "only a - b is drawn");
        assert_eq!(r.cluster_of, vec![Some(0), None]);
    }

    #[test]
    fn a_hyperedge_is_a_hub_with_one_edge_per_member() {
        let mut g = Graph::new();
        g.node(Node::new("a", "A"))
            .node(Node::new("b", "B"))
            .hyperedge(
                Node::new("#land", "#land").color(Color32::LIGHT_BLUE),
                [Member::new("a").tooltip("2 posts"), Member::new("b")],
            );
        let hub = g.node_by(&"#land".into()).expect("the hub is a node");
        assert_eq!(hub.kind, NodeKind::Group);
        assert_eq!(g.edges().len(), 2);
        assert!(
            g.edges()
                .iter()
                .all(|e| e.is_member() && e.to.as_str() == "#land")
        );
        assert_eq!(g.edges()[0].color, Some(Color32::LIGHT_BLUE));
        assert!(g.problems().is_empty());
    }

    #[test]
    fn an_edge_id_counts_parallel_edges_in_order() {
        let mut g = Graph::new();
        g.node(Node::new("a", "A"))
            .node(Node::new("b", "B"))
            .edge(Edge::new("a", "b").tooltip("parent"))
            .edge(Edge::new("b", "a"))
            .edge(Edge::new("a", "b").tooltip("files"));
        let id = Resolved::edge_id(&g, 2);
        assert_eq!(id.nth, 1);
        assert_eq!(g.edge_by(&id).map(|e| e.tooltip.as_str()), Some("files"));
    }

    #[test]
    fn too_many_nodes_is_a_problem_and_the_rest_are_left_out() {
        let mut g = Graph::new();
        for i in 0..NODES_MAX + 3 {
            g.node(Node::new(format!("n{i}"), ""));
        }
        assert_eq!(
            g.problems(),
            vec![Problem::TooManyNodes {
                count: NODES_MAX + 3
            }]
        );
        assert_eq!(Resolved::new(&g).nodes.len(), NODES_MAX);
    }
}
