---
level: basic
---

# Header and folds

## Header

The header is the first line of a panel. It names the role before the device, because the role stays when somebody
connects another device.

<div class="shots" markdown>

![A header with a role, a state, and a name, dark](pictures/header_dark.png) ![A header with a role, a state, and a name, light](pictures/header_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:header"
```

Use one [`PanelHeader`] for each panel. Do not put controls that change the device into it: they belong to the section
they act on.

## Fold

A fold is a section that opens and closes. It has a title, a summary, and room for buttons at the right.

<div class="shots" markdown>

![An open fold and a fold that is closed for a reason, dark](pictures/fold_dark.png) ![An open fold and a fold that is closed for a reason, light](pictures/fold_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:fold"
```

Use a [`Fold`] for each section of a panel. Write a summary that is enough while the fold is closed: "48 kHz", not
"Settings of the card". When the section cannot be opened now, pass the reason to `closed_because`. The fold returns to
how the person left it once the reason is gone.

Do not put a fold inside a fold. Do not use one for a single row, because a click would then hide less than the title
shows.
