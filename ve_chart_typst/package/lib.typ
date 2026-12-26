// Charts of measurements, drawn while the page is compiled, in the font and the width of the page.
//
//   #import "@local/scopewright-charts:0.1.0" as charts
//   #charts.bode(csv("loop.csv"))
//
// README.md of the package says what each function takes.

#let _plugin = plugin("charts.wasm")

// `fine-lines` of Typst is `fine_lines` of a document.
#let _snake(fields) = {
  let out = (:)
  for (name, value) in fields { out.insert(name.replace("-", "_"), value) }
  out
}

// The files that a document names, by their names, as JSON for the plugin.
#let _files(files) = {
  let out = (:)
  for (name, text) in files { out.insert(name, if type(text) == bytes { str(text) } else { text }) }
  bytes(json.encode(out))
}

// A document as a dictionary: it may come as one, as the text of a JSON file, or as its bytes.
#let _dictionary(document) = {
  if type(document) == dictionary { document } else {
    let read = json(if type(document) == str { bytes(document) } else { document })
    assert(type(read) == dictionary, message: "a chart document is an object")
    read
  }
}

// The fields of `look` that a caller has set.
#let _look(theme, colour, fine-lines, notes) = {
  let given = (theme: theme, colour: colour, fine_lines: fine-lines, notes: notes)
  for (name, value) in given { if value != auto { ((name): value) } }
}

// A length for a document.
#let _mm(length) = str(calc.round(length.to-absolute().mm(), digits: 4)) + " mm"

// How wide each letter is in the font in use, in parts of its size. Needs context.
#let _letters(document) = {
  let size = 100pt
  let width(body) = measure(text(size: size, hyphenate: false, body)).width
  // between two others, as a space alone has no width
  let around = width("nn")
  let out = (:)
  for letter in str(_plugin.letters(document)).codepoints() {
    out.insert(letter, calc.max(0.0, (width("n" + letter + "n") - around) / size))
  }
  bytes(json.encode(out))
}

// A text of a chart, its middle at x and its baseline at y.
#let _label(label, ground) = {
  let write(..how) = box(text(
    size: label.size * 1pt,
    top-edge: "baseline",
    bottom-edge: "baseline",
    hyphenate: false,
    ..how,
    label.text,
  ))
  let fill = rgb(label.colour)
  let start = label.x * 1pt - measure(write()).width / 2
  let put(body) = place(top + left, dx: start, dy: label.y * 1pt, body)
  if label.halo {
    let edge = stroke(paint: rgb(ground), thickness: label.size * 0.25pt, join: "round")
    put(write(fill: rgb(ground), stroke: edge))
  }
  put(write(fill: fill))
}

/// Draws a chart document: a dictionary, or `read("figure.json")`.
///
/// - width: `auto` for that of the document, else that of the place it stands in; a length or a part of that place.
/// - height: `auto` for that of the document, else in the proportion of the kind.
/// - size: the font's size; `auto` for that of the document, else 0.8 of the page's.
/// - theme, colour, fine-lines, notes: as in `look` of a document.
/// - files: the files it names: `("loop.csv": read("loop.csv"))`.
#let chart(
  document,
  width: auto,
  height: auto,
  size: auto,
  theme: auto,
  colour: auto,
  fine-lines: auto,
  notes: auto,
  files: (:),
) = layout(place-size => context {
  let document = _dictionary(document)
  let look = document.at("look", default: (:)) + _look(theme, colour, fine-lines, notes)
  let resolve(length, whole) = {
    if type(length) == ratio { length * whole } else if type(length) == relative {
      length.length.to-absolute() + length.ratio * whole
    } else { length }
  }
  if width != auto { look.insert("width", _mm(resolve(width, place-size.width))) } else if (
    "width" not in look and place-size.width.pt() < float.inf
  ) { look.insert("width", _mm(place-size.width)) }
  if height != auto { look.insert("height", _mm(resolve(height, place-size.height))) }
  if size != auto or "font" not in look {
    let size = if size == auto { 0.8em } else { size }
    look.insert("font", str(calc.round(size.to-absolute().pt(), digits: 4)) + " pt")
  }
  let document = bytes(json.encode(document + (look: look)))
  let picture = json(_plugin.draw(document, _letters(document), _files(files)))
  block(width: picture.width_mm * 1mm, height: picture.height_mm * 1mm, breakable: false, {
    set par(first-line-indent: 0pt, justify: false)
    place(top + left, image(
      bytes(picture.svg),
      format: "svg",
      width: 100%,
      height: 100%,
      alt: picture.description,
    ))
    // the picture has said it all in words already
    pdf.artifact(block(width: 100%, height: 100%, {
      for label in picture.texts { _label(label, picture.ground) }
    }))
  })
})

/// What was read from the data of a chart document, for the text around it: `facts`, `tables`, `text`, `notes`,
/// `assumed`, `caption`.
#let answer(document, files: (:)) = {
  json(_plugin.answer(bytes(json.encode(_dictionary(document))), _files(files)))
}

/// All kinds with their fields, units, defaults and an example each, and the fields of a document.
#let schema() = json(_plugin.schema())

/// A chart document of a kind, for `chart` and `answer`.
///
/// The data are `csv("loop.csv")` or other rows, `read("loop.csv")`, or a dictionary of columns by their names. Every
/// other named argument is an input of the kind; `input` takes those whose names are taken here.
#let chart-document(kind, ..inputs, title: none, source: none, axes: none, input: (:)) = {
  let document = (chart: 1, kind: kind.replace("-", "_"))
  if title != none { document.insert("title", title) }
  if source != none {
    document.insert("source", if type(source) == str { (recording: source) } else { source })
  }
  let data = inputs.pos()
  assert(data.len() <= 1, message: kind + " takes its data as one argument, the inputs by their names")
  for data in data {
    let table = if type(data) == str { (text: data) } else if type(data) == bytes { (text: str(data)) } else if (
      type(data) == array
    ) { (rows: data) } else { (columns: data) }
    document.insert("data", table)
  }
  if axes != none { document.insert("axes", if type(axes) == array { axes } else { (axes,) }) }
  document + (input: _snake(inputs.named()) + input)
}

#let _kind(
  kind,
  ..inputs,
  width: auto,
  height: auto,
  size: auto,
  theme: auto,
  colour: auto,
  fine-lines: auto,
  notes: auto,
) = chart(
  chart-document(kind, ..inputs),
  width: width,
  height: height,
  size: size,
  theme: theme,
  colour: colour,
  fine-lines: fine-lines,
  notes: notes,
)

// A function for each kind. A test compares them with the kinds of the plugin.
#let lines = _kind.with("lines")
#let bode = _kind.with("bode")
#let step = _kind.with("step")
#let edge-timing = _kind.with("edge_timing")
#let distribution = _kind.with("distribution")
#let eye = _kind.with("eye")
#let bathtub = _kind.with("bathtub")
#let smith = _kind.with("smith")
#let s-parameters = _kind.with("s_parameters")
#let constellation = _kind.with("constellation")
#let spectral-mask = _kind.with("spectral_mask")
#let spectrum = _kind.with("spectrum")
#let waterfall = _kind.with("waterfall")
#let message-ladder = _kind.with("message_ladder")
#let answer-times = _kind.with("answer_times")
#let bus-load = _kind.with("bus_load")
#let fit = _kind.with("fit")
#let calibration = _kind.with("calibration")
#let groups = _kind.with("groups")
#let chromatogram = _kind.with("chromatogram")
#let mass-spectrum = _kind.with("mass_spectrum")
#let voltammogram = _kind.with("voltammogram")
#let impedance = _kind.with("impedance")
#let gamma-spectrum = _kind.with("gamma_spectrum")
#let decay = _kind.with("decay")
#let diffraction = _kind.with("diffraction")
