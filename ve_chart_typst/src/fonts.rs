//! The widths of the letters of a page's font, as the page measured them.

use std::collections::BTreeMap;
use std::fmt;

use ve_chart::{Measure, PlainFont};

/// The widths of letters, in parts of the font's size.
#[derive(Clone, Debug, Default)]
pub struct Letters(BTreeMap<char, f32>);

/// Why the widths cannot be used.
#[derive(Debug)]
pub enum LetterError {
    /// They are no JSON object of numbers by letter.
    Json(serde_json::Error),
    /// No letter is that wide.
    Width(char, f32),
}

impl fmt::Display for LetterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "{e}"),
            Self::Width(letter, width) => {
                write!(
                    f,
                    "{letter:?} cannot be {width} times as wide as the font is high"
                )
            }
        }
    }
}

impl std::error::Error for LetterError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(e) => Some(e),
            Self::Width(..) => None,
        }
    }
}

impl Letters {
    /// The widest that a letter can be.
    pub const WIDTH_MAX: f32 = 8.0;

    /// Reads `{"a": 0.5, "b": 0.52}`.
    pub fn read(json: &str) -> Result<Self, LetterError> {
        let widths: BTreeMap<char, f32> = serde_json::from_str(json).map_err(LetterError::Json)?;
        let is_wrong = |w: f32| !(0.0..=Self::WIDTH_MAX).contains(&w);
        match widths.iter().find(|(_, w)| is_wrong(**w)) {
            Some((letter, width)) => Err(LetterError::Width(*letter, *width)),
            None => Ok(Self(widths)),
        }
    }
}

impl Measure for Letters {
    fn width(&self, text: &str, size: f32) -> f32 {
        let width = |c: char| match self.0.get(&c) {
            Some(width) => width * size,
            None => PlainFont.width(c.encode_utf8(&mut [0; 4]), size),
        };
        text.chars().map(width).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_as_wide_as_its_letters_and_unknown_ones_are_guessed() {
        let letters = Letters::read(r#"{"a": 0.5, "−": 0.75}"#).unwrap();
        assert_eq!(letters.width("a−a", 10.0), 17.5);
        assert_eq!(letters.width("ab", 10.0), 5.0 + PlainFont.width("b", 10.0));
        for wrong in [r#"{"a": -1}"#, r#"{"a": 9}"#, r#"{"ab": 1}"#, "[]", "{"] {
            assert!(Letters::read(wrong).is_err(), "{wrong}");
        }
    }
}
