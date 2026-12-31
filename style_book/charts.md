---
level: basic
---

# Charts

A chart shows how a value changes or how it is spread. `ve_chart_ui` draws lines, points, bars, heat maps, Smith charts
and more, with the same card, zoom and keys on each.

<div class="shots" markdown>

![Two steps of an output and a dotted limit, dark](pictures/chart_dark.png) ![Two steps of an output and a dotted limit, light](pictures/chart_light.png)

</div>

```rust
--8<-- "ve_demo/tests/it/style_book/chart.rs:chart"
```

Keep the `ChartView` and the `Chart` with the app's state. Build the chart again only when its data changes.

To try every kind, run `cargo run -p ve_demo -- --page chart`.

## Rules for a chart

- Give each axis a title and a unit. The chart picks the prefix, one for the whole axis.
- Keep a title short. It stands at the arrow of its axis; one with no room is cut, and its tooltip has the whole.
- Tell two series apart by more than colour: a dash, a symbol, or a name at the line.
- Leave red and orange to trouble. The theme's series colours have neither.
- Say why values are missing with a `Gap`. The chart draws no line over it.
- Lay a limit over the data with `Layer::over`, so that the axes keep to the data.

`ve_chart::check` finds these faults in a test.

## What a person can do

| Input | Effect |
|---|---|
| Point at the marks | a tag on each axis with the value there |
| Rest on a mark | a card with its value |
| P | pins the card, or removes it |
| Ctrl and wheel, or a pinch | zooms at the pointer |
| Wheel over the numbers or the name of an axis | zooms that axis |
| Shift and wheel, or drag with the middle button | moves the chart |
| Drag | zooms to the box |
| Double click, or Home | shows the whole chart |
| Arrows | go from mark to mark |
| N, F | go to the next peak or fault; with Shift, to the one before |

The wheel alone scrolls the page around the chart.
