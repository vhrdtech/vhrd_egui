//! Characters that change how text is shown, or show nothing, made visible.

use std::borrow::Cow;
use std::fmt::Write as _;

/// `text` of one line with every control and invisible character made visible, line breaks and tabs too.
///
/// A control character becomes its picture (`␛`), any other one its number (`\u{202e}`): the ones that turn the
/// direction of text around, joiners, tags, spaces without a width, and the private use areas, where icon fonts have
/// their glyphs.
pub fn visible_line(text: &str) -> Cow<'_, str> {
    visible(text, |_| false)
}

/// `text` as [`visible_line`] gives it, with its line breaks and tabs kept.
pub fn visible_text(text: &str) -> Cow<'_, str> {
    visible(text, |c| matches!(c, '\n' | '\t'))
}

fn visible(text: &str, kept: impl Fn(char) -> bool) -> Cow<'_, str> {
    let hidden = |c: char| !kept(c) && (c.is_control() || invisible(c) || private(c));
    if !text.contains(hidden) {
        return Cow::Borrowed(text);
    }
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            _ if !hidden(c) => shown.push(c),
            '\0'..='\x1f' => {
                shown.push(
                    char::from_u32(0x2400 + u32::from(c)).unwrap_or(char::REPLACEMENT_CHARACTER),
                );
            }
            '\x7f' => shown.push('\u{2421}'),
            _ => write!(shown, "\\u{{{:x}}}", u32::from(c)).expect("a String takes every write"),
        }
    }
    Cow::Owned(shown)
}

/// Whether `c`, no control character, shows nothing or moves the text around it: Unicode's default ignorable code
/// points, and the format controls that show nothing by themselves. Spaces are not in it, they show as a gap.
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}'
        | '\u{13430}'..='\u{1343f}'
        | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{e0fff}')
}

/// Whether `c` is in a private use area: there a text from outside could draw the icons of the app that shows it.
fn private(c: char) -> bool {
    matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10ffff}')
}

#[cfg(test)]
mod tests {
    use super::{visible_line, visible_text};

    #[test]
    fn controls_and_invisible_characters_show() {
        assert_eq!(
            visible_line("a\x1b[31m\r\n\x7f"),
            "a\u{241b}[31m\u{240d}\u{240a}\u{2421}"
        );
        assert_eq!(
            visible_line("\u{85}\u{202e}cod\u{200b}"),
            "\\u{85}\\u{202e}cod\\u{200b}"
        );
        assert_eq!(visible_line("tag\u{e0041}"), "tag\\u{e0041}");
    }

    #[test]
    fn text_keeps_its_line_breaks_and_tabs() {
        assert_eq!(visible_text("a\tb\nc\x07"), "a\tb\nc\u{2407}");
        let plain = "Grüße, 測試, π\n";
        assert!(matches!(visible_text(plain), std::borrow::Cow::Borrowed(same) if same == plain));
    }
}
