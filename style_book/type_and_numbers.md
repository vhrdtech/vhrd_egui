---
level: basic
---

# Type and numbers

## Type

The panels use IBM Plex Sans for words and IBM Plex Mono for numbers, pin names, and code.

<div class="shots" markdown>

![The five steps of the type scale, dark](pictures/type_dark.png) ![The five steps of the type scale, light](pictures/type_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/design.rs:type"
```

Use body text unless you have a reason not to. Do not set a size in points: take one of the steps above, so that a
person who changes the size of the text changes all of it.

## Numbers

A number that changes must not move anything, neither its own digits nor what stands beside it.

<div class="shots" markdown>

![Four readings with their units, dark](pictures/numbers_dark.png) ![Four readings with their units, light](pictures/numbers_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/design.rs:numbers"
```

- Digits have equal widths, and a value always shows the same number of decimals. The numbers of a column end at the
  same place.
- The unit has a place of its own, with a space before it.
- A negative number has a real minus sign (−), not a hyphen.
- A value that is missing is a dash, and its unit stays. Never show 0 for a value that was not measured.

Use a [`ve_device::Value`] with a [`ve_device::Number`]: the number picks the prefix, such as mA or A, and the value keeps
its width. Outside a device panel, use a `ve_dash::Reading` in a `Readout`, a `StatTile` or an `ActionChip`.

The full rules are in [Lists, numbers and layout](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#6-lists-numbers-and-layout).
