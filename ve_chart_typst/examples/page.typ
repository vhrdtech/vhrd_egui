// One page with four charts, in the page's font and at its width: `typst compile --root .. page.typ` after
// `just typst-plugin`.
#import "../package/lib.typ" as charts

#set page(paper: "a4", margin: (x: 20mm, y: 18mm))
#set text(size: 10pt)
#set par(justify: true)

= Step-down converter, first board

#let loop = charts.chart-document("bode", csv("loop.csv"), critical: "half turn", title: "Loop gain at 2 A", source: "simulated")
#let read-value(name) = charts.answer(loop).facts.find(fact => fact.name == name).value

The loop crosses 0 dB at #calc.round(read-value("crossover frequency") / 1000, digits: 1) kHz with a phase margin of
#calc.round(read-value("phase margin"), digits: 1)°. The numbers in this sentence are
read by the chart itself, so that text and picture never differ.

#figure(charts.chart(loop, height: 72mm), caption: [Loop gain at 2 A, simulated.])

#grid(
  columns: (1fr, 1fr),
  gutter: 6mm,
  figure(
    charts.fit(
      x: (title: "Time", unit: "s", values: (0, 1, 2, 3, 4, 6, 8, 10, 13, 16, 20)),
      y: (
        title: "Voltage",
        unit: "V",
        values: (5.03, 3.98, 3.3, 2.63, 2.16, 1.4, 0.932, 0.611, 0.355, 0.134, 0.07),
      ),
      error: 0.05,
      model: "decay",
      notes: false,
    ),
    caption: [Discharge of the output capacitor over 47 kΩ.],
  ),
  figure(
    charts.lines(
      (
        ("Time (min)", "Case (°C)", "Heat sink (°C)"),
        (0, 22, 22), (1, 26, 38.1), (2, 29.1, 47.9), (3, 31.5, 53.9), (4, 33.4, 57.5), (5, 34.8, 59.6), (6, 36, 61),
        (7, 36.9, 61.8), (8, 37.6, 62.2), (9, 38.1, 62.5), (10, 38.5, 62.7), (11, 38.8, 62.8), (12, 39.1, 62.9),
      ),
      x: "Time",
      input: (title: "Temperature"),
      curves: ((name: "Case", y: "Case"), (name: "Heat sink", y: "Heat sink")),
    ),
    caption: [Warm-up at full load.],
  ),
)

#figure(charts.chart(read("ladder.json"), width: 75%, height: 75mm), caption: [The sensor answers late once.])
