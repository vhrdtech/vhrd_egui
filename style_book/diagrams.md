---
level: basic
---

# Diagrams

A layered diagram shows what feeds what, from left to right. Use it for things with a direction: supplies and their
loads, stages and their jobs, modules and their users. For a network without a direction, use `ve_graph`.

<div class="shots" markdown>

![A plug, a board with a converter, and a motor behind a switch, dark](pictures/diagram_dark.png) ![A plug, a board with a converter, and a motor behind a switch, light](pictures/diagram_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/diagram.rs:diagram"
```

Build the diagram again whenever its data changes, and keep the `DiagramView` with the app's state. The same diagram
always gives the same picture, and a changed value moves nothing.

To try a larger one, run `cargo run -p ve_demo -- --page diagram`.

## Colours and signs of a diagram

Nodes and edges take the [states of every control](states.md) and one more thing, a `Flow`, which says what they
carry. A live edge is green. An idle edge is grey, and so is what lies behind an open switch.

<div class="shots" markdown>

![Nodes and edges in eight states, dark](pictures/diagram_states_dark.png) ![Nodes and edges in eight states, light](pictures/diagram_states_light.png)

</div>

A colour is never alone: the light before a title is filled when the node is live, hollow when it is idle, and a dash
when nothing is known. A warning and a trouble each have a sign.

Give a node a colour of its own only to tell groups apart. The state keeps its own colours.

## Switches in an edge

An edge can hold a switch. A click asks and changes nothing by itself, as with
[every other control](states.md#a-control-asks-and-the-device-answers).

```rust
--8<-- "ve_demo/tests/it/style_book/diagram.rs:diagram-switch"
```

A switch whose position is not known (`None`) offers both positions on a click.

## Large diagrams

- Fold a node to its title when its rows are not needed. Its edges stay.
- Put nodes that belong together in a `Frame`. Frames can nest.
- Light a node with `DiagramView::highlight` while the pointer is on its row in a list.
