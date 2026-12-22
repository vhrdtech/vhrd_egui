---
level: basic
---

# Notices

A notice says that something needs attention, why, and what to do about it.

<div class="shots" markdown>

![A warning with an action, and an error, dark](pictures/notice_dark.png) ![A warning with an action, and an error, light](pictures/notice_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:notice"
```

Use a [`Notice`] when a person can or must do something, or when a result cannot be trusted. Use the warning tone when
the device still works, and the critical tone when it does not. Keep the text to one sentence, and put the way out into
the advice or the button.

Do not use a notice for a state that is normal, such as "idle": that is a badge in the [header](header_and_folds.md).
Do not use it for a wrong value in a form either, because the problem then stands beside the
[setting](settings.md) itself.
