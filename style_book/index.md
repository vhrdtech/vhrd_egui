---
level: basic
---

# Style book

This book shows how the panels of our apps look and behave. Each page has one topic: a picture, when to use the part,
when not to, and the few lines of Rust that draw it.

![Every control of a device panel in every state, dark](pictures/states_dark.png)

The parts live in the crates of vhrd_egui, mostly in `ve_device`, and any egui app can use them. The pictures are drawn
by the same parts in tests, and the code on each page is the code that drew the picture. A picture therefore cannot
differ from what an app shows.

## Where to start

- To write a panel for a device, read [states](states.md), which shows every control, and then
  [panels](panels.md), which puts them together.
- To show what feeds what, use a [diagram](diagrams.md).
- To show how a value changes or is spread, use a [chart](charts.md).
- To choose a colour, a word, or a number format, use the pages under "Shared rules".

## What is written elsewhere

The rules of behaviour, each with its reason, are in the [UX guide](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md). This book links to them and does not repeat
them. The colours, the logo, and the type for print and the web belong to
[vhrd_brand](https://github.com/vhrdtech/vhrd_brand).

To try the parts with a mouse, run `cargo run -p ve_demo -- --page device`.
