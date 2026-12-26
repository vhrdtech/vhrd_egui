# scopewright-charts

Charts of measurements for Typst: Bode plots with their margins, fits with their errors, eye diagrams, Smith charts,
spectra, message ladders, and more. They are drawn while the page is compiled, in the font and the width of the page.

```typ
#import "@local/scopewright-charts:0.1.0" as charts

#figure(
  charts.bode(csv("loop.csv")),
  caption: [Loop gain at 2 A.],
)
```

## A chart from data

There is one function for each kind of chart: `lines`, `bode`, `step`, `edge-timing`, `distribution`, `eye`, `bathtub`,
`smith`, `s-parameters`, `constellation`, `spectral-mask`, `spectrum`, `waterfall`, `message-ladder`, `answer-times`,
`bus-load`, `fit`, `calibration`, `groups`, `chromatogram`, `mass-spectrum`, `voltammogram`, `impedance`,
`gamma-spectrum`, `decay`, and `diffraction`.

The one argument without a name is the table of the data. It can be rows, as `csv()` gives them, the text of a CSV file,
or a dictionary of columns. The first row names the columns, with their units: `Frequency (kHz)`. A chart finds the
columns that it needs by these names and converts their units.

All other arguments have names, and most are inputs of the kind. They can hold data too:

```typ
#charts.fit(
  x: (title: "Time", unit: "s", values: (0, 1, 2, 3)),
  y: (title: "Voltage", unit: "V", values: (5.0, 3.9, 3.1, 2.5)),
  model: "decay",
)
```

`charts.schema()` lists every kind with its inputs, their units and defaults, and a worked example.

| Argument | Meaning | If left out |
|---|---|---|
| `width` | A length, or a part of the place: `75%` | The width of the place |
| `height` | A length, or a part of the place | In the proportion of the kind |
| `size` | The size of the font | 0.8 of the page's |
| `theme` | `"paper"`, `"light"`, or `"dark"` | `"paper"` |
| `colour` | With `false`, all is black and grey | `true` |
| `fine-lines` | Fine lines between those with numbers | `true` |
| `notes` | What was read, under the chart | `true` |
| `title`, `source` | What it shows and where the data come from, for `answer` | None |
| `axes` | Changes to the axes, as in a chart document | None |
| `input` | A dictionary of inputs whose names are taken by this table | None |

## A whole chart document

A chart document is a JSON file that describes a chart: its kind, its data, and its look. `chart` draws one, and takes
the arguments of the table above from `width` to `notes`. A page has to read the files that a document names, because a
plugin cannot open files:

```typ
#charts.chart(read("figure.json"), files: ("loop.csv": read("loop.csv")))
```

## Numbers for the text

`answer` gives what a chart reads from its data, so that the text and the picture never differ:

```typ
#let loop = charts.chart-document("bode", csv("loop.csv"))
#let margin = charts.answer(loop).facts.find(fact => fact.name == "phase margin")

The phase margin is #calc.round(margin.value, digits: 1)°.

#charts.chart(loop)
```

The answer has `facts` (each with `name`, `value`, `error`, `unit`, and `text`), `tables`, `text`, `notes`, `caption`,
and `assumed`, which lists every default that the chart used.
