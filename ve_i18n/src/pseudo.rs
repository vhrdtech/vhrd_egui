//! The pseudo-language's transform: every Latin letter accented and every vowel doubled, about a third longer.
//! Text that bypasses the files stays plain, and layouts that clip a longer translation clip here too.

use std::borrow::Cow;

const SMALL: [char; 26] = [
    'ȧ', 'ƀ', 'ƈ', 'ḓ', 'ḗ', 'ƒ', 'ɠ', 'ħ', 'ī', 'ĵ', 'ķ', 'ŀ', 'ḿ', 'ƞ', 'ǿ', 'ƥ', 'ɋ', 'ř', 'ş',
    'ŧ', 'ŭ', 'ṽ', 'ẇ', 'ẋ', 'ẏ', 'ẑ',
];
const CAPS: [char; 26] = [
    'Ȧ', 'Ɓ', 'Ƈ', 'Ḓ', 'Ḗ', 'Ƒ', 'Ɠ', 'Ħ', 'Ī', 'Ĵ', 'Ķ', 'Ŀ', 'Ḿ', 'Ƞ', 'Ǿ', 'Ƥ', 'Ɋ', 'Ř', 'Ş',
    'Ŧ', 'Ŭ', 'Ṽ', 'Ẇ', 'Ẋ', 'Ẏ', 'Ẑ',
];

/// One text element of a message, transformed; placeables (`{ $n }`) are not text elements and stay as they are.
pub(crate) fn transform(text: &str) -> Cow<'_, str> {
    let mut out = String::with_capacity(text.len() * 2);
    for c in text.chars() {
        let (table, base) = match c {
            'a'..='z' => (&SMALL, b'a'),
            'A'..='Z' => (&CAPS, b'A'),
            _ => {
                out.push(c);
                continue;
            }
        };
        let accented = table[usize::from(c as u8 - base)];
        out.push(accented);
        if "aeiouAEIOU".contains(c) {
            out.push(accented);
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_accented_and_vowels_doubled() {
        assert_eq!(transform("Quit 3"), "Ɋŭŭīīŧ 3");
        assert_eq!(transform("—"), "—");
    }
}
