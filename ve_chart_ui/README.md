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
| the pointer in a pane | a tag on each axis with the value there |
| the pointer on the name of an axis that is cut | the whole name |
| the pointer on a mark | a card with its value, at most three rows |
| wheel over the numbers or the name of an axis | zooms that axis |
| Ctrl and wheel, or a pinch | zooms about the pointer |
| Shift and wheel, or the wheel sideways | moves along the axis across |
| Alt with either | five times as fast |
| drag | shows what is in the box, or hands it to the app, or moves the chart (`Drag`) |
| drag with Shift, where a drag moves the chart | hands the box to the app; with Ctrl too it adds to the choice |
| drag with the middle or right button | moves the chart |
| drag of a movable rule | moves it, before all else |
| drag of the numbers of an axis | stretches that axis |
| double click | shows the whole chart; over the numbers of an axis, all of that axis |
| left, right | reads the next mark; with Shift the next row, with Ctrl a longer step |
| up, down | reads another layer |
| N, Shift and N | next peak, the one before |
| F, Shift and F | next gap or fault, the one before |
| plus, minus, Home | zoom in, out, the whole chart |
| P | pins the card, or removes it |
| Esc | stops reading |
| a 3D mouse, where the app gives its motion | moves along both axes; a push or pull zooms about the pointer, or the middle |

The wheel keys are a setting, `ve_chart::WheelKeys` and `StripKeys`: an app gives a chart the keys of its other views.

## Features

`view`, on by default, is the chart itself, with the fonts and the icon font of `ve_theme`. An app that turns the default
features off and wants a chart names it. Without it the crate has only the readers of the wheel, for a view that draws
itself.

## What an app does

- `ChartView::show_with` changes a card before it shows: more rows, what a click does.
- `ChartView::show_dressed` takes a `Dress`, which also paints under the marks.
- `ChartResponse` tells the mark under the pointer, the values there, the click, the box and the rule that is moved. The
  chart itself only shows.
- `View::is_open` lets a person go past the ends of the data. `ChartView::set_wheel_moves_up` gives the chart the plain
  wheel.
- `ChartView::steer` takes the `Motion` of a device such as a 3D mouse, for the next frame. The app reads the device,
  chooses the chart it moves (`ChartView::id_in` names one) and draws on while it is pushed.
  `ChartView::is_always_whole` tells a chart that nothing moves.
- `ChartView::axes` tells where the name and the numbers of each axis are on screen, for a button or a menu there: call it
  after `show`, in the same frame. `ChartView::set_name_room` keeps room beside the names.
- `ChartView::strip` is the room of an axis' numbers, `ChartView::set_heat` the colours of a map, `swatch` the look of a
  layer for a legend.
- `WheelTurn`, `ChartTurn`, `StripTurn` and `zoom_factor` read the wheel for a view of another kind with the same keys.
- `ChartView::link_x` marks a moment that another view points at; `ChartResponse::reading` is the way back.
- `ChartView::highlight` lets one layer stand out.
- `ChartView::to_svg` gives the picture as it is shown, for paper or a report.
- `ChartPainter` alone paints a `Scene`, for a widget of another kind.

A Smith chart, a polar one and a triangle are always whole.
