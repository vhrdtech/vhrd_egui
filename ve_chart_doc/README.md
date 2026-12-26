# ve_chart_doc

A chart as a small JSON document, for agents, reports and the command line: its kind, its inputs with their units, its
looks. The kinds are those of [`ve_chart_kinds`](../ve_chart_kinds).

```rust
use ve_chart_doc::{Document, NoFiles};

let document = Document::read(r#"{
  "chart": 1,
  "kind": "fit",
  "title": "Voltage over a resistor",
  "input": {
    "x": {"title": "Current", "unit": "mA", "values": [1, 2, 3, 4, 5]},
    "y": {"title": "Voltage", "unit": "V", "values": [0.48, 1.03, 1.49, 2.02, 2.49]}
  }
}"#)?;
let made = document.make(&NoFiles)?;
println!("{}", made.read.text());      // b: (504 ± 6) ...
println!("{}", made.assumed.join("\n")); // model: line ...
let svg = made.draw()?.svg();
# assert!(svg.starts_with("<svg"));
# Ok::<(), ve_chart_doc::DocError>(())
```

- **Data** stand in the document, or in a table: a CSV text or file, rows, named columns. A column left out of `input`
  is the one of its name in `data`. Units are turned: a column `f (kHz)` fits a field in Hz. A caller says which files
  can be read, and may keep tables of its own, of which only the columns that a chart takes are read (`Sources`); the
  crate opens none. A column of another table than `data` names it: `{"column": "gain", "table": "runs/cold"}`.
- **What was read** comes beside the picture, as data and as text: margins, peaks, a fit with its errors. `assumed`
  lists every default that was taken.
- **Looks:** `paper` (white, thin lines, curves told apart without their colours, sizes in mm and pt), `light`, `dark`.
- **Errors** name the field and the reason: ``input.gain[3]: a number belongs here, not a text``.
- **`Schema`** says all of it: each kind with its fields, units, defaults and an example. It is made from the code
  that reads a document.
- **Forms:** `Kind::fields` gives the inputs of a kind one by one, with what each takes, for an app that asks a person.
- **Limits** in `limits`: a document can come from anybody.

With the feature `print` a drawing is also written as PNG and PDF, in pure Rust, with fonts that the caller
gives; the feature `plex` has one, IBM Plex Sans.
Like `ve_chart` it needs no egui, GPU, clock or file, and draws the same bytes on every target, wasm included.
