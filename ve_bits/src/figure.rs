//! The whole figure: a summary line, the strip or the registers, the legend and the field table, linked.

use std::fmt::Debug;
use std::hash::Hash;

use egui::{Id, RichText, Ui};
use ve_theme::Tokens;

use crate::layout::Layout;
use crate::look::{BitStyle, BitsResponse, Buf};
use crate::register::{BitRegister, Word};
use crate::strip::{BitStrip, Grouping};
use crate::table::{FieldTable, Legend};

/// How the figure draws the bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// Bytes wrapped to the width ([`BitStrip`]).
    #[default]
    Strip,
    /// Registers of a word each ([`BitRegister`]).
    Register(Word),
}

/// Bits, legend and field table of one buffer, as the WireWeaver book's "where each bit goes" figure.
///
/// The summary line says how many bits and bytes there are and holds the bytes as hex to copy. Hovering a bit
/// or a row lights up the field in both. With [`Self::editable`] bits flip on a click and values are typed in.
///
/// ```ignore
/// let r = BitFigure::editable(&layout, &mut bytes).id_salt("reading").show(ui);
/// if let Some(edit) = r.edit { undo.push(edit); }
/// ```
#[must_use = "call .show(ui)"]
pub struct BitFigure<'a> {
    layout: &'a Layout,
    buf: Buf<'a>,
    salt: Id,
    style: BitStyle,
    view: View,
    grouping: Grouping,
}

impl<'a> BitFigure<'a> {
    /// A figure of `bytes`, read-only.
    pub fn new(layout: &'a Layout, bytes: &'a [u8]) -> Self {
        Self::with(layout, Buf::Shown(bytes))
    }

    /// A figure whose bits and values can be changed; [`BitsResponse::edit`] says what changed.
    pub fn editable(layout: &'a Layout, bytes: &'a mut [u8]) -> Self {
        Self::with(layout, Buf::Edited(bytes))
    }

    fn with(layout: &'a Layout, buf: Buf<'a>) -> Self {
        Self {
            layout,
            buf,
            salt: Id::unique("ve_bits"),
            style: BitStyle::default(),
            view: View::default(),
            grouping: Grouping::default(),
        }
    }

    /// Different for each figure on screen.
    pub fn id_salt(mut self, salt: impl Hash + Debug) -> Self {
        self.salt = Id::unique(salt);
        self
    }

    /// Sizes.
    pub fn style(mut self, style: BitStyle) -> Self {
        self.style = style;
        self
    }

    /// Strip or registers.
    pub fn view(mut self, view: View) -> Self {
        self.view = view;
        self
    }

    /// Bytes, nibbles or octal digits in the strip; the registers keep whole bytes.
    pub fn grouping(mut self, grouping: Grouping) -> Self {
        self.grouping = grouping;
        self
    }

    /// Draws the figure.
    pub fn show(mut self, ui: &mut Ui) -> BitsResponse {
        let tokens = Tokens::of_ui(ui);
        ui.vertical(|ui| {
            let bytes = self.buf.bytes();
            let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} bits of fields in {} bytes:",
                        self.layout.len_bits(),
                        bytes.len()
                    ))
                    .color(tokens.colors.text_muted),
                );
                ve_basics::copyable_label(ui, RichText::new(hex.join(" ")).monospace())
                    .on_hover_text("The bytes as hex; select to copy");
            });
            let bits = match self.view {
                View::Strip => BitStrip::with(self.layout, self.buf.reborrow())
                    .id_salt(self.salt)
                    .style(self.style)
                    .grouping(self.grouping)
                    .show(ui),
                View::Register(word) => BitRegister::with(self.layout, self.buf.reborrow())
                    .id_salt(self.salt)
                    .style(self.style)
                    .word(word)
                    .show(ui),
            };
            Legend::new(self.layout).show(ui);
            let table = FieldTable::with(self.layout, self.buf.reborrow())
                .id_salt(self.salt)
                .style(self.style)
                .show(ui);
            BitsResponse {
                response: bits.response.union(table.response),
                hovered: bits.hovered.or(table.hovered),
                edit: bits.edit.or(table.edit),
            }
        })
        .inner
    }
}
