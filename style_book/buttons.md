---
level: basic
---

# Buttons and the words on them

<div class="shots" markdown>

![A prominent button, a plain one, a dangerous one, and one that is off, dark](pictures/buttons_dark.png) ![A prominent button, a plain one, a dangerous one, and one that is off, light](pictures/buttons_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/design.rs:buttons"
```

Use an [`ActionButton`] for one action. A view has at most one prominent button, and it is never
Save: a Save is plain. A button that cannot work now stays
where it is, hatched, and says why on hover.

## Words

- Start with a verb and name the thing: "Copy report", not "Report".
- End with "…" when the click asks a question or opens a dialog: "Erase…".
- Say what happens, not how: "Set to 0 dB", not "Apply".
- Use the same word for the same action in every panel.
- The hover adds what the word cannot say, such as what is lost or what the action leaves alone.

## Actions that throw something away

The first click asks, and the second one does it. The question takes the place of the button, so no dialog opens.

<div class="shots" markdown>

![A button that asks before it erases, dark](pictures/confirm_dark.png) ![A button that asks before it erases, light](pictures/confirm_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/device.rs:confirm"
```

Use a [`ConfirmButton`] when the loss cannot be undone. An action that can be undone needs no question.

## Buttons that belong together

Choices for one thing form one control, with the picked one turned round: a light ground with dark text, the other way in the light theme.

<div class="shots" markdown>

![Three sample rates, one picked and one off, dark](pictures/segments_dark.png) ![Three sample rates, one picked and one off, light](pictures/segments_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/design.rs:segments"
```

Use [`ve_theme::segments::Segments`] for two to six short choices. For more choices, or long ones, use a list that opens. The rules for all
controls are in [Controls, menus and dialogs](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#7-controls-menus-and-dialogs).
