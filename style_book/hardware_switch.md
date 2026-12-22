---
level: basic
---

# Hardware switch and actions that ask

## Hardware switch

A hardware switch shows what the device reported, not what somebody clicked. A click only asks. The switch moves when
the device answers, so the panel never claims that power is on while it is off.

<div class="shots" markdown>

![A switch the device reported as on, dark](pictures/switch_dark.png) ![A switch the device reported as on, light](pictures/switch_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:switch"
```

Use a [`HardwareSwitch`] for anything that is on or off in the device itself, such as a supply or a relay. Do not use it
for a choice that only the app knows, such as showing a grid: a plain
[`Switch`] changes at once.

The switch also shows a request that waits, a request the device refused, and a state nobody knows. Those looks and the
colour of a switch that is on are not decided: see [open choices](open_choices.md).

## An action that asks first

An action that loses something asks in place, before it runs. The question says what is lost.

<div class="shots" markdown>

![A question with Cancel and Erase, dark](pictures/confirm_dark.png) ![A question with Cancel and Erase, light](pictures/confirm_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:confirm"
```

Use a [`ConfirmButton`] for an action that cannot be undone. Do not use it for an action that can: a question that
people always answer with yes is no longer read. The rule is in
[Controls, menus and dialogs](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#7-controls-menus-and-dialogs).
