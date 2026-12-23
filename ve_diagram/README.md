# ve_diagram

A layered diagram for egui: boxes in columns from left to right, joined by right-angled edges that keep clear of them.
It suits anything that flows or depends, such as supplies and loads, stages and jobs, or modules and their users. For a
network without a direction, use `ve_graph`.

- `Diagram`: what the caller gives, rebuilt whenever its data changes. A `Node` has a title, rows of label and value,
  and named ports on its left and right; it can fold to its title. A `Frame` groups nodes, and frames nest. An `Edge`
  joins two nodes, or ports of them. `Diagram::problems` names what cannot be drawn as given, and the canvas lists it.
- `Flow` and `State` (from `ve_device`): what a node or an edge carries, and how far that can be believed. Live is
  green, idle is grey and hollow, unread is dotted with a dash, and trouble has a sign beside its colour.
- `Switch`: a switch in an edge. A click on it only asks.
- `Layout`: few crossings, edges from one port bundled until they part, no edge through a node. The same diagram gives
  the same picture, and a small change moves little.
- `DiagramView`: the canvas, with pan, zoom, fit, hover, selection and `highlight` from outside. `to_svg` gives the
  whole diagram as drawn, as an SVG document. The SVG names its fonts and does not carry them.

## Use

```rust
use ve_diagram::{Diagram, DiagramView, Edge, Flow, Frame, Node, Port, Row};

let mut view = DiagramView::new("jobs"); // kept with the app's state
// each frame:
let mut d = Diagram::new();
d.frame(Frame::new("build", "Build"))
    .node(Node::new("src", "Sources").port(Port::right("files")))
    .node(
        Node::new("cc", "Compiler")
            .frame("build")
            .port(Port::left("in"))
            .row(Row::new("jobs", "24"))
            .folded(is_folded),
    )
    .edge(Edge::new(("src", "files"), ("cc", "in")).flow(Flow::Live).switch(Some(is_on)));
let r = view.show(ui, &d);
if r.fold_clicked.is_some() {
    is_folded = !is_folded;
}
if let Some((edge, on)) = r.switch_wanted {
    // ask for it; `is_on` changes when the answer comes
}
```

A web crate: no clock, threads or files.

## Demo

`cargo run -p ve_demo -- --page diagram`: a bench's supplies in every state, switches that answer after a while, and a
diagram of 300 nodes. The style book has a page on diagrams (`style_book/diagrams.md`).
