---
level: basic
---

# Menus

A settings menu is one panel that shows everything at once: what it belongs to, its settings in groups, and its actions
at the foot.

<div class="shots" markdown>

![The menu of a lane on the timeline, dark](pictures/menu_dark.png) ![The menu of a lane on the timeline, light](pictures/menu_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/design.rs:menu"
```

- The header names the thing and shows its colour, so a menu that covers the thing still says whose it is.
- A setting that never applies to this kind of thing is named in the line above the foot, with the reason on hover.
- A setting that cannot be changed only now keeps its row, in grey, with the reason.

Use this panel for the settings of one thing. For a list of actions, use egui's own menu, which closes after a click.
The menu of a lane in full, with every kind of lane, is in
[eventfull's drawings](https://github.com/vhrdtech/eventfull/blob/main/docs/design/mockups/lane-menu/README.md).
