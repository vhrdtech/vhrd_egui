# ve_ruler

The rules of a ruler, for a timeline and for the axes of a chart, without egui:

- `exact`, `date`: time on a clock's own grid and the calendar, on integers. A tick and its text are exact to the last
  digit; a text that had to round starts with `~`.
- `ladder`, `comb`: the steps 1, 5, 10 and so on up to days, months and years, which of them are drawn at a zoom, and a
  tick as long as its coarsest step is wide.
- `fit`, `labels`: the finest step whose labels fit, the prefix they share, and labels that fade where their room ends.
- `tag`: the pointer's value, as exact as a point on the screen, and where its tag stands.
- `text`: times of day, dates and seconds.

A clock is given by its ticks per second and a tick by its number:

```rust
use ve_ruler::{Grid, text::{WallShape, fmt_wall}};

let clock = Grid::of_rate(1_000, 1).expect("a rate above 0");
let time = clock.tick(1_795_003_394_452);
assert_eq!(fmt_wall(time, &clock, WallShape::Fraction(3), true), "2026-11-18 12:03:14.452");
```

`ve_ruler_ui` paints it with egui.
