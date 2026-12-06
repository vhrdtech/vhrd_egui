//! Reading and writing a field's bits as a number, and the text a person types for one.

use std::fmt;

use super::{Field, Interp, Layout, NUMBER_BITS_MAX};
use crate::layout::Endian;

/// A field read from a buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// An unsigned number.
    Unsigned(u64),
    /// A signed number.
    Signed(i64),
    /// A flag.
    Bool(bool),
    /// A named value, `name` `None` when the number is not in the list.
    Enum { raw: u64, name: Option<String> },
    /// Bits that are no number, `width` of them.
    Bits { raw: u64, width: usize },
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsigned(v) => write!(f, "{v}"),
            Self::Signed(v) => write!(f, "{v}"),
            Self::Bool(v) => write!(f, "{v}"),
            Self::Enum {
                raw,
                name: Some(name),
            } => write!(f, "{name} ({raw})"),
            Self::Enum { raw, name: None } => write!(f, "{raw} (not a listed value)"),
            Self::Bits { raw, width } => f.write_str(&bits_text(*raw, *width)),
        }
    }
}

/// `raw` as `0b` bits up to 8 wide, else as `0x` hex digits for `width` bits.
pub(crate) fn bits_text(raw: u64, width: usize) -> String {
    if width <= 8 {
        format!("0b{raw:0width$b}")
    } else {
        format!("0x{raw:0digits$X}", digits = width.div_ceil(4))
    }
}

/// Why a field could not be read from or written to a buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueError {
    /// The buffer ends before byte `byte`, which the field needs.
    Missing { byte: usize, len: usize },
    /// The field is wider than a number.
    TooWide { width: usize },
    /// `raw` has bits above the field's width.
    TooBig { raw: u64, width: usize },
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { byte, len } => write!(
                f,
                "missing: the field needs byte {byte}, the buffer has {len} bytes"
            ),
            Self::TooWide { width } => write!(f, "{width} bits are no number"),
            Self::TooBig { raw, width } => write!(f, "{raw} does not fit in {width} bits"),
        }
    }
}

impl std::error::Error for ValueError {}

/// Why typed text is no value of a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Nothing was typed.
    Empty,
    /// Not a number, a flag or a name of the field.
    NotUnderstood { input: String, expected: String },
    /// A number outside what the field holds.
    OutOfRange { input: String, range: String },
    /// The field takes no typed value (its bits are no number).
    NotANumber,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("type a value"),
            Self::NotUnderstood { input, expected } => {
                write!(f, "\"{input}\" is not {expected}")
            }
            Self::OutOfRange { input, range } => write!(f, "{input} is outside {range}"),
            Self::NotANumber => f.write_str("these bits are no number; flip them one by one"),
        }
    }
}

impl std::error::Error for ParseError {}

/// One byte's share of a field: `len` bits from bit `lo` (0 the least significant) of byte `byte`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chunk {
    byte: usize,
    lo: u8,
    len: u8,
}

impl Chunk {
    fn mask(self) -> u8 {
        (((1_u16 << self.len) - 1) as u8) << self.lo
    }
}

impl Layout {
    /// The field's bits split at byte boundaries, in field order.
    fn chunks(&self, field: &Field) -> Vec<Chunk> {
        let mut out = Vec::new();
        for span in &field.spans {
            let mut bit = span.start;
            while bit < span.end() {
                let in_byte = bit % 8;
                let len = (8 - in_byte).min(span.end() - bit);
                let (byte, _) = self.order.locate(bit);
                let lo = match self.order {
                    super::BitOrder::MsbFirst => 8 - in_byte - len,
                    super::BitOrder::LsbFirst => in_byte,
                };
                out.push(Chunk {
                    byte,
                    lo: lo as u8,
                    len: len as u8,
                });
                bit += len;
            }
        }
        out
    }

    /// Field `index`'s bits as an unsigned number.
    ///
    /// # Errors
    ///
    /// When `bytes` ends before the field does, or the field is wider than a number.
    ///
    /// # Panics
    ///
    /// When `index` is no field of the layout.
    pub fn raw(&self, index: usize, bytes: &[u8]) -> Result<u64, ValueError> {
        let field = &self.fields[index];
        let width = field.width();
        if width > NUMBER_BITS_MAX {
            return Err(ValueError::TooWide { width });
        }
        let mut acc = 0_u64;
        let mut shift = 0;
        for c in self.chunks(field) {
            let byte = *bytes.get(c.byte).ok_or(ValueError::Missing {
                byte: c.byte,
                len: bytes.len(),
            })?;
            let part = u64::from((byte & c.mask()) >> c.lo);
            match field.endian {
                Endian::Little => acc |= part << shift,
                Endian::Big => acc = (acc << c.len) | part,
            }
            shift += u32::from(c.len);
        }
        Ok(acc)
    }

    /// Writes `raw` into field `index`'s bits, leaving every other bit as it was.
    ///
    /// # Errors
    ///
    /// When `bytes` ends before the field does, the field is wider than a number, or `raw` does not fit in it.
    ///
    /// # Panics
    ///
    /// When `index` is no field of the layout.
    pub fn set_raw(&self, index: usize, bytes: &mut [u8], raw: u64) -> Result<(), ValueError> {
        let field = &self.fields[index];
        let width = field.width();
        if width > NUMBER_BITS_MAX {
            return Err(ValueError::TooWide { width });
        }
        if width < 64 && raw >> width != 0 {
            return Err(ValueError::TooBig { raw, width });
        }
        let chunks = self.chunks(field);
        if let Some(c) = chunks.iter().find(|c| c.byte >= bytes.len()) {
            return Err(ValueError::Missing {
                byte: c.byte,
                len: bytes.len(),
            });
        }
        let mut left = width as u32;
        let mut shift = 0_u32;
        for c in chunks {
            let part = match field.endian {
                Endian::Little => raw >> shift,
                Endian::Big => raw >> (left - u32::from(c.len)),
            };
            let part = (part & ((1_u64 << c.len) - 1)) as u8;
            bytes[c.byte] = (bytes[c.byte] & !c.mask()) | (part << c.lo);
            shift += u32::from(c.len);
            left -= u32::from(c.len);
        }
        Ok(())
    }

    /// Flips bit `bit` of `bytes`.
    ///
    /// # Errors
    ///
    /// When `bytes` ends before the bit.
    pub fn flip(&self, bit: usize, bytes: &mut [u8]) -> Result<(), ValueError> {
        let (byte, pos) = self.order.locate(bit);
        let len = bytes.len();
        let b = bytes
            .get_mut(byte)
            .ok_or(ValueError::Missing { byte, len })?;
        *b ^= 1 << pos;
        Ok(())
    }

    /// Bit `bit` of `bytes`, `None` past the end.
    pub fn bit(&self, bit: usize, bytes: &[u8]) -> Option<bool> {
        let (byte, pos) = self.order.locate(bit);
        bytes.get(byte).map(|b| b & (1 << pos) != 0)
    }

    /// Field `index` read as its [`Interp`] says.
    ///
    /// # Errors
    ///
    /// As [`Self::raw`].
    ///
    /// # Panics
    ///
    /// When `index` is no field of the layout.
    pub fn value(&self, index: usize, bytes: &[u8]) -> Result<Value, ValueError> {
        let field = &self.fields[index];
        let raw = self.raw(index, bytes)?;
        let width = field.width();
        Ok(match &field.interp {
            Interp::Unsigned => Value::Unsigned(raw),
            Interp::Signed => Value::Signed(sign_extend(raw, width)),
            Interp::Bool => Value::Bool(raw != 0),
            Interp::Enum(names) => Value::Enum {
                raw,
                name: names
                    .iter()
                    .find(|(v, _)| *v == raw)
                    .map(|(_, n)| n.clone()),
            },
            Interp::Bits => Value::Bits { raw, width },
        })
    }

    /// What a view shows for field `index`: its text, else its value, else why it can't be read.
    ///
    /// # Panics
    ///
    /// When `index` is no field of the layout.
    pub fn display(&self, index: usize, bytes: &[u8]) -> String {
        let field = &self.fields[index];
        if let Some(text) = &field.text {
            return text.clone();
        }
        match self.value(index, bytes) {
            Ok(v) => v.to_string(),
            Err(ValueError::TooWide { width }) => format!("{width} bits"),
            Err(e) => e.to_string(),
        }
    }

    /// The text an edit of field `index` starts from: the number as it would be typed.
    ///
    /// # Errors
    ///
    /// As [`Self::raw`].
    ///
    /// # Panics
    ///
    /// When `index` is no field of the layout.
    pub fn edit_text(&self, index: usize, bytes: &[u8]) -> Result<String, ValueError> {
        Ok(match self.value(index, bytes)? {
            Value::Enum {
                name: Some(name), ..
            } => name,
            Value::Enum { raw, name: None } => raw.to_string(),
            v => v.to_string(),
        })
    }

    /// The raw bits of field `index` for typed text: a number (decimal, `0x`, `0b`, `0o`, `_` between digits),
    /// `true` / `false` for a flag, a name of an enum.
    ///
    /// # Errors
    ///
    /// When the text is empty, no value of the field, or outside its range.
    ///
    /// # Panics
    ///
    /// When `index` is no field of the layout.
    pub fn parse(&self, index: usize, input: &str) -> Result<u64, ParseError> {
        let field = &self.fields[index];
        let input = input.trim();
        if input.is_empty() {
            return Err(ParseError::Empty);
        }
        let width = field.width();
        if width > NUMBER_BITS_MAX {
            return Err(ParseError::NotANumber);
        }
        let max = if width == 64 {
            u64::MAX
        } else {
            (1 << width) - 1
        };
        match &field.interp {
            Interp::Bool => match input.to_ascii_lowercase().as_str() {
                "true" | "1" => Ok(1),
                "false" | "0" => Ok(0),
                _ => Err(ParseError::NotUnderstood {
                    input: input.to_owned(),
                    expected: "true or false".to_owned(),
                }),
            },
            Interp::Enum(names) => {
                if let Some((v, _)) = names.iter().find(|(_, n)| n.eq_ignore_ascii_case(input)) {
                    return Ok(*v);
                }
                let listed: Vec<&str> = names.iter().map(|(_, n)| n.as_str()).collect();
                unsigned(
                    input,
                    max,
                    &format!("one of {} or a number", listed.join(", ")),
                )
            }
            Interp::Signed => signed(input, width),
            Interp::Unsigned | Interp::Bits => unsigned(input, max, "a number"),
        }
    }
}

/// `raw` of `width` bits as two's complement.
fn sign_extend(raw: u64, width: usize) -> i64 {
    if width == 0 || width >= 64 {
        return raw as i64;
    }
    let shift = 64 - width;
    ((raw << shift) as i64) >> shift
}

/// A number as typed: an optional `-`, then decimal, `0x`, `0b` or `0o` digits with `_` between them.
fn number(input: &str) -> Option<i128> {
    let (negative, digits) = match input.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, input),
    };
    let lower = digits.to_ascii_lowercase();
    let (radix, body) = if let Some(b) = lower.strip_prefix("0x") {
        (16, b)
    } else if let Some(b) = lower.strip_prefix("0b") {
        (2, b)
    } else if let Some(b) = lower.strip_prefix("0o") {
        (8, b)
    } else {
        (10, lower.as_str())
    };
    let body: String = body.chars().filter(|c| *c != '_').collect();
    if body.is_empty() {
        return None;
    }
    let magnitude = u64::from_str_radix(&body, radix).ok()?;
    Some(if negative {
        -i128::from(magnitude)
    } else {
        i128::from(magnitude)
    })
}

fn unsigned(input: &str, max: u64, expected: &str) -> Result<u64, ParseError> {
    let n = number(input).ok_or_else(|| ParseError::NotUnderstood {
        input: input.to_owned(),
        expected: expected.to_owned(),
    })?;
    u64::try_from(n)
        .ok()
        .filter(|v| *v <= max)
        .ok_or_else(|| ParseError::OutOfRange {
            input: input.to_owned(),
            range: format!("0 to {max}"),
        })
}

/// A signed number for `width` bits, as its two's complement; a `0x` or `0b` number is taken as the raw bits.
fn signed(input: &str, width: usize) -> Result<u64, ParseError> {
    let n = number(input).ok_or_else(|| ParseError::NotUnderstood {
        input: input.to_owned(),
        expected: "a number".to_owned(),
    })?;
    let raw_bits = {
        let unsigned_part = input.trim_start_matches('-').to_ascii_lowercase();
        unsigned_part.starts_with("0x") || unsigned_part.starts_with("0b")
    };
    let mask = if width == 64 {
        u64::MAX
    } else {
        (1 << width) - 1
    };
    if raw_bits && n >= 0 {
        let raw = u64::try_from(n).expect("a number that is not negative came from a u64");
        return if raw <= mask {
            Ok(raw)
        } else {
            Err(ParseError::OutOfRange {
                input: input.to_owned(),
                range: format!("{width} bits"),
            })
        };
    }
    let min = -(1_i128 << (width - 1));
    let max = (1_i128 << (width - 1)) - 1;
    if n < min || n > max {
        return Err(ParseError::OutOfRange {
            input: input.to_owned(),
            range: format!("{min} to {max}"),
        });
    }
    Ok((n as u64) & mask)
}
