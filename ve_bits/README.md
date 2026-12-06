# ve_bits

Bit layouts for egui: every bit of a buffer or a register, coloured by the field that holds it. For analyzers and
controllers that work with low-level data: a decoded frame, a packed message, an MCU register.

- `Layout`: `Field`s over a buffer, each on `Span`s of bits counted MSB first or LSB first (`BitOrder`), checked
  for overlaps. Read, write and parse a field's value (`value`, `set_raw`, `parse`); no egui in this part.
- `BitStrip`: bytes as eight bit cells with their hex, wrapped to the width; split into nibbles or octal
  digits by `Grouping`.
- `BitRegister`: words of 8 to 64 bits as a datasheet draws a register, bit numbers above and field names below.
- `FieldTable` and `Legend`: one row per field with its bits, value and type; the kinds in use.
- `BitFigure`: a summary line with the bytes as hex, the strip or the registers, the legend and the table.

Views take `&[u8]` to show the bytes or `&mut [u8]` to edit them: a click flips a bit, a value is typed into the
table. An edit comes back as an `Edit` with the bytes before it, for the app's undo. Views with the same `id_salt`
light up the hovered field in each other.

The bits look like the WireWeaver book's `bits` figure: each kind's colour pair from the theme
(`ve_theme::Palette::figure`), digits in the kind's ink, a bar where a field starts.

`BitStyle::default().with_scale(1.5)` draws the strip and the registers larger apart from the app's zoom; the
legend and the table keep the app's text size. With the feature `serde` an app saves the style with its settings.

## Use

```rust
use ve_bits::{BitFigure, BitOrder, Field, Interp, Kind, Layout, Span};

let layout = Layout::new(BitOrder::MsbFirst, vec![
    Field::new("temperature", Kind::Value, Span::bytes(0, 2)).interp(Interp::Signed),
    Field::new("valid", Kind::Flag, Span::new(16, 1)).interp(Interp::Bool),
    Field::new("padding", Kind::Padding, Span::new(17, 7)),
])?;
// in ui():
let r = BitFigure::editable(&layout, &mut bytes).id_salt("sensor").show(ui);
if let Some(edit) = r.edit {
    undo.push(edit);
}
```

Run the demo (a WireWeaver message, a UART control register, a CAN frame):
`cargo run -p ve_demo -- --page bits`.

A web crate: it builds for `wasm32-unknown-unknown` (`just check-wasm`).
