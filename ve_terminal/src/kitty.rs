//! Keys in the kitty keyboard protocol, which a program turns on by itself (TERM-3).
//!
//! The protocol: <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>. egui tells neither the keypad nor Caps Lock and
//! Num Lock, so a key of the keypad is reported as its twin and the two locks never are.

use alacritty_terminal::term::TermMode;
use egui::Key;

use crate::keys::{self, ALT, CTRL, Named, PressKind, SHIFT, SUPER, Stroke};
use crate::snapshot::Modes;

/// The code of F13; the other function keys follow it.
const F13: u32 = 57376;
const MORE_FUNCTION_KEYS: [Key; 23] = [
    Key::F13,
    Key::F14,
    Key::F15,
    Key::F16,
    Key::F17,
    Key::F18,
    Key::F19,
    Key::F20,
    Key::F21,
    Key::F22,
    Key::F23,
    Key::F24,
    Key::F25,
    Key::F26,
    Key::F27,
    Key::F28,
    Key::F29,
    Key::F30,
    Key::F31,
    Key::F32,
    Key::F33,
    Key::F34,
    Key::F35,
];

/// The modifier keys: code, and the bit each sets.
const MODIFIER_KEYS: [(Key, u32, u8); 8] = [
    (Key::ShiftLeft, 57441, SHIFT),
    (Key::ControlLeft, 57442, CTRL),
    (Key::AltLeft, 57443, ALT),
    (Key::SuperLeft, 57444, SUPER),
    (Key::ShiftRight, 57447, SHIFT),
    (Key::ControlRight, 57448, CTRL),
    (Key::AltRight, 57449, ALT),
    (Key::SuperRight, 57450, SUPER),
];

/// Whether the program asked for any part of the protocol.
pub(crate) fn is_on(modes: Modes) -> bool {
    modes.0.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
}

/// Whether `key` types text: it is neither a function key nor a modifier.
pub(crate) fn is_textual(key: Key) -> bool {
    keys::named(key).is_none() && function_code(key).is_none() && modifier_key(key).is_none()
}

/// The bytes of `stroke` for the parts of the protocol the program asked for.
pub(crate) fn bytes(stroke: &Stroke<'_>, modes: Modes) -> Option<Vec<u8>> {
    let has = |flag| modes.0.contains(flag);
    let has_kinds = has(TermMode::REPORT_EVENT_TYPES);
    if stroke.kind == PressKind::Up && !has_kinds {
        return None;
    }
    if !has(TermMode::REPORT_ALL_KEYS_AS_ESC) {
        if stroke.key.and_then(modifier_key).is_some() {
            return None;
        }
        let is_up = stroke.kind == PressKind::Up;
        if is_plain(stroke) {
            return if is_up {
                None
            } else {
                keys::legacy(stroke, modes)
            };
        }
        let is_press = stroke.kind == PressKind::Down || !has_kinds;
        if is_press
            && !has(TermMode::DISAMBIGUATE_ESC_CODES)
            && let Some(bytes) = keys::legacy(stroke, modes)
        {
            return Some(bytes);
        }
    }
    sequence(stroke, modes)
}

/// `text` that comes without a key, as an input method commits it: embedded when the program asked for text in its
/// sequences, else as it is.
pub(crate) fn text(text: &str, modes: Modes) -> Vec<u8> {
    let embedded = TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_ASSOCIATED_TEXT;
    let is_embedded = modes.0.contains(embedded) && !text.is_empty();
    if !is_embedded || text.contains(char::is_control) {
        return text.as_bytes().to_vec();
    }
    format!("\x1b[0;;{}u", code_points(text)).into_bytes()
}

/// The character of `stroke` without Shift: the code the protocol names a key by.
pub(crate) fn unshifted(stroke: &Stroke<'_>) -> Option<char> {
    if stroke.known.is_some() {
        return stroke.known;
    }
    let symbol = stroke.symbol()?;
    if symbol.is_alphabetic() || !stroke.modifiers.shift {
        return Some(one_char(symbol.to_lowercase()).unwrap_or(symbol));
    }
    // Which key types a symbol with Shift is known only by its place on a US keyboard.
    stroke.physical.and_then(keys::symbol).or(Some(symbol))
}

/// Whether the key keeps its old bytes until the program asks for all keys as sequences: one that types text, and
/// Enter, Tab and Backspace alone, so that a person can still type `reset` after a crash. Text also repeats as text,
/// but its release has no old bytes and is a sequence; that of the three keys is not told.
fn is_plain(stroke: &Stroke<'_>) -> bool {
    let bits = keys::modifier_bits(stroke.modifiers);
    match stroke.key {
        Some(Key::Enter | Key::Tab | Key::Backspace) => bits == 0 || stroke.kind == PressKind::Up,
        Some(key) if !is_textual(key) => false,
        _ => bits & !SHIFT == 0 && stroke.kind != PressKind::Up,
    }
}

/// `CSI code:shifted:base ; modifiers:kind ; text u`, or the same with a function key's own end. Parts at their
/// default are left out.
fn sequence(stroke: &Stroke<'_>, modes: Modes) -> Option<Vec<u8>> {
    let has = |flag| modes.0.contains(flag);
    let (code, end) = code(stroke, has(TermMode::REPORT_ALTERNATE_KEYS))?;
    let has_kinds = has(TermMode::REPORT_EVENT_TYPES);
    let kind = match stroke.kind {
        PressKind::Repeat if has_kinds => ":2",
        PressKind::Up if has_kinds => ":3",
        _ => "",
    };
    let bits = held_bits(stroke);
    let has_modifiers = bits != 0 || !kind.is_empty();
    let modifiers = if has_modifiers {
        format!("{}{kind}", bits + 1)
    } else {
        String::new()
    };
    let text = if has(TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_ASSOCIATED_TEXT) {
        code_points(associated_text(stroke))
    } else {
        String::new()
    };
    let rest = match (has_modifiers, text.is_empty()) {
        (false, true) => String::new(),
        (true, true) => format!(";{modifiers}"),
        (_, false) => format!(";{modifiers};{text}"),
    };
    // the 1 before a letter says nothing when it stands alone
    let is_bare = rest.is_empty() && end.is_ascii_uppercase();
    let code = if is_bare { "" } else { &code };
    Some(format!("\x1b[{code}{rest}{end}").into_bytes())
}

/// The first parameter of the sequence and its last character.
fn code(stroke: &Stroke<'_>, has_alternates: bool) -> Option<(String, char)> {
    if let Some(key) = stroke.key {
        let private = function_code(key).or_else(|| modifier_key(key).map(|(code, _)| code));
        if let Some(code) = private {
            return Some((code.to_string(), 'u'));
        }
        match keys::named(key) {
            // `CSI R` is the answer to a question for the cursor's place
            Some(Named::Function('R')) => return Some(("13".to_owned(), '~')),
            Some(Named::Cursor(end) | Named::Function(end)) => return Some(("1".to_owned(), end)),
            Some(Named::Tilde(number)) => return Some((number.to_string(), '~')),
            Some(Named::Control(code)) => return Some((code.to_string(), 'u')),
            None => {}
        }
    }
    let main = unshifted(stroke)?;
    let mut code = u32::from(main).to_string();
    if has_alternates {
        code.push_str(&alternates(stroke, main));
    }
    Some((code, 'u'))
}

/// The shifted key and the key at the same place of a US keyboard, where they differ from `main`.
fn alternates(stroke: &Stroke<'_>, main: char) -> String {
    let shifted = stroke.symbol().filter(|_| stroke.modifiers.shift);
    let shifted = shifted.map(|symbol| one_char(symbol.to_uppercase()).unwrap_or(symbol));
    let base = stroke.physical.and_then(keys::symbol);
    let part = |code: Option<char>| {
        let code = code.filter(|code| *code != main);
        code.map(|code| format!(":{}", u32::from(code)))
    };
    match (part(shifted), part(base)) {
        (shifted, None) => shifted.unwrap_or_default(),
        (None, Some(base)) => format!(":{base}"),
        (Some(shifted), Some(base)) => shifted + &base,
    }
}

/// The modifiers held, a modifier key that goes down among them.
fn held_bits(stroke: &Stroke<'_>) -> u8 {
    let own = stroke.key.and_then(modifier_key).map(|(_, bit)| bit);
    let own = own.filter(|_| stroke.kind != PressKind::Up);
    keys::modifier_bits(stroke.modifiers) | own.unwrap_or_default()
}

/// The text a sequence carries: none for a release and for a shortcut.
fn associated_text<'a>(stroke: &Stroke<'a>) -> &'a str {
    let is_shortcut = keys::modifier_bits(stroke.modifiers) & !SHIFT != 0;
    if is_shortcut || stroke.kind == PressKind::Up || stroke.text.contains(char::is_control) {
        ""
    } else {
        stroke.text
    }
}

/// `text` as decimal code points between colons.
fn code_points(text: &str) -> String {
    let codes: Vec<String> = text.chars().map(|c| u32::from(c).to_string()).collect();
    codes.join(":")
}

/// The code of F13 to F35.
fn function_code(key: Key) -> Option<u32> {
    let found = (F13..)
        .zip(MORE_FUNCTION_KEYS)
        .find(|(_, function)| *function == key);
    found.map(|(code, _)| code)
}

/// Whether `key` is Shift, Ctrl, Alt or Super itself.
pub(crate) fn is_modifier(key: Key) -> bool {
    modifier_key(key).is_some()
}

/// The code and the bit of a modifier key.
fn modifier_key(key: Key) -> Option<(u32, u8)> {
    let found = MODIFIER_KEYS.iter().find(|(modifier, ..)| *modifier == key);
    found.map(|(_, code, bit)| (*code, *bit))
}

/// The only character of `chars`; `None` for more, such as the capital of `ß`.
fn one_char(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use egui::Modifiers;

    use super::*;
    use crate::keys::Press;
    use PressKind::{Down, Repeat, Up};

    const NONE: Modifiers = Modifiers::NONE;
    const SHIFT: Modifiers = Modifiers::SHIFT;
    const ALT: Modifiers = Modifiers::ALT;
    const CTRL: Modifiers = Modifiers::CTRL;

    const DISAMBIGUATE: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;
    const KINDS: TermMode = TermMode::REPORT_EVENT_TYPES;
    const ALTERNATES: TermMode = TermMode::REPORT_ALTERNATE_KEYS;
    const ALL: TermMode = TermMode::REPORT_ALL_KEYS_AS_ESC;
    const TEXT: TermMode = TermMode::REPORT_ASSOCIATED_TEXT;

    /// A key, its modifiers, what it does, its text, and the bytes; empty for none.
    type Case<'a> = (Key, Modifiers, PressKind, &'a str, &'a str);

    fn stroke(key: Key, modifiers: Modifiers, kind: PressKind, text: &str) -> Stroke<'_> {
        Stroke {
            text,
            ..Stroke::from(Press {
                key,
                modifiers,
                kind,
            })
        }
    }

    fn sent(stroke: &Stroke<'_>, flags: TermMode) -> String {
        let bytes = stroke.bytes(Modes(flags)).unwrap_or_default();
        String::from_utf8(bytes).expect("sequences and text are UTF-8")
    }

    fn check(flags: TermMode, cases: &[Case<'_>]) {
        for (key, modifiers, kind, text, expected) in cases {
            let bytes = sent(&stroke(*key, *modifiers, *kind, text), flags);
            assert_eq!(bytes, *expected, "{key:?} {modifiers:?} {kind:?}");
        }
    }

    #[test]
    fn flag_1_tells_keys_apart_and_leaves_text() {
        check(
            DISAMBIGUATE,
            &[
                (Key::Escape, NONE, Down, "", "\x1b[27u"),
                (Key::Enter, NONE, Down, "", "\r"),
                (Key::Tab, NONE, Down, "", "\t"),
                (Key::Backspace, NONE, Down, "", "\x7f"),
                (Key::Enter, SHIFT, Down, "", "\x1b[13;2u"),
                (Key::Tab, SHIFT, Down, "", "\x1b[9;2u"),
                (Key::Backspace, CTRL, Down, "", "\x1b[127;5u"),
                (Key::A, NONE, Down, "a", "a"),
                (Key::A, SHIFT, Down, "A", "A"),
                (Key::A, NONE, Repeat, "a", "a"),
                (Key::A, NONE, Up, "", ""),
                (Key::C, CTRL, Down, "", "\x1b[99;5u"),
                (Key::C, CTRL, Repeat, "", "\x1b[99;5u"),
                (Key::A, CTRL | SHIFT, Down, "", "\x1b[97;6u"),
                (Key::A, ALT, Down, "a", "\x1b[97;3u"),
                (Key::OpenBracket, ALT, Down, "[", "\x1b[91;3u"),
                (Key::Space, CTRL, Down, "", "\x1b[32;5u"),
                (Key::ArrowUp, NONE, Down, "", "\x1b[A"),
                (Key::ArrowUp, CTRL, Down, "", "\x1b[1;5A"),
                (Key::Home, NONE, Down, "", "\x1b[H"),
                (Key::PageUp, NONE, Down, "", "\x1b[5~"),
                (Key::F1, NONE, Down, "", "\x1b[P"),
                (Key::F3, NONE, Down, "", "\x1b[13~"),
                (Key::F3, SHIFT, Down, "", "\x1b[13;2~"),
                (Key::F5, ALT, Down, "", "\x1b[15;3~"),
                (Key::F13, NONE, Down, "", "\x1b[57376u"),
                (Key::F35, NONE, Down, "", "\x1b[57398u"),
                (Key::K, Modifiers::MAC_CMD, Down, "", "\x1b[107;9u"),
                (Key::ShiftLeft, SHIFT, Down, "", ""),
            ],
        );
        let up = stroke(Key::ArrowUp, NONE, Down, "");
        let modes = DISAMBIGUATE | TermMode::APP_CURSOR;
        assert_eq!(sent(&up, modes), "\x1b[A", "the cursor mode is off");
    }

    #[test]
    fn flag_2_tells_repeats_and_releases() {
        check(
            DISAMBIGUATE | KINDS,
            &[
                (Key::ArrowUp, NONE, Down, "", "\x1b[A"),
                (Key::ArrowUp, NONE, Repeat, "", "\x1b[1;1:2A"),
                (Key::ArrowUp, NONE, Up, "", "\x1b[1;1:3A"),
                (Key::ArrowUp, SHIFT, Up, "", "\x1b[1;2:3A"),
                (Key::Escape, NONE, Up, "", "\x1b[27;1:3u"),
                (Key::Delete, NONE, Up, "", "\x1b[3;1:3~"),
                (Key::C, CTRL, Repeat, "", "\x1b[99;5:2u"),
                (Key::C, CTRL, Up, "", "\x1b[99;5:3u"),
                (Key::Enter, NONE, Repeat, "", "\r"),
                (Key::Enter, NONE, Up, "", ""),
                (Key::Enter, SHIFT, Up, "", ""),
                (Key::A, NONE, Repeat, "a", "a"),
                (Key::A, NONE, Up, "", "\x1b[97;1:3u"),
                (Key::A, SHIFT, Up, "", "\x1b[97;2:3u"),
            ],
        );
        check(
            KINDS,
            &[
                (Key::A, NONE, Down, "a", "a"),
                (Key::A, NONE, Repeat, "a", "a"),
                (Key::A, NONE, Up, "", "\x1b[97;1:3u"),
                (Key::C, NONE, Up, "", "\x1b[99;1:3u"),
                (Key::Escape, NONE, Down, "", "\x1b"),
                (Key::C, CTRL, Down, "", "\x03"),
                (Key::C, CTRL, Up, "", "\x1b[99;5:3u"),
                (Key::ArrowUp, NONE, Repeat, "", "\x1b[1;1:2A"),
            ],
        );
    }

    #[test]
    fn flag_4_adds_the_shifted_key_and_the_place() {
        let on = |physical, key, modifiers| Stroke {
            physical: Some(physical),
            ..stroke(key, modifiers, Down, "")
        };
        let flags = DISAMBIGUATE | ALTERNATES;
        let rows = [
            (on(Key::A, Key::A, CTRL), "\x1b[97;5u"),
            (on(Key::A, Key::A, CTRL | SHIFT), "\x1b[97:65;6u"),
            (on(Key::Equals, Key::Plus, CTRL | SHIFT), "\x1b[61:43;6u"),
            (on(Key::Q, Key::A, CTRL), "\x1b[97::113;5u"),
            (on(Key::Q, Key::A, CTRL | SHIFT), "\x1b[97:65:113;6u"),
            (on(Key::Enter, Key::Enter, SHIFT), "\x1b[13;2u"),
        ];
        for (stroke, expected) in rows {
            assert_eq!(sent(&stroke, flags), expected, "{stroke:?}");
        }
        let alone = on(Key::A, Key::A, CTRL);
        assert_eq!(sent(&alone, ALTERNATES), "\x01", "it asks for no sequence");
    }

    #[test]
    fn a_letter_beside_the_us_keyboard_keeps_its_code_on_release() {
        let german = Stroke {
            physical: Some(Key::Semicolon),
            ..stroke(Key::Semicolon, SHIFT, Down, "Ö")
        };
        assert_eq!(sent(&german, ALL | ALTERNATES), "\x1b[246:214:59;2u");
        let up = Stroke {
            kind: Up,
            text: "",
            modifiers: NONE,
            known: unshifted(&german),
            ..german
        };
        assert_eq!(sent(&up, ALL | KINDS), "\x1b[246;1:3u");
    }

    #[test]
    fn flag_8_sends_every_key_as_a_sequence() {
        check(
            ALL,
            &[
                (Key::A, NONE, Down, "a", "\x1b[97u"),
                (Key::A, SHIFT, Down, "A", "\x1b[97;2u"),
                (Key::A, NONE, Up, "", ""),
                (Key::Space, NONE, Down, " ", "\x1b[32u"),
                (Key::Enter, NONE, Down, "", "\x1b[13u"),
                (Key::Tab, NONE, Down, "", "\x1b[9u"),
                (Key::Backspace, NONE, Down, "", "\x1b[127u"),
                (Key::Escape, NONE, Down, "", "\x1b[27u"),
                (Key::ArrowUp, NONE, Down, "", "\x1b[A"),
                (Key::ShiftLeft, NONE, Down, "", "\x1b[57441;2u"),
                (Key::ControlRight, CTRL, Down, "", "\x1b[57448;5u"),
            ],
        );
        check(
            ALL | KINDS,
            &[
                (Key::A, NONE, Repeat, "a", "\x1b[97;1:2u"),
                (Key::A, NONE, Up, "", "\x1b[97;1:3u"),
                (Key::Enter, NONE, Up, "", "\x1b[13;1:3u"),
                (Key::ShiftLeft, NONE, Up, "", "\x1b[57441;1:3u"),
            ],
        );
    }

    #[test]
    fn flag_16_carries_the_text() {
        check(
            ALL | TEXT,
            &[
                (Key::A, NONE, Down, "a", "\x1b[97;;97u"),
                (Key::A, SHIFT, Down, "A", "\x1b[97;2;65u"),
                (Key::A, CTRL, Down, "", "\x1b[97;5u"),
                (Key::A, ALT, Down, "a", "\x1b[97;3u"),
                (Key::Enter, NONE, Down, "", "\x1b[13u"),
            ],
        );
        let kinds = ALL | TEXT | KINDS;
        check(
            kinds,
            &[
                (Key::A, NONE, Repeat, "a", "\x1b[97;1:2;97u"),
                (Key::A, NONE, Up, "", "\x1b[97;1:3u"),
            ],
        );
        check(TEXT, &[(Key::A, NONE, Down, "a", "a")]);
    }

    #[test]
    fn text_without_a_key_is_embedded_only_when_asked_for() {
        assert_eq!(text("漢字", Modes(ALL | TEXT)), b"\x1b[0;;28450:23383u");
        for flags in [TermMode::NONE, DISAMBIGUATE, ALL] {
            assert_eq!(text("漢", Modes(flags)), "漢".as_bytes());
        }
    }
}
