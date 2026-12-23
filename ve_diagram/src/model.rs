//! What the caller gives: nodes with rows and ports, frames around them, edges between them (DIAG-1).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use egui::Color32;
use ve_device::{Flow, State};
pub use ve_graph::{ClusterId as FrameId, NodeId};
use ve_i18n::t;

/// The most nodes drawn; the rest are a [`Problem`].
pub const NODES_MAX: usize = 1000;
/// The most edges drawn; the rest are a [`Problem`].
pub const EDGES_MAX: usize = 4000;
/// The most frames drawn; the rest are a [`Problem`].
pub const FRAMES_MAX: usize = 200;
/// The deepest a frame may sit in others; a deeper one is drawn at the top, as a [`Problem`].
pub const DEPTH_MAX: usize = 8;
/// The most rows of a node, and the most ports; the rest are a [`Problem`].
pub const LINES_MAX: usize = 64;

/// A side of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    /// Where edges come in.
    Left,
    /// Where edges go out.
    Right,
}

impl Side {
    pub(crate) fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// How high on its node a port sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PortPlace {
    /// On a line of its own with its label, above the rows.
    #[default]
    Line,
    /// At the title, without a label.
    Title,
    /// At the row of this index, without a label; a line of its own when there is no such row.
    Row(usize),
}

/// A named place on a node's side where edges end.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// Its name, unique within the node: what an [`End`] refers to, and its label.
    pub name: Arc<str>,
    /// The side it sits on.
    pub side: Side,
    /// How high it sits.
    pub place: PortPlace,
    /// Its colour; the edges' own by default.
    pub color: Option<Color32>,
    /// What hovering it says.
    pub tooltip: String,
}

impl Port {
    /// A port on `side`, on a line of its own.
    pub fn new(side: Side, name: impl Into<Arc<str>>) -> Self {
        Self {
            name: name.into(),
            side,
            place: PortPlace::Line,
            color: None,
            tooltip: String::new(),
        }
    }

    /// A port on the left side.
    pub fn left(name: impl Into<Arc<str>>) -> Self {
        Self::new(Side::Left, name)
    }

    /// A port on the right side.
    pub fn right(name: impl Into<Arc<str>>) -> Self {
        Self::new(Side::Right, name)
    }

    /// Sits at `place`.
    #[must_use]
    pub fn at(mut self, place: PortPlace) -> Self {
        self.place = place;
        self
    }

    /// Drawn in `color`.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// What hovering it says.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }
}

/// A line in a node: a label, and a value at its right.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// At the left.
    pub label: Arc<str>,
    /// At the right, in tabular digits.
    pub value: Arc<str>,
    /// The value's colour; the text's by default.
    pub color: Option<Color32>,
    /// What hovering it says.
    pub tooltip: String,
}

impl Row {
    /// A row of `label` and `value`.
    pub fn new(label: impl Into<Arc<str>>, value: impl Into<Arc<str>>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            color: None,
            tooltip: String::new(),
        }
    }

    /// The value drawn in `color`.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// What hovering it says.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }
}

/// The column a node is held in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Column {
    /// Where its edges put it.
    #[default]
    Auto,
    /// The first of its frame.
    First,
    /// The last of its frame.
    Last,
}

/// A box with a title, rows and ports.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// The caller's id, unique among the nodes.
    pub id: NodeId,
    /// In the header.
    pub title: Arc<str>,
    /// The header's colour; a neutral one by default, and in a state nothing live stands behind.
    pub color: Option<Color32>,
    /// What it carries, shown as a light before the title; no light when `None`. Give one to every node that can
    /// get a warning, or the title moves when the warning comes.
    pub flow: Option<Flow>,
    /// How far what it shows can be believed, and what is wrong.
    pub state: State,
    /// The lines of its body.
    pub rows: Vec<Row>,
    /// Where its edges end.
    pub ports: Vec<Port>,
    /// The frame it sits in.
    pub frame: Option<FrameId>,
    /// Folded to its header, or open; `None` for a node that does not fold.
    pub folded: Option<bool>,
    /// The column it is held in.
    pub column: Column,
    /// Drawn faint.
    pub dimmed: bool,
    /// What hovering it says.
    pub tooltip: String,
}

impl Node {
    /// A node of `id` titled `title`, without rows and ports.
    pub fn new(id: impl Into<NodeId>, title: impl Into<Arc<str>>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            color: None,
            flow: None,
            state: State::Ready,
            rows: Vec::new(),
            ports: Vec::new(),
            frame: None,
            folded: None,
            column: Column::Auto,
            dimmed: false,
            tooltip: String::new(),
        }
    }

    /// The header drawn in `color`.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Carries `flow`: green when live, grey and hollow when idle.
    #[must_use]
    pub fn flow(mut self, flow: Flow) -> Self {
        self.flow = Some(flow);
        self
    }

    /// In `state`: its reason is in the tooltip.
    #[must_use]
    pub fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    /// One more row.
    #[must_use]
    pub fn row(mut self, row: Row) -> Self {
        self.rows.push(row);
        self
    }

    /// One more port.
    #[must_use]
    pub fn port(mut self, port: Port) -> Self {
        self.ports.push(port);
        self
    }

    /// Sits in `frame`.
    #[must_use]
    pub fn frame(mut self, frame: impl Into<FrameId>) -> Self {
        self.frame = Some(frame.into());
        self
    }

    /// Can fold to its header, and is folded now when `folded`.
    #[must_use]
    pub fn folded(mut self, folded: bool) -> Self {
        self.folded = Some(folded);
        self
    }

    /// Held in `column`.
    #[must_use]
    pub fn column(mut self, column: Column) -> Self {
        self.column = column;
        self
    }

    /// Drawn faint when `dimmed`.
    #[must_use]
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// What hovering it says.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }

    pub(crate) fn is_folded(&self) -> bool {
        self.folded == Some(true)
    }
}

/// A titled frame around nodes and other frames.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The caller's id, unique among the frames.
    pub id: FrameId,
    /// At its top left.
    pub title: Arc<str>,
    /// The frame it sits in.
    pub parent: Option<FrameId>,
    /// Its line and title; a neutral one by default.
    pub color: Option<Color32>,
    /// What hovering it says.
    pub tooltip: String,
}

impl Frame {
    /// A frame of `id` titled `title`.
    pub fn new(id: impl Into<FrameId>, title: impl Into<Arc<str>>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            parent: None,
            color: None,
            tooltip: String::new(),
        }
    }

    /// Sits in `frame`.
    #[must_use]
    pub fn parent(mut self, frame: impl Into<FrameId>) -> Self {
        self.parent = Some(frame.into());
        self
    }

    /// Drawn in `color`.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// What hovering it says.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }
}

/// Where an edge ends: a node, at one of its ports or at its title.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct End {
    /// The node.
    pub node: NodeId,
    /// The port's name; the title when `None`.
    pub port: Option<Arc<str>>,
}

impl From<String> for End {
    fn from(node: String) -> Self {
        node.as_str().into()
    }
}

impl From<&str> for End {
    fn from(node: &str) -> Self {
        Self {
            node: node.into(),
            port: None,
        }
    }
}

impl From<NodeId> for End {
    fn from(node: NodeId) -> Self {
        Self { node, port: None }
    }
}

impl<N: Into<NodeId>, P: Into<Arc<str>>> From<(N, P)> for End {
    /// The port of a node.
    fn from((node, port): (N, P)) -> Self {
        Self {
            node: node.into(),
            port: Some(port.into()),
        }
    }
}

impl fmt::Display for End {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.port {
            Some(port) => write!(f, "{}.{port}", self.node),
            None => write!(f, "{}", self.node),
        }
    }
}

/// An edge's id: its two ends. There is one edge between two ends in one direction.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId {
    /// Where it starts.
    pub from: End,
    /// Where it ends.
    pub to: End,
}

impl fmt::Display for EdgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} → {}", self.from, self.to)
    }
}

/// The ends of an edge that carry an arrow head.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arrow {
    /// Where it ends.
    #[default]
    To,
    /// Where it starts: what flows against the layout's direction.
    From,
    /// Both ends.
    Both,
    /// Neither.
    None,
}

/// The contact a switch in an edge has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// What comes in goes on.
    Closed,
    /// Nothing goes on behind it.
    Open,
    /// Nobody has said yet.
    Unknown,
}

impl From<Option<bool>> for Switch {
    /// Closed or not; `None` when not known.
    fn from(closed: Option<bool>) -> Self {
        match closed {
            Some(true) => Self::Closed,
            Some(false) => Self::Open,
            None => Self::Unknown,
        }
    }
}

/// A line from one node to another. Edges from the same port share their way until they part.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// Its two ends.
    pub id: EdgeId,
    /// Its colour; its flow's or a neutral one by default. A state's colour goes before it.
    pub color: Option<Color32>,
    /// What it carries, up to its switch when it has one.
    pub flow: Option<Flow>,
    /// How far what it shows can be believed, and what is wrong.
    pub state: State,
    /// The switch near its end.
    pub switch: Option<Switch>,
    /// Its width in points; the style's by default.
    pub width: Option<f32>,
    /// Drawn in dashes.
    pub dashed: bool,
    /// The ends with an arrow head.
    pub arrow: Arrow,
    /// Drawn faint.
    pub dimmed: bool,
    /// What hovering it says.
    pub tooltip: String,
}

impl Edge {
    /// An edge from `from` to `to`, laid out from left to right: a node's id, or `(node, port)`.
    pub fn new(from: impl Into<End>, to: impl Into<End>) -> Self {
        Self {
            id: EdgeId {
                from: from.into(),
                to: to.into(),
            },
            color: None,
            flow: None,
            state: State::Ready,
            switch: None,
            width: None,
            dashed: false,
            arrow: Arrow::To,
            dimmed: false,
            tooltip: String::new(),
        }
    }

    /// Drawn in `color`.
    #[must_use]
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Carries `flow`: green when live, grey and without its arrow when idle.
    #[must_use]
    pub fn flow(mut self, flow: Flow) -> Self {
        self.flow = Some(flow);
        self
    }

    /// In `state`: its reason is in the tooltip.
    #[must_use]
    pub fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    /// With a switch near its end: closed, open, or `None` when not known.
    #[must_use]
    pub fn switch(mut self, closed: impl Into<Switch>) -> Self {
        self.switch = Some(closed.into());
        self
    }

    /// Drawn `width` points wide.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Drawn in dashes.
    #[must_use]
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }

    /// The ends with an arrow head.
    #[must_use]
    pub fn arrow(mut self, arrow: Arrow) -> Self {
        self.arrow = arrow;
        self
    }

    /// Drawn faint when `dimmed`.
    #[must_use]
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// What hovering it says.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }
}

/// What the diagram shows. Rebuild it whenever the data changes; the same one gives the same picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagram {
    pub(crate) nodes: Vec<Node>,
    pub(crate) edges: Vec<Edge>,
    pub(crate) frames: Vec<Frame>,
}

impl Diagram {
    /// An empty diagram.
    pub fn new() -> Self {
        Self::default()
    }

    /// One more node.
    pub fn node(&mut self, node: Node) -> &mut Self {
        self.nodes.push(node);
        self
    }

    /// One more edge.
    pub fn edge(&mut self, edge: Edge) -> &mut Self {
        self.edges.push(edge);
        self
    }

    /// One more frame.
    pub fn frame(&mut self, frame: Frame) -> &mut Self {
        self.frames.push(frame);
        self
    }

    /// The nodes, in the order given.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The edges, in the order given.
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The frames, in the order given.
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// What of the data cannot be drawn as given.
    pub fn problems(&self) -> Vec<Problem> {
        self.resolve().problems
    }

    /// What can be drawn, by index.
    pub(crate) fn resolve(&self) -> Resolved {
        let mut r = Resolved::default();
        let frames = r.take_frames(&self.frames);
        let nodes = r.take_nodes(&self.nodes, &frames);
        r.take_edges(self, &nodes);
        r
    }
}

/// Something in the data that cannot be drawn as given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A second node of this id, left out.
    DuplicateNode(NodeId),
    /// A second frame of this id, left out.
    DuplicateFrame(FrameId),
    /// A second port of this name on the node, left out.
    DuplicatePort(NodeId, Arc<str>),
    /// A second edge between the same ends, left out.
    DuplicateEdge(EdgeId),
    /// An edge that names a node the diagram does not have, left out.
    UnknownNode(EdgeId, NodeId),
    /// An edge that names a port its node does not have, drawn at the title.
    UnknownPort(EdgeId, End),
    /// A node in a frame the diagram does not have, drawn at the top.
    UnknownFrame(NodeId, FrameId),
    /// A frame in one the diagram does not have, in itself or deeper than [`DEPTH_MAX`], drawn at the top.
    MisplacedFrame(FrameId),
    /// This many nodes over [`NODES_MAX`], left out.
    TooManyNodes(usize),
    /// This many edges over [`EDGES_MAX`], left out.
    TooManyEdges(usize),
    /// This many frames over [`FRAMES_MAX`], left out.
    TooManyFrames(usize),
    /// A node with more rows or ports than [`LINES_MAX`]; the rest are left out.
    TooManyLines(NodeId),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::DuplicateNode(id) => t!("problem-duplicate-node", id = id.to_string()),
            Self::DuplicateFrame(id) => t!("problem-duplicate-frame", id = id.to_string()),
            Self::DuplicatePort(node, port) => t!(
                "problem-duplicate-port",
                node = node.to_string(),
                port = port.to_string()
            ),
            Self::DuplicateEdge(id) => t!("problem-duplicate-edge", edge = id.to_string()),
            Self::UnknownNode(id, node) => t!(
                "problem-unknown-node",
                edge = id.to_string(),
                node = node.to_string()
            ),
            Self::UnknownPort(id, end) => t!(
                "problem-unknown-port",
                edge = id.to_string(),
                port = end.to_string()
            ),
            Self::UnknownFrame(node, frame) => t!(
                "problem-unknown-frame",
                node = node.to_string(),
                frame = frame.to_string()
            ),
            Self::MisplacedFrame(id) => {
                t!(
                    "problem-misplaced-frame",
                    id = id.to_string(),
                    max = DEPTH_MAX
                )
            }
            Self::TooManyNodes(n) => t!("problem-too-many-nodes", n = *n, max = NODES_MAX),
            Self::TooManyEdges(n) => t!("problem-too-many-edges", n = *n, max = EDGES_MAX),
            Self::TooManyFrames(n) => t!("problem-too-many-frames", n = *n, max = FRAMES_MAX),
            Self::TooManyLines(id) => {
                t!(
                    "problem-too-many-lines",
                    id = id.to_string(),
                    max = LINES_MAX
                )
            }
        };
        f.write_str(&text)
    }
}

/// An edge between resolved nodes, all by index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    /// Into [`Diagram::edges`].
    pub edge: usize,
    /// Into [`Resolved::nodes`], and the port into the node's.
    pub from: (usize, Option<usize>),
    /// The same for the other end.
    pub to: (usize, Option<usize>),
}

/// What of a diagram can be drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Resolved {
    /// Into [`Diagram::nodes`], with the frame's index into `frames`.
    pub nodes: Vec<(usize, Option<usize>)>,
    /// Into [`Diagram::frames`], with the parent's index into `frames`.
    pub frames: Vec<(usize, Option<usize>)>,
    pub links: Vec<Link>,
    pub problems: Vec<Problem>,
}

impl Resolved {
    fn take_frames<'a>(&mut self, frames: &'a [Frame]) -> BTreeMap<&'a FrameId, usize> {
        let mut index = BTreeMap::new();
        for (i, f) in frames.iter().enumerate().take(FRAMES_MAX) {
            if index.contains_key(&f.id) {
                self.problems.push(Problem::DuplicateFrame(f.id.clone()));
                continue;
            }
            index.insert(&f.id, self.frames.len());
            self.frames.push((i, None));
        }
        if frames.len() > FRAMES_MAX {
            self.problems
                .push(Problem::TooManyFrames(frames.len() - FRAMES_MAX));
        }
        for at in 0..self.frames.len() {
            let frame = &frames[self.frames[at].0];
            let Some(parent) = &frame.parent else {
                continue;
            };
            // Set one by one, so the chain above `parent` is already free of loops.
            let parent = index
                .get(parent)
                .copied()
                .filter(|&p| self.frames_above(p).all(|f| f != at) && p != at);
            if parent.is_none() {
                self.problems
                    .push(Problem::MisplacedFrame(frame.id.clone()));
            }
            self.frames[at].1 = parent;
        }
        for at in 0..self.frames.len() {
            if self.frames_above(at).count() >= DEPTH_MAX {
                self.problems.push(Problem::MisplacedFrame(
                    frames[self.frames[at].0].id.clone(),
                ));
                self.frames[at].1 = None;
            }
        }
        index
    }

    /// The frames around frame `at`, the innermost first.
    pub(crate) fn frames_above(&self, at: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(self.frames[at].1, |&f| self.frames[f].1)
    }

    fn take_nodes<'a>(
        &mut self,
        nodes: &'a [Node],
        frames: &BTreeMap<&FrameId, usize>,
    ) -> BTreeMap<&'a NodeId, usize> {
        let mut index = BTreeMap::new();
        for (i, n) in nodes.iter().enumerate().take(NODES_MAX) {
            if index.contains_key(&n.id) {
                self.problems.push(Problem::DuplicateNode(n.id.clone()));
                continue;
            }
            if n.rows.len() > LINES_MAX || n.ports.len() > LINES_MAX {
                self.problems.push(Problem::TooManyLines(n.id.clone()));
            }
            let mut names = BTreeSet::new();
            for p in n.ports.iter().take(LINES_MAX) {
                if !names.insert(&p.name) {
                    self.problems
                        .push(Problem::DuplicatePort(n.id.clone(), p.name.clone()));
                }
            }
            let frame = n.frame.as_ref().and_then(|f| {
                let found = frames.get(f).copied();
                if found.is_none() {
                    self.problems
                        .push(Problem::UnknownFrame(n.id.clone(), f.clone()));
                }
                found
            });
            index.insert(&n.id, self.nodes.len());
            self.nodes.push((i, frame));
        }
        if nodes.len() > NODES_MAX {
            self.problems
                .push(Problem::TooManyNodes(nodes.len() - NODES_MAX));
        }
        index
    }

    fn take_edges(&mut self, diagram: &Diagram, nodes: &BTreeMap<&NodeId, usize>) {
        let mut seen = BTreeSet::new();
        for (i, e) in diagram.edges.iter().enumerate().take(EDGES_MAX) {
            if !seen.insert(&e.id) {
                self.problems.push(Problem::DuplicateEdge(e.id.clone()));
                continue;
            }
            let (Some(from), Some(to)) = (
                self.find_end(diagram, nodes, e, &e.id.from),
                self.find_end(diagram, nodes, e, &e.id.to),
            ) else {
                continue;
            };
            self.links.push(Link { edge: i, from, to });
        }
        if diagram.edges.len() > EDGES_MAX {
            self.problems
                .push(Problem::TooManyEdges(diagram.edges.len() - EDGES_MAX));
        }
    }

    /// The node and port of an edge's end.
    fn find_end(
        &mut self,
        diagram: &Diagram,
        nodes: &BTreeMap<&NodeId, usize>,
        edge: &Edge,
        end: &End,
    ) -> Option<(usize, Option<usize>)> {
        let Some(&at) = nodes.get(&end.node) else {
            self.problems
                .push(Problem::UnknownNode(edge.id.clone(), end.node.clone()));
            return None;
        };
        let ports = &diagram.nodes[self.nodes[at].0].ports;
        let port = end.port.as_ref().and_then(|name| {
            let found = ports.iter().take(LINES_MAX).position(|p| p.name == *name);
            if found.is_none() {
                self.problems
                    .push(Problem::UnknownPort(edge.id.clone(), end.clone()));
            }
            found
        });
        Some((at, port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_drawn_as_given_is_a_problem() {
        let mut d = Diagram::new();
        d.frame(Frame::new("f", "f").parent("g"))
            .frame(Frame::new("g", "g").parent("f"))
            .frame(Frame::new("g", "again"))
            .node(
                Node::new("a", "a")
                    .port(Port::left("in"))
                    .port(Port::right("in"))
                    .frame("nowhere"),
            )
            .node(Node::new("a", "again"))
            .node(Node::new("b", "b"))
            .edge(Edge::new("a", "b"))
            .edge(Edge::new("a", "b"))
            .edge(Edge::new("a", "c"))
            .edge(Edge::new(("a", "out"), "b"));
        let ids = |from: End, to: &str| EdgeId {
            from,
            to: to.into(),
        };
        assert_eq!(
            d.problems(),
            [
                Problem::DuplicateFrame("g".into()),
                Problem::MisplacedFrame("g".into()),
                Problem::DuplicatePort("a".into(), "in".into()),
                Problem::UnknownFrame("a".into(), "nowhere".into()),
                Problem::DuplicateNode("a".into()),
                Problem::DuplicateEdge(ids("a".into(), "b")),
                Problem::UnknownNode(ids("a".into(), "c"), "c".into()),
                Problem::UnknownPort(ids(("a", "out").into(), "b"), ("a", "out").into()),
            ],
            "each fault once, in the order of frames, nodes, edges"
        );
        let r = d.resolve();
        assert_eq!(
            (r.nodes.len(), r.frames.len(), r.links.len()),
            (2, 2, 2),
            "the rest is drawn, the edge of the unknown port at the title"
        );
        assert_eq!(
            Problem::DuplicateNode("a".into()).to_string(),
            "a second node a is left out",
            "a problem reads as a sentence"
        );
    }

    #[test]
    fn what_is_over_a_limit_is_left_out_and_said() {
        let mut d = Diagram::new();
        for i in 0..NODES_MAX + 3 {
            d.node(Node::new(format!("n{i}"), "n"));
        }
        for i in 0..=DEPTH_MAX {
            let f = Frame::new(format!("f{i}"), "f");
            d.frame(if i == 0 {
                f
            } else {
                f.parent(format!("f{}", i - 1))
            });
        }
        assert_eq!(
            d.problems(),
            [
                Problem::MisplacedFrame(format!("f{DEPTH_MAX}").into()),
                Problem::TooManyNodes(3)
            ],
            "nodes over the limit, and the frame too deep"
        );
        assert_eq!(d.resolve().nodes.len(), NODES_MAX, "the first ones stay");
    }
}
