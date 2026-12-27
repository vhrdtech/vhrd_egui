# ve_picture

Pictures of an egui app from its own frame, with the widgets on them as text, and tools with which the person
points at anything. For an agent that has to see what the person sees, or a bug report. The desktop is never read.

- `take(ctx, window)` asks for a window's next frame; `answer(ctx, ticket)` gives it as a `Shot`, or why there is none.
  A hidden window is not shown for it: the answer is `Late`.
- `Shot::picture` cuts out the whole window, a `Place` (a tile, a part of one) or a drawn shape, scaled down to a
  limit. Password fields are blanked, and in a place's picture what floats over it.
- `Picture::parts` names each visible widget: role, name, value, rectangle in the picture's pixels.
- `reel` films a window: `next_frame` gives every frame it draws, at most at a rate and none while it rests, on any
  thread. It compares and reads the pictures: call it on the film's thread, not the window's. `end_reel` ends it.
- `arm_tool` lets the person draw once over any window: a rectangle, a lasso or a stroke. `tool_ended` gives its
  `Outline`, or the tool back after Esc, a click or the loss of the focus. `Outline::touches` tells what it picks.
- `beside` places a menu next to the drawing, `Mark` keeps showing it. `Drawing::join` shares the armed tool between
  windows with a context each.

- `tell(ui, rect, holds, answer)`: a widget says while it draws what it holds (`Plain`, `Recorded`, `Terminal`).
  `ask_about(ctx, window, region)` runs the closures of those the area touches; `told` gives their answers.
- `Shot::picture_without(blank, ...)` covers the kinds in `Blank`, by default `Terminal`. A widget that told nothing
  counts as `Terminal`: an app that wants its bars and panels on such a picture tells `Plain` for them.

`Shot::picture` blanks passwords only. Who may have a picture of what is for the app to decide.

## Use

```rust
// once
let ticket = ve_picture::take(ctx, ctx.viewport_id())?;
// every frame until it answers
if let Some(answer) = ve_picture::answer(ctx, ticket) {
    let picture = answer?.picture(What::Window, 1.0, 2_000_000)?;
    let (picture, bytes) = picture.png(1_000_000)?; // feature `png`
}
```

Tests: `cargo nextest run -p ve_picture`.
