//! The model under every view: which bits of a buffer each field holds, and how to read them as a value
//! (BITS-1). Pure data, no egui.

mod value;

#[cfg(test)]
mod tests;

use std::fmt;

pub(crate) use value::bits_text;
pub use value::{ParseError, Value, ValueError};

/// Most bytes a layout covers: a strip of more is unreadable and slow to lay out.
pub const LEN_BYTES_MAX: usize = 64 * 1024;
/// Most fields in one layout.
pub const FIELDS_MAX: usize = 4096;
/// Widest field read as a number.
pub const NUMBER_BITS_MAX: usize = 64;

/// How bits are counted in a buffer: which bit of a byte is a field's first.
///
/// Bit `k` of the buffer sits in byte `k / 8`. Views draw every byte with its most significant bit on the left,
/// so the binary matches the hex.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BitOrder {
    /// Bit 0 is bit 7 of byte 0, the most significant: ShrinkWrap, CAN DBC Motorola, most bit-packed formats.
    #[default]
    MsbFirst,
    /// Bit 0 is bit 0 of byte 0, the least significant: CAN DBC Intel, a little-endian register's bit numbers.
    LsbFirst,
}

impl BitOrder {
    /// The byte and the bit inside it (0 the least significant) that hold bit `bit` of a buffer.
    pub fn locate(self, bit: usize) -> (usize, u8) {
        let at = (bit % 8) as u8;
        match self {
            Self::MsbFirst => (bit / 8, 7 - at),
            Self::LsbFirst => (bit / 8, at),
        }
    }

    /// The buffer bit held by bit `pos` (0 the least significant) of byte `byte`; the inverse of [`Self::locate`].
    ///
    /// # Panics
    ///
    /// When `pos` is above 7.
    pub fn bit_at(self, byte: usize, pos: u8) -> usize {
        assert!(pos < 8, "a byte has bits 0 to 7, not {pos}");
        match self {
            Self::MsbFirst => byte * 8 + usize::from(7 - pos),
            Self::LsbFirst => byte * 8 + usize::from(pos),
        }
    }
}

/// A run of bits of a buffer, counted in [`BitOrder`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    /// First bit.
    pub start: usize,
    /// Number of bits.
    pub len: usize,
}

impl Span {
    /// `len` bits from bit `start`.
    pub fn new(start: usize, len: usize) -> Self {
        Self { start, len }
    }

    /// `count` whole bytes from byte `first`.
    pub fn bytes(first: usize, count: usize) -> Self {
        Self::new(first * 8, count * 8)
    }

    /// The bit after the last one.
    pub fn end(self) -> usize {
        self.start + self.len
    }
}

/// What a field's bits hold, for its colour and the legend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// Lengths, counts, sizes and presence headers.
    Header,
    /// Which variant of an enum, or the tag of a run.
    Tag,
    /// One-bit flags: a `bool`, `Some` / `None`, `Ok` / `Err`.
    Flag,
    /// A value itself.
    Value,
    /// Coded data: residuals, deltas, compressed bits.
    Coded,
    /// Bits skipped for alignment, or reserved bits of a register.
    Padding,
    /// Bytes nobody read: fields of a newer version, the rest of a frame.
    Skipped,
}

impl Kind {
    /// Every kind, in legend order.
    pub const ALL: [Self; 7] = [
        Self::Header,
        Self::Tag,
        Self::Flag,
        Self::Value,
        Self::Coded,
        Self::Padding,
        Self::Skipped,
    ];

    /// The name in the legend.
    pub fn name(self) -> &'static str {
        self.texts().0
    }

    /// What the kind holds, for the legend's tooltip.
    pub fn about(self) -> &'static str {
        self.texts().1
    }

    fn texts(self) -> (&'static str, &'static str) {
        match self {
            Self::Header => ("header", "Lengths, counts, sizes and presence headers"),
            Self::Tag => ("tag", "Which variant of an enum, or the tag of a run"),
            Self::Flag => ("flag", "One-bit flags: a bool, Some or None, Ok or Err"),
            Self::Value => ("value", "The values themselves"),
            Self::Coded => ("coded", "Coded data: residuals, deltas, compressed bits"),
            Self::Padding => (
                "padding",
                "Bits skipped to align the next value, or reserved bits",
            ),
            Self::Skipped => (
                "skipped",
                "Bytes that were not read: fields of a newer version, the rest of a frame",
            ),
        }
    }
}

/// The order of a field's bits as a number when they span more than one byte.
///
/// A field's bits split into chunks at byte boundaries, in the order of its spans. Inside a chunk the byte's own
/// bit weights hold. `Little` makes the first chunk the least significant, `Big` the most significant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Endian {
    /// The first byte is the least significant (ShrinkWrap's integers, CAN Intel, most MCUs).
    #[default]
    Little,
    /// The first byte is the most significant (network order, CAN Motorola).
    Big,
}

/// How a field's bits read as a value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Interp {
    /// An unsigned integer.
    #[default]
    Unsigned,
    /// A two's complement integer of the field's width.
    Signed,
    /// False when every bit is 0.
    Bool,
    /// Named values; a number not in the list still reads, as a number.
    Enum(Vec<(u64, String)>),
    /// Bits that are no number (a string, a blob): shown as the field's text, else as hex.
    Bits,
}

impl Interp {
    /// Read as a number, so the field must be at most [`NUMBER_BITS_MAX`] wide.
    pub fn is_number(&self) -> bool {
        !matches!(self, Self::Bits)
    }
}

/// Whether a view may change a field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Access {
    /// Its bits flip on a click and its value can be typed.
    #[default]
    ReadWrite,
    /// Shown, never changed; the reason is its tooltip.
    ReadOnly(String),
}

/// One field of a layout: a name, what it holds, and where its bits are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name, as the table shows it.
    pub name: String,
    /// What it holds.
    pub kind: Kind,
    /// Where its bits are, in its own bit order (its first span holds its first bits).
    pub spans: Vec<Span>,
    /// The order of its bytes as a number.
    pub endian: Endian,
    /// How it reads.
    pub interp: Interp,
    /// Nesting: 0 for a top-level field, its parts 1, and so on; the table indents by it.
    pub depth: usize,
    /// Its type, as the table's last column shows it: `u8`, `Option<Humidity>`.
    pub ty: String,
    /// Its value as text, shown in place of the number: `"roof"` for a string, `48 %` with a unit.
    pub text: Option<String>,
    /// A note beside it: the enum's variant, an error the decode stopped at.
    pub note: Option<String>,
    /// Whether a view may change it.
    pub access: Access,
}

impl Field {
    /// A field of `kind` on the bits of `span`, an unsigned little-endian number, read-write.
    pub fn new(name: impl Into<String>, kind: Kind, span: Span) -> Self {
        Self {
            name: name.into(),
            kind,
            spans: vec![span],
            endian: Endian::default(),
            interp: Interp::default(),
            depth: 0,
            ty: String::new(),
            text: None,
            note: None,
            access: Access::default(),
        }
    }

    /// One more run of its bits, after those it has.
    pub fn span(mut self, span: Span) -> Self {
        self.spans.push(span);
        self
    }

    /// The order of its bytes as a number.
    pub fn endian(mut self, endian: Endian) -> Self {
        self.endian = endian;
        self
    }

    /// How it reads.
    pub fn interp(mut self, interp: Interp) -> Self {
        self.interp = interp;
        self
    }

    /// Named values, as `Interp::Enum`.
    pub fn names<S: Into<String>>(self, names: impl IntoIterator<Item = (u64, S)>) -> Self {
        self.interp(Interp::Enum(
            names.into_iter().map(|(v, n)| (v, n.into())).collect(),
        ))
    }

    /// Its nesting.
    pub fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// Its type name.
    pub fn ty(mut self, ty: impl Into<String>) -> Self {
        self.ty = ty.into();
        self
    }

    /// Its value as text, shown in place of the number.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// A note beside it.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Never changed by a view; `why` is the tooltip of its disabled controls.
    pub fn read_only(mut self, why: impl Into<String>) -> Self {
        self.access = Access::ReadOnly(why.into());
        self
    }

    /// Its number of bits.
    pub fn width(&self) -> usize {
        self.spans.iter().map(|s| s.len).sum()
    }

    /// Its first bit.
    pub fn first_bit(&self) -> usize {
        self.spans.first().map_or(0, |s| s.start)
    }

    /// Why a view may not change it, or `None`.
    pub fn read_only_reason(&self) -> Option<&str> {
        match &self.access {
            Access::ReadWrite => None,
            Access::ReadOnly(why) => Some(why),
        }
    }
}

/// Why a layout was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// It covers more bytes than [`LEN_BYTES_MAX`].
    TooLong { len_bytes: usize },
    /// It has more fields than [`FIELDS_MAX`].
    TooManyFields { count: usize },
    /// A field without bits, or with an empty span.
    Empty { field: String },
    /// Two fields claim the same bit.
    Overlap {
        bit: usize,
        first: String,
        second: String,
    },
    /// A field read as a number is wider than [`NUMBER_BITS_MAX`].
    TooWide { field: String, width: usize },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { len_bytes } => write!(
                f,
                "the layout covers {len_bytes} bytes, at most {LEN_BYTES_MAX} are shown"
            ),
            Self::TooManyFields { count } => {
                write!(f, "the layout has {count} fields, at most {FIELDS_MAX}")
            }
            Self::Empty { field } => write!(f, "field `{field}` has an empty span"),
            Self::Overlap { bit, first, second } => {
                write!(f, "bit {bit} is in both `{first}` and `{second}`")
            }
            Self::TooWide { field, width } => write!(
                f,
                "field `{field}` is {width} bits wide, a number is at most {NUMBER_BITS_MAX}; use Interp::Bits"
            ),
        }
    }
}

impl std::error::Error for LayoutError {}

/// A checked set of fields over a buffer: no two share a bit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    order: BitOrder,
    fields: Vec<Field>,
    /// The field of each bit, up to the last bit any field holds.
    owner: Vec<Option<u32>>,
}

impl Layout {
    /// Checks `fields` and indexes their bits.
    ///
    /// # Errors
    ///
    /// When the layout is too long or has too many fields, a span is empty, two fields share a bit, or a field
    /// read as a number is wider than [`NUMBER_BITS_MAX`].
    pub fn new(order: BitOrder, fields: Vec<Field>) -> Result<Self, LayoutError> {
        if fields.len() > FIELDS_MAX {
            return Err(LayoutError::TooManyFields {
                count: fields.len(),
            });
        }
        let mut len_bits = 0;
        for f in &fields {
            if f.spans.is_empty() || f.spans.iter().any(|s| s.len == 0) {
                return Err(LayoutError::Empty {
                    field: f.name.clone(),
                });
            }
            if f.interp.is_number() && f.width() > NUMBER_BITS_MAX {
                return Err(LayoutError::TooWide {
                    field: f.name.clone(),
                    width: f.width(),
                });
            }
            for s in &f.spans {
                len_bits = len_bits.max(s.start.saturating_add(s.len));
            }
        }
        let len_bytes = len_bits.div_ceil(8);
        if len_bytes > LEN_BYTES_MAX {
            return Err(LayoutError::TooLong { len_bytes });
        }
        let mut owner = vec![None; len_bits];
        for (i, f) in fields.iter().enumerate() {
            let index = u32::try_from(i).expect("FIELDS_MAX fits in u32");
            for s in &f.spans {
                for (bit, slot) in owner[s.start..s.end()].iter_mut().enumerate() {
                    if let Some(other) = *slot {
                        return Err(LayoutError::Overlap {
                            bit: s.start + bit,
                            first: fields[other as usize].name.clone(),
                            second: f.name.clone(),
                        });
                    }
                    *slot = Some(index);
                }
            }
        }
        Ok(Self {
            order,
            fields,
            owner,
        })
    }

    /// How bits are counted.
    pub fn order(&self) -> BitOrder {
        self.order
    }

    /// The fields, in the order given.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Bits up to the last one a field holds.
    pub fn len_bits(&self) -> usize {
        self.owner.len()
    }

    /// Bytes the fields reach into.
    pub fn len_bytes(&self) -> usize {
        self.owner.len().div_ceil(8)
    }

    /// The field holding bit `bit`, if any.
    pub fn owner(&self, bit: usize) -> Option<usize> {
        self.owner.get(bit).copied().flatten().map(|i| i as usize)
    }

    /// Whether bit `bit` is the first of a span of its field: where the views draw the field's start bar.
    pub fn starts(&self, bit: usize) -> bool {
        self.owner(bit)
            .is_some_and(|f| self.fields[f].spans.iter().any(|s| s.start == bit))
    }

    /// The kinds the fields use, in legend order.
    pub fn kinds(&self) -> Vec<Kind> {
        Kind::ALL
            .into_iter()
            .filter(|k| self.fields.iter().any(|f| f.kind == *k))
            .collect()
    }
}
