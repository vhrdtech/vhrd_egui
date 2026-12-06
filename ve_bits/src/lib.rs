//! Bit layouts for egui (BITS): every bit of a buffer or a register, coloured by the field that holds it.
//!
//! For analyzers and controllers of low-level data: a decoded frame, a packed message, an MCU register.
//!
//! - [`Layout`] (BITS-1): checked [`Field`]s over a buffer, each on [`Span`]s of bits counted in a
//!   [`BitOrder`]; read, write and parse a field's value ([`Layout::value`], [`Layout::set_raw`],
//!   [`Layout::parse`]). No egui.
//! - [`BitStrip`] (BITS-2): bytes as eight bit cells with their hex, wrapped to the width; split into nibbles or
//!   octal digits by [`Grouping`] (BITS-7).
//! - [`BitRegister`] (BITS-3): words of a [`Word`], bit numbers above and field names below, as a datasheet
//!   draws a register.
//! - [`FieldTable`] and [`Legend`] (BITS-4): one row per field, values typed in when editing; the kinds used.
//! - [`BitFigure`]: summary line, strip or registers, legend and table together.
//!
//! Views with the same `id_salt` light up the hovered field in each other. Each view takes `&[u8]` to show or
//! `&mut [u8]` to edit; an edit comes back as an [`Edit`] holding the bytes before it, for the app's undo.
//!
//! Run the demo: `cargo run -p ve_demo -- --page bits`.

mod figure;
mod layout;
mod look;
mod register;
mod strip;
mod table;

pub use figure::{BitFigure, View};
pub use layout::{
    Access, BitOrder, Endian, FIELDS_MAX, Field, Interp, Kind, LEN_BYTES_MAX, Layout, LayoutError,
    NUMBER_BITS_MAX, ParseError, Span, Value, ValueError,
};
pub use look::{BitStyle, BitsResponse, Edit, SCALE_MAX, SCALE_MIN, kind_colors};
pub use register::{BitRegister, Word};
pub use strip::{BitStrip, Grouping};
pub use table::{CHIP_BITS_MAX, FieldTable, Legend};
