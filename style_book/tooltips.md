---
level: basic
---

# Tooltips

Everything on a panel explains itself while the pointer rests on it: a name says what it means, a button what it does,
and a button that is off what would turn it on.

<div class="shots" markdown>

![The reason why a button is off, dark](pictures/tooltip_dark.png) ![The reason why a button is off, light](pictures/tooltip_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/tooltip.rs:tooltip"
```

A button's card has its name, its key at the right end if it has one, and what a click does now. While the button is off
the card has the reason after "Off:" instead: write what stops it and what turns it on. The card is `ve_theme::Tip`;
the buttons of the theme make it themselves, and `ActionButton::key` gives the key.

Write one sentence that adds something to the word on the screen. "Record" with the tooltip "Record" helps nobody. Do
not put anything into a tooltip that a person must know before they act: show that as text, because a touch screen has
no hover.

## The card of an item on the timeline

An item on a timeline has a card instead of a sentence. It has at most eight short lines, always in this order:

1. The title, with the key value at the right.
2. The start and the duration.
3. The distance to the cursor and to the last item of the same kind.
4. At most three fields.
5. A key, and what it shows.

The card belongs to eventfull, the crate that draws the timeline.
[Its drawings](https://github.com/vhrdtech/eventfull/blob/main/docs/design/mockups/tooltips/README.md) show it for every kind of item. The rules for all tooltips are in
[Help and explanation](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#4-help-and-explanation).
