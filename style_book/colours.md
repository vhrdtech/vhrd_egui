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
- Green means on or live. Blue means that work is under way.
- The colours `crit` and `warn` mean trouble only.
- The bright red of `primary` is the brand's colour, not a warning. It is a thin mark of what is picked, and it
  fills the one prominent button. It never fills a state. Links are red; the text of what is picked and scroll bars
  are not.
- The ring of the keyboard focus is thin and neutral, `focus`. It shows only while the keyboard is in use.
- The picked one of a few choices is turned round: a light ground with dark content, the other way in the light theme.
- Never write a colour value in an app. Take it from `ui.tokens().colors`.

The reasons are in [Look: theme, colour, type](https://github.com/vhrdtech/vhrd_egui/blob/main/docs/ux-guide.md#3-look-theme-colour-type).
