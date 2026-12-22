---
level: basic
---

# Colours and their meaning

Every colour has a name that says what it is for. The code uses the name, and the theme gives it one value for dark and
one for light.

<div class="shots" markdown>

![The named colours and what each one says, dark](pictures/colours_dark.png) ![The named colours and what each one says, light](pictures/colours_light.png)

</div>

## Badges

A badge is a word in a frame. Its tone gives the colour, the word gives the meaning, and the hover gives the reason.

<div class="shots" markdown>

![Badges in five tones, dark](pictures/badges_dark.png) ![Badges in five tones, light](pictures/badges_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/design.rs:badges"
```

Use a badge for a state that is one word long. Do not use one for a value or a sentence.

## What to keep in mind

- A colour never stands alone. A word or a mark always says the same thing.
- The colours `crit` and `warn` mean trouble only.
- The bright red of `primary` is the brand's colour, not a warning. It marks the prominent button and what is picked.
- Never write a colour value in an app. Take it from `ui.tokens().colors`.

The reasons are in [Look: theme, colour, type](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#3-look-theme-colour-type).
