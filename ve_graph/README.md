# ve_graph

Graph canvas for egui: nodes, edges, hyperedges and clusters on a force-directed layout, with pan, zoom, hover and
selection. Generic: the caller gives ids, labels, colours, sizes and a tooltip for each node, edge and cluster.

- `Graph`: what the caller gives, rebuilt whenever its data changes. A `Node` has an id, label, tooltip, colour,
  radius, kind and cluster; an `Edge` its ends, tooltip, colour, width, arrow, dashes and pull. A hyperedge
  (`Graph::hyperedge`) is a group drawn as a hub node with one edge to each `Member`, so a group of ten is ten
  edges. `Graph::problems` names what cannot be drawn as given (duplicate ids, unknown ends, the limits); the
  canvas lists them under a fold.
- `Layout`: the force-directed layout, in its own code. Springs on edges, repulsion between nodes, each cluster
  pulled to its centre and its outline kept apart from the others, cooled from hot to still as d3-force does.
  Collisions and cluster outlines are corrected on positions, so they hold once the layout is cold. Nodes keep
  their places by id when the graph changes; new ones start in their cluster or beside their neighbours. No clock:
  the canvas steps it, and a settled layout costs nothing.
- `GraphView`: the canvas. Steps the layout while it moves (600 steps a second, within a pair budget per frame),
  follows the graph until the user pans or zooms, draws cluster outlines with their labels, edges (bent apart
  where two join the same nodes, arrows, dashes) and nodes with labels. Scroll or pinch zooms at the pointer,
  dragging the background pans, dragging a node moves it while the rest follows, hovering lights an item with its
  neighbours and shows its tooltip, a click selects, Esc clears, a double click fits. An overlay at the top left
  has Fit, Re-layout, the zoom and the layout's state.

## Use

```rust
use ve_graph::{Cluster, Edge, Graph, GraphView, Item, Member, Node};

let mut view = GraphView::new("agents"); // kept with the app's state
// each frame:
let mut g = Graph::new();
g.cluster(Cluster::new("pc1", "pc1").tooltip("12 cores, 3 sessions"))
    .node(Node::new("a", "fix-io").cluster("pc1").tooltip("working, opus"))
    .node(Node::new("b", "io-i2c").cluster("pc1"))
    .edge(Edge::new("a", "b").directed().tooltip("parent, 4 messages in 24 h"))
    .hyperedge(Node::new("#land", "#land"), [Member::new("a"), Member::new("b")]);
let r = view.show(ui, &g);
if let Some(Item::Node(id)) = r.clicked {
    // show its card
}
```

`GraphView::highlight` lights an item from outside the canvas (a list row that refers to it). With the feature
`serde`, `Camera` and `Params` are serde types, so an app keeps its view and forces.

A web crate: no clock, threads or files.

## Demo

`cargo run -p ve_demo -- --page graph`: an agent graph of 50 nodes in 5 clusters, sliders for the size and every
force, the settle time and frame rate measured on screen, a card for the selected item.
