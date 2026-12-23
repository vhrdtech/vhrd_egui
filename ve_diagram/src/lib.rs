//! A layered diagram for egui (DIAG): boxes in columns from left to right, joined by right-angled edges that keep
//! clear of them. For anything that flows or depends: supplies and loads, stages and jobs, modules and their users.
//!
//! - [`Diagram`] (DIAG-1): what the caller gives, rebuilt whenever its data changes. A [`Node`] has a title with a
//!   colour, [`Row`]s of label and value and named [`Port`]s on its sides, and can fold to its title. [`Frame`]s
//!   group nodes and nest. An [`Edge`] joins two [`End`]s: nodes, or ports of them. What cannot be drawn as given
//!   is a [`Problem`], listed on the canvas.
//! - Nodes and edges say what they carry with a [`Flow`] and how far that can be believed with a [`State`], the ones
//!   of `ve_device`: live is green, idle grey and hollow, unknown dotted with a dash, and trouble has a sign beside
//!   its colour. An edge can hold a [`Switch`], which asks and changes nothing itself.
//! - [`Layout`] (DIAG-2): where everything goes. Few crossings, edges from one port bundled until they part, no edge
//!   through a node or a foreign frame. The same diagram gives the same picture, and a small change moves little.
//! - [`DiagramView`] (DIAG-3): the canvas. Scroll or pinch zooms, dragging pans, hovering lights an item with what
//!   it is joined to and shows its tooltip, a click selects. [`DiagramResponse`] says what the person did.
//! - [`Picture`] (DIAG-4): the shapes both the canvas and [`Picture::to_svg`] draw.
//!
//! ```no_run
//! # fn ui(ui: &mut egui::Ui, view: &mut ve_diagram::DiagramView, open: &mut bool) {
//! use ve_diagram::{Diagram, Edge, Frame, Node, Port, Row};
//! let mut d = Diagram::new();
//! d.frame(Frame::new("build", "Build"))
//!     .node(Node::new("src", "Sources").port(Port::right("files")))
//!     .node(
//!         Node::new("cc", "Compiler")
//!             .frame("build")
//!             .port(Port::left("in"))
//!             .row(Row::new("jobs", "24"))
//!             .folded(!*open),
//!     )
//!     .edge(Edge::new(("src", "files"), ("cc", "in")).tooltip("1203 files"));
//! let r = view.show(ui, &d);
//! if r.fold_clicked.is_some() {
//!     *open = !*open;
//! }
//! # }
//! ```
//!
//! No clock, threads or files: a web crate. Run the demo: `cargo run -p ve_demo -- --page diagram`.

mod boxes;
mod layout;
mod model;
mod picture;
mod style;
mod svg;
mod view;

ve_i18n::locales!();

pub use boxes::{Font, Measure};
pub use layout::{BENDS_MAX, Layout};
pub use model::{
    Arrow, Column, DEPTH_MAX, Diagram, EDGES_MAX, Edge, EdgeId, End, FRAMES_MAX, Frame, FrameId,
    LINES_MAX, NODES_MAX, Node, NodeId, Port, PortPlace, Problem, Row, Side, Switch,
};
pub use picture::{Align, Picture, Round, Shape};
pub use style::Style;
pub use ve_device::{Flow, Kind, State};
pub use ve_graph::canvas::Camera;
pub use view::{DiagramResponse, DiagramView, Item};
