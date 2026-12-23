//! Graph canvas for egui (GRAPH): nodes, edges, hyperedges and clusters on a force-directed layout, with pan,
//! zoom, hover and selection.
//!
//! - [`Graph`] (GRAPH-1): what the caller gives, rebuilt whenever its data changes. Each [`Node`], [`Edge`]
//!   and [`Cluster`] carries the caller's id, label, colour, size and tooltip. A hyperedge
//!   ([`Graph::hyperedge`]) is a group drawn as a hub node with an edge to each [`Member`]. What cannot be
//!   drawn as given is a [`Problem`], listed on the canvas.
//! - [`Layout`] (GRAPH-2): the force-directed layout in its own code. Springs on edges, repulsion between
//!   nodes, clusters pulled together and kept apart, cooled until it settles; nodes keep their places by id
//!   across changes. No egui types beyond `Pos2`, no clock: the caller steps it.
//! - [`GraphView`] (GRAPH-3): the canvas. Steps the layout each frame while it moves, draws cluster outlines,
//!   edges (bent apart when two join the same nodes, arrows, dashes) and nodes with labels. Scroll or pinch
//!   zooms, dragging pans or moves a node, hovering lights an item with its neighbours and shows its tooltip,
//!   a click selects. [`GraphResponse`] says what is hovered and clicked.
//!
//! ```no_run
//! # fn ui(ui: &mut egui::Ui, view: &mut ve_graph::GraphView) {
//! use ve_graph::{Cluster, Edge, Graph, Member, Node};
//! let mut g = Graph::new();
//! g.cluster(Cluster::new("pc1", "pc1").tooltip("12 cores, 3 sessions"))
//!     .node(Node::new("a", "fix-io").cluster("pc1").tooltip("working, opus"))
//!     .node(Node::new("b", "io-i2c").cluster("pc1"))
//!     .edge(Edge::new("a", "b").directed().tooltip("parent, 4 messages in 24 h"))
//!     .hyperedge(Node::new("#land", "#land"), [Member::new("a"), Member::new("b")]);
//! let r = view.show(ui, &g);
//! if let Some(item) = r.clicked {
//!     // show its card
//! }
//! # }
//! ```
//!
//! No clock, threads or files: a web crate. Run the demo: `cargo run -p ve_demo -- --page graph`.

pub mod canvas;
mod layout;
mod model;
mod view;

pub use canvas::{Camera, FIT_ZOOM_MAX, HOVER_DELAY, HOVER_FADE, LABELS_ZOOM_MIN, ZOOM_RANGE};
pub use layout::{
    Hull, Layout, PAIRS_PER_FRAME_MAX, Params, Phase, STEPS_MAX, STEPS_PER_FRAME_MAX,
};
pub use model::{
    Cluster, ClusterId, EDGES_MAX, Edge, EdgeId, Graph, Member, NODES_MAX, Node, NodeId, NodeKind,
    Problem, RADIUS_DEFAULT, RADIUS_RANGE, STRENGTH_MAX,
};
pub use view::{FLOW_RATE_CAP, GraphResponse, GraphView, Item, flow_motion};
