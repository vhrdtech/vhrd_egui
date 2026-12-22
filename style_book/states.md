---
level: basic
---

# States

A part of a panel without live values says why, in the place where the values would be. An empty space looks like a
fault in the app.

<div class="shots" markdown>

![The states empty, waiting, gone, and unsupported, dark](pictures/states_dark.png) ![The states empty, waiting, gone, and unsupported, light](pictures/states_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:states"
```

| State | It means | Its text says |
|---|---|---|
| Empty | Nothing is there yet | What will show here, and when |
| Waiting | The first answer is on its way | Whose answer it is |
| Gone | The device is away | What is missing, and what brings it back |
| Unsupported | The device does not offer this | What it does not offer |

Use a [`PartState`] inside a section. For a
whole view that is empty, use an [`EmptyState`], which has room for a picture and a button. The look of "unsupported"
is not decided: see [open choices](open_choices.md).

## Last values

When a device goes away, its last values stay, faded, and the panel says that they are old.

<div class="shots" markdown>

![A faded last value above a value that is missing, dark](pictures/kept_dark.png) ![A faded last value above a value that is missing, light](pictures/kept_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:kept"
```

Do not fade a value that is only slow, because a faded value says that no new one will come. The rules are in
[Speed, state and errors](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#9-speed-state-and-errors).
