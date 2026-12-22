---
level: basic
---

# Tables of pins and channels

A table compares things that have the same columns, such as the pins of a connector.

<div class="shots" markdown>

![A table with a picked pin and a pin that is taken, dark](pictures/table_dark.png) ![A table with a picked pin and a pin that is taken, light](pictures/table_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:table"
```

Use a [`ChannelTable`] for the pins, channels, or formats of one device. A row that cannot be picked stays in the table
in grey and says why on hover, so nobody searches for a pin that is missing.

Do not use it for a long or growing list with sorting and filtering. The crate
[egui_tabular](https://github.com/romixlab/egui_tabular) is made for that.
