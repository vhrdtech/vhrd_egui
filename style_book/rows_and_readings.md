---
level: basic
---

# Rows, readings, and levels

A row is a name and its value. A reading is a number that changes while you watch it. A level bar shows a reading
against its range.

<div class="shots" markdown>

![A level bar above a row with a reading, dark](pictures/rows_dark.png) ![A level bar above a row with a reading, light](pictures/rows_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:level"
```

## When to use each

| Part | Use it for | Do not use it for |
|---|---|---|
| [`ve_device::row`] | One name and one value or control | Many channels with the same columns: use a [table](tables.md) |
| [`Reading`] | A number that changes by itself | Text, or a number that stays the same |
| [`ve_device::LevelBar`] | A level with a known range and a limit | A share of finished work |

Pass the widest text a reading can have to `widest`. The reading then keeps that much room, and neither the unit nor
anything after it moves. [Type and numbers](type_and_numbers.md) explains how numbers are written.

On the bar, the filled part is the level and the lighter part reaches the peak. The thin line is the highest value
lately, and the red line is the limit.
