---
level: basic
---

# States

A device panel is made of the controls on this page. Each row is one kind of control, and each column is one state it
can be in. A state looks the same on every control, so you learn it once.

![Twelve kinds of control in ten states, dark](pictures/states_dark.png)

![Twelve kinds of control in ten states, light](pictures/states_light.png)

To try the first column with a mouse and a keyboard, run `cargo run -p ve_demo -- --page device`.

## What each state means

Every control takes a [`ve_device::State`]. The state says how far the value can be believed, and whether a click does
something.

| State | How it looks | When to use it |
|---|---|---|
| `Ready` | Green when it is on or live | The control can be used now |
| `Busy` | Blue, with a word and the share that is done | The device works on a request. The control takes no second one |
| `Unread` | A dash, and the unit stays | The device has not reported the value yet |
| `NotNow` | Hatched | The control cannot be used now. The tooltip gives the reason |
| `Gone` | Grey, with the last value | The device is away |
| `Warning` | Amber, with a word or a sign | It works, but somebody must look at it |
| `Trouble` | The red of trouble, with a word or a sign | It does not work. A click may try again |

A pale ground shows what the pointer is on, and a thin neutral outline shows where the keyboard is, only while the keyboard is in use.

## A control asks, and the device answers

A control shows what the device reported. A click changes nothing by itself: it returns what the person wants. Send
that to the device, show `Busy`, and change the value when the device has answered.

<div class="shots" markdown>

![A switch that waits for the device, dark](pictures/switch_dark.png) ![A switch that waits for the device, light](pictures/switch_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:switch"
```

If the device refuses, pass `State::refused` with the reason. Do not hide a control that cannot be used, because a
person then looks for it in vain. The rules are in
[Speed, state and errors](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#9-speed-state-and-errors).
