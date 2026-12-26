# ve_chart

The core of every chart: scales, ticks with units, marks, panes with a shared axis, names that make room for each other,
the hit test, and the reduction of millions of values to the pixels there are.

It knows no egui, no GPU and no store. A `Chart` goes in, a `Scene` of shapes in points comes out. A shape says what it
means (`Role::Warning`, a fine grid line), never a colour. A painter draws it with the theme of its app; `svg` writes
it for paper; `check` asks it for the faults a chart must not have.

```rust
use ve_chart::{Axis, Canvas, Chart, Column, Layer, Layout, Look, Mark, Palette, Pane, Scale, Series, Words, Xy, svg};

let x = Column::Even { start: 100.0, step: 100.0, len: 1000 };
let gain = (0..1000).map(|i| 1.0 / (1.0 + f64::from(i) / 50.0)).collect::<Column>();
let layer = Layer::new("filter", Mark::Line(Series::new(x, gain)?), Look::series(0));
let plane = Xy::new(Axis::new("Frequency", "Hz").scale(Scale::Log), Axis::new("Gain", ""));
let chart = Chart::new([Pane::new(plane, [layer])]);

let words = Words::default();
let mut layout = Layout::new();
let scene = layout.update(&chart, &Canvas::new([480.0, 300.0], &words))?;
assert_eq!(ve_chart::check(&chart, scene), []);
let picture = svg(scene, &Palette::PAPER, "Gain of the filter");
# assert!(picture.starts_with("<svg"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## What it keeps

- **Ticks**: main lines with a number and fine ones between (`Chart::fine_lines`, on by default), as many as there is
  room for, at least two numbers on every axis, never the same number twice.
- **Units**: one prefix for a whole axis, chosen by `exact_units`: 10 kHz, never 0.2e6.
- **Still panes**: a `Layout` kept from frame to frame never moves a pane because a value changed; the room for numbers
  only grows.
- **Cost by pixels**: a series makes its lowest and highest values once, on any thread. A frame then reads a few of them
  for each pixel, and a warm frame allocates nothing. A curve whose x turns back is simplified to a quarter of a pixel;
  noise all over the pane is drawn as the boxes it lies in.
- **Gaps**: not recorded, not trusted and left out are hatched each in its way, values off the pane are marked at its
  edge, and no line crosses a gap.
- **Names**: a name moves, then it is shortened, then it is listed in `Scene::left_out` for a card.
- **The same picture everywhere**: every sine and logarithm is libm's, so a scene has the same bits on x86, ARM and
  wasm32.

## Parts

| File | What |
|---|---|
| `scale.rs`, `ticks/`, `unit.rs` | where a value lies, its ticks, its number |
| `data/` | columns, series with gaps and errors, bins, cells, contours |
| `chart.rs` | what a chart is: panes, axes, layers, marks, looks |
| `layout/`, `draw/`, `labels.rs` | from a chart to a scene |
| `scene.rs`, `svg.rs`, `palette.rs` | the shapes, and SVG with colours of its own |
| `hit.rs` | the mark under the pointer, the reading at an x, the chart in words |
| `check.rs` | the checker |

The types of `chart.rs` are close to a document, but not frozen: no format reads or writes them yet.
