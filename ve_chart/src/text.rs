//! What the core must know of fonts, and the few words it writes itself.

/// How wide a text is. The painter measures with its own fonts; [`PlainFont`] knows none.
pub trait Measure {
    /// The width of `text` in points at a font `size`.
    fn width(&self, text: &str, size: f32) -> f32;
}

/// The widths of a common sans-serif face, for a picture that names its font but does not hold it (SVG, a plugin).
/// They are close to IBM Plex Sans, Helvetica and Arial, and a little too wide rather than too narrow.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlainFont;

impl Measure for PlainFont {
    fn width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(em).sum::<f32>() * size
    }
}

/// The width of a character in ems.
fn em(c: char) -> f32 {
    match c {
        'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '|' | '\'' | '!' | ' ' | '·' => 0.29,
        '\u{2009}' => 0.2,
        'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '/' | '-' | '°' => 0.38,
        '⁰' | '¹' | '²' | '³' | '⁴' | '⁵' | '⁶' | '⁷' | '⁸' | '⁹' | '⁻' => 0.4,
        'm' | 'w' | 'M' | 'W' | '%' | '@' | '…' => 0.9,
        'A'..='Z' => 0.68,
        '0'..='9' | '\u{2007}' | '−' | '+' | '~' | '=' => 0.6,
        c if c.is_ascii() => 0.56,
        c if u32::from(c) >= 0x2E80 => 1.0,
        _ => 0.62,
    }
}

/// The words of a chart that are its own and not its data's, for a caller that translates them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// The short names of the months.
    pub months: [String; 12],
    /// What a time axis counts, over days: `days`.
    pub days: String,
    /// Hours and minutes: `h:min`.
    pub hours_minutes: String,
    /// Hours, minutes and seconds: `h:min:s`.
    pub hours_minutes_seconds: String,
    /// Minutes and seconds: `min:s`.
    pub minutes_seconds: String,
}

impl Default for Words {
    fn default() -> Self {
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        Self {
            months: months.map(str::to_owned),
            days: "days".to_owned(),
            hours_minutes: "h:min".to_owned(),
            hours_minutes_seconds: "h:min:s".to_owned(),
            minutes_seconds: "min:s".to_owned(),
        }
    }
}
