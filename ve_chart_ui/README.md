# ve_chart_ui

Shows a chart of `ve_chart` in egui: in the colours of the theme, with a card at the pointer, zoom, pan and the keyboard.

```rust,no_run
use ve_chart::{Axis, Chart, Column, Layer, Look, Mark, Pane, Series, Xy};
use ve_chart_ui::ChartView;

struct Tile {
    chart: Chart,
    view: ChartView, // what is zoomed, read and pinned; kept with the app's state
}

impl Tile {
    fn new() -> Result<Self, ve_chart::DataError> {
        let time = Column::Even { start: 0.0, step: 1e-3, len: 1000 };
        let level = (0..1000).map(|i| f64::from(i % 100)).collect::<Column>();
        let layer = Layer::new("ramp", Mark::Line(Series::new(time, level)?), Look::series(0));
        let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
        Ok(Self {
            chart: Chart::new([Pane::new(plane, [layer])]),
            view: ChartView::new("ramp").title("Ramp"),
        })
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        let r = self.view.show(ui, &self.chart);
        if let Some(hit) = r.clicked {
            // show the row `hit.row` elsewhere
        }
    }
}
```

## What a person does

| Input | What it does |
|---|---|
| the pointer on a mark | a card with its value, at most three rows |
| wheel over the numbers of an axis | zooms that axis |
| Ctrl and wheel, or a pinch | zooms about the pointer |
| Shift and wheel, or the wheel sideways | moves along the axis across |
| Alt with either | five times as fast |
| drag | shows what is in the box, or hands it to the app (`BoxDoes`) |
| drag with the middle or right button | moves the chart |
| double click | shows the whole chart |
| left, right | reads the next mark; with Shift the next row, with Ctrl a longer step |
| up, down | reads another layer |
| N, Shift and N | next peak, the one before |
| F, Shift and F | next gap or fault, the one before |
| plus, minus, Home | zoom in, out, the whole chart |
| P | pins the card, or removes it |
| Esc | stops reading |

The wheel keys are a setting, `Gestures`: an app gives a chart the keys of its other views.

## What an app does

- `ChartView::show_with` changes a card before it shows: more rows, what a click does.
- `ChartResponse` says what is read, what was clicked and which box was drawn. The chart itself only shows.
- `ChartView::link_x` marks a moment that is pointed at elsewhere; `ChartResponse::reading` is the way back.
- `ChartView::highlight` lets one layer stand out.
- `ChartView::to_svg` gives the picture as it is shown, for paper or a report.
- `ChartPainter` alone paints a `Scene`, for a widget of another kind.

A Smith chart, a polar one and a triangle are always whole.
