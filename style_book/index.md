---
level: basic
---

# Style book

This book shows how the panels of our apps look and behave. Each page has one topic: a picture, when to use the part,
when not to, and the few lines of Rust that draw it.

<div class="shots" markdown>

![The panel of a sound card, dark](pictures/panel_dark.png) ![The panel of a sound card, light](pictures/panel_light.png)

</div>

The parts live in the crates of vhrd_egui, mostly in `ve_device`, and any egui app can use them. The pictures are drawn
by the same parts in tests, and the code on each page is the code that drew the picture. A picture therefore cannot
differ from what an app shows.

## Where to start

- To write a panel for a device, read [the whole panel](panel.md) and copy its order.
- To look for one part, use the list under "Parts of a panel".
- To choose a colour, a word, or a number format, use the pages under "Shared rules".
- To see looks that nobody has decided yet, read [open choices](open_choices.md) before you rely on them.

## What is written elsewhere

The rules of behaviour, each with its reason, are in the [UX guide](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md). This book links to them and does not repeat
them. The colours, the logo, and the type for print and the web belong to
[vhrd_brand](https://github.com/vhrdtech/vhrd_brand).

To try the parts with a mouse, run `cargo run -p ve_demo -- --page device`.
