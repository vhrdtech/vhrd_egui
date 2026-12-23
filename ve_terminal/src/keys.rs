//! Keys as the bytes a program expects: the encoding every terminal shares (TERM-3).
//!
//! egui does not tell the keypad from the other keys, so the application keypad mode changes nothing: a key of the
//! keypad sends what its twin on the main block sends.

use alacritty_terminal::term::TermMode;
use egui::{Key, Modifiers};

use crate::kitty;
use crate::snapshot::Modes;

/// The bit of Shift in a modifier parameter.
pub(crate) const SHIFT: u8 = 1;
/// The bit of Alt.
pub(crate) const ALT: u8 = 2;
/// The bit of Ctrl.
pub(crate) const CTRL: u8 = 4;
/// The bit of the Super key, Cmd on macOS.
pub(crate) const SUPER: u8 = 8;

/// Whether a key goes down, repeats or comes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressKind {
    /// It goes down.
    Down,
    /// It is held and repeats.
    Repeat,
    /// It comes up; only the kitty protocol sends that.
    Up,
}

/// One use of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    /// The key.
    pub key: Key,
    /// The modifiers held with it.
    pub modifiers: Modifiers,
    /// Down, repeat or up.
    pub kind: PressKind,
}

impl Press {
    /// The bytes for a program that set `modes`; `None` when the key sends nothing, or its text comes by itself.
    #[must_use]
    pub fn bytes(self, modes: Modes) -> Option<Vec<u8>> {
        Stroke::from(self).bytes(modes)
    }
}

/// A use of a key together with what the window says beside it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stroke<'a> {
    /// The key; `None` when egui has no name for it and only its text is known.
    pub(crate) key: Option<Key>,
    /// The modifiers held with it.
    pub(crate) modifiers: Modifiers,
    /// Down, repeat or up.
    pub(crate) kind: PressKind,
    /// The key at the same place of a US keyboard.
    pub(crate) physical: Option<Key>,
    /// The text it types; empty when it types none.
    pub(crate) text: &'a str,
    /// Its character without Shift, known from its press; a release has no text to tell it.
    pub(crate) known: Option<char>,
}

impl From<Press> for Stroke<'_> {
    fn from(press: Press) -> Self {
        Self {
            key: Some(press.key),
            modifiers: press.modifiers,
            kind: press.kind,
            physical: None,
            text: "",
            known: None,
        }
    }
}

impl Stroke<'_> {
    /// The bytes for a program that set `modes`; `None` when it sends nothing.
    pub(crate) fn bytes(&self, modes: Modes) -> Option<Vec<u8>> {
        if kitty::is_on(modes) {
            return kitty::bytes(self, modes);
        }
        if self.kind == PressKind::Up {
            return None;
        }
        legacy(self, modes)
    }

    /// The character it stands for with Shift applied where that is known: its text, or else the key's own symbol.
    pub(crate) fn symbol(&self) -> Option<char> {
        let mut typed = self.text.chars();
        if let (Some(one), None) = (typed.next(), typed.next()) {
            return Some(one);
        }
        let symbol = self.key.and_then(symbol)?;
        Some(if self.modifiers.shift {
            symbol.to_ascii_uppercase()
        } else {
            symbol
        })
    }
}

/// A key without a character of its own, by the shape of its sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Named {
    /// `CSI letter`, and `SS3 letter` in the application cursor mode.
    Cursor(char),
    /// `SS3 letter`: F1 to F4.
    Function(char),
    /// `CSI number ~`.
    Tilde(u8),
    /// One control character.
    Control(u8),
}

const NAMED: &[(Key, Named)] = &[
    (Key::Enter, Named::Control(b'\r')),
    (Key::Tab, Named::Control(b'\t')),
    (Key::Backspace, Named::Control(0x7f)),
    (Key::Escape, Named::Control(0x1b)),
    (Key::ArrowUp, Named::Cursor('A')),
    (Key::ArrowDown, Named::Cursor('B')),
    (Key::ArrowRight, Named::Cursor('C')),
    (Key::ArrowLeft, Named::Cursor('D')),
    (Key::Home, Named::Cursor('H')),
    (Key::End, Named::Cursor('F')),
    (Key::Insert, Named::Tilde(2)),
    (Key::Delete, Named::Tilde(3)),
    (Key::PageUp, Named::Tilde(5)),
    (Key::PageDown, Named::Tilde(6)),
    (Key::F1, Named::Function('P')),
    (Key::F2, Named::Function('Q')),
    (Key::F3, Named::Function('R')),
    (Key::F4, Named::Function('S')),
    (Key::F5, Named::Tilde(15)),
    (Key::F6, Named::Tilde(17)),
    (Key::F7, Named::Tilde(18)),
    (Key::F8, Named::Tilde(19)),
    (Key::F9, Named::Tilde(20)),
    (Key::F10, Named::Tilde(21)),
    (Key::F11, Named::Tilde(23)),
    (Key::F12, Named::Tilde(24)),
    (Key::F13, Named::Tilde(25)),
    (Key::F14, Named::Tilde(26)),
    (Key::F15, Named::Tilde(28)),
    (Key::F16, Named::Tilde(29)),
    (Key::F17, Named::Tilde(31)),
    (Key::F18, Named::Tilde(32)),
    (Key::F19, Named::Tilde(33)),
    (Key::F20, Named::Tilde(34)),
];

/// The keys with a symbol that is not their name.
const SYMBOLS: &[(Key, char)] = &[
    (Key::Space, ' '),
    (Key::Colon, ':'),
    (Key::Comma, ','),
    (Key::Backslash, '\\'),
    (Key::Slash, '/'),
    (Key::Pipe, '|'),
    (Key::Questionmark, '?'),
    (Key::Exclamationmark, '!'),
    (Key::OpenBracket, '['),
    (Key::CloseBracket, ']'),
    (Key::OpenCurlyBracket, '{'),
    (Key::CloseCurlyBracket, '}'),
    (Key::Backtick, '`'),
    (Key::Minus, '-'),
    (Key::Period, '.'),
    (Key::Plus, '+'),
    (Key::Equals, '='),
    (Key::Semicolon, ';'),
    (Key::Quote, '\''),
];

/// What Ctrl makes of the characters beside the letters, as the kitty protocol's text lists them.
const CONTROLS: &[(&str, u8)] = &[
    (" 2@", 0),
    ("3[", 0x1b),
    ("4\\", 0x1c),
    ("5]", 0x1d),
    ("6^~", 0x1e),
    ("7/_", 0x1f),
    ("8?", 0x7f),
];

/// How `key` is sent when it has no character of its own.
pub(crate) fn named(key: Key) -> Option<Named> {
    let found = NAMED.iter().find(|(named, _)| *named == key);
    found.map(|(_, named)| *named)
}

/// The character of `key`, a letter in lower case.
pub(crate) fn symbol(key: Key) -> Option<char> {
    if let [one @ (b'A'..=b'Z' | b'0'..=b'9')] = key.name().as_bytes() {
        return Some(char::from(one.to_ascii_lowercase()));
    }
    let found = SYMBOLS.iter().find(|(named, _)| *named == key);
    found.map(|(_, symbol)| *symbol)
}

/// The modifiers as the bits of a modifier parameter, which is one more than them.
pub(crate) fn modifier_bits(modifiers: Modifiers) -> u8 {
    let bit = |is_held: bool, bit: u8| if is_held { bit } else { 0 };
    bit(modifiers.shift, SHIFT)
        | bit(modifiers.alt, ALT)
        | bit(modifiers.ctrl, CTRL)
        | bit(modifiers.mac_cmd, SUPER)
}

/// The old encoding of a key that goes down or repeats.
pub(crate) fn legacy(stroke: &Stroke<'_>, modes: Modes) -> Option<Vec<u8>> {
    let bits = modifier_bits(stroke.modifiers);
    let parameter = bits + 1;
    let text = match stroke.key.and_then(named) {
        None => return textual(stroke),
        Some(Named::Control(byte)) => return control_key(byte, stroke.modifiers),
        Some(Named::Cursor(letter)) if bits == 0 => {
            let is_application = modes.0.contains(TermMode::APP_CURSOR);
            let lead = if is_application { 'O' } else { '[' };
            format!("\x1b{lead}{letter}")
        }
        Some(Named::Function(letter)) if bits == 0 => format!("\x1bO{letter}"),
        Some(Named::Cursor(letter) | Named::Function(letter)) => {
            format!("\x1b[1;{parameter}{letter}")
        }
        Some(Named::Tilde(number)) if bits == 0 => format!("\x1b[{number}~"),
        Some(Named::Tilde(number)) => format!("\x1b[{number};{parameter}~"),
    };
    Some(text.into_bytes())
}

/// Enter, Tab, Backspace or Esc, whose control character is `byte`.
fn control_key(byte: u8, modifiers: Modifiers) -> Option<Vec<u8>> {
    if modifiers.mac_cmd {
        return None;
    }
    let bytes: &[u8] = match byte {
        0x7f if modifiers.ctrl => b"\x08",
        b'\t' if modifiers.shift => b"\x1b[Z",
        _ => &[byte],
    };
    Some(after_escape(modifiers.alt, bytes))
}

/// A key with a character: its text, its control character with Ctrl, either after an escape with Alt.
fn textual(stroke: &Stroke<'_>) -> Option<Vec<u8>> {
    let modifiers = stroke.modifiers;
    if modifiers.mac_cmd {
        return None;
    }
    if modifiers.ctrl {
        let byte = control(stroke.symbol()?, modifiers.shift)?;
        return Some(after_escape(modifiers.alt, &[byte]));
    }
    if !stroke.text.is_empty() {
        return Some(after_escape(modifiers.alt, stroke.text.as_bytes()));
    }
    if modifiers.alt {
        let symbol = stroke.symbol()?.to_string();
        return Some(after_escape(true, symbol.as_bytes()));
    }
    None
}

/// `bytes`, after an escape when `has_alt`.
fn after_escape(has_alt: bool, bytes: &[u8]) -> Vec<u8> {
    let mut all = Vec::with_capacity(bytes.len() + 1);
    if has_alt {
        all.push(0x1b);
    }
    all.extend_from_slice(bytes);
    all
}

/// The byte of Ctrl and `symbol`. One without a control character stays as it is.
fn control(symbol: char, has_shift: bool) -> Option<u8> {
    let symbol = match symbol {
        // egui has no key for these two, and names the key without Shift
        '-' if has_shift => '_',
        '`' if has_shift => '~',
        other => other.to_ascii_lowercase(),
    };
    if let Some((_, byte)) = CONTROLS.iter().find(|(of, _)| of.contains(symbol)) {
        return Some(*byte);
    }
    let byte = u8::try_from(symbol).ok().filter(u8::is_ascii)?;
    Some(if byte.is_ascii_lowercase() {
        byte - b'a' + 1
    } else {
        byte
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers::NONE;
    const SHIFT: Modifiers = Modifiers::SHIFT;
    const ALT: Modifiers = Modifiers::ALT;
    const CTRL: Modifiers = Modifiers::CTRL;

    fn sent(key: Key, modifiers: Modifiers, modes: TermMode) -> Option<String> {
        let kind = PressKind::Down;
        let press = Press {
            key,
            modifiers,
            kind,
        };
        let bytes = press.bytes(Modes(modes))?;
        Some(String::from_utf8(bytes).expect("every key here sends ASCII"))
    }

    fn check(modes: TermMode, rows: &[(Key, Modifiers, &str)]) {
        for (key, modifiers, expected) in rows {
            let bytes = sent(*key, *modifiers, modes);
            assert_eq!(bytes.as_deref(), Some(*expected), "{key:?} {modifiers:?}");
        }
    }

    #[test]
    fn keys_without_text() {
        check(
            TermMode::NONE,
            &[
                (Key::Enter, NONE, "\r"),
                (Key::Tab, NONE, "\t"),
                (Key::Backspace, NONE, "\x7f"),
                (Key::Escape, NONE, "\x1b"),
                (Key::ArrowUp, NONE, "\x1b[A"),
                (Key::ArrowDown, NONE, "\x1b[B"),
                (Key::ArrowRight, NONE, "\x1b[C"),
                (Key::ArrowLeft, NONE, "\x1b[D"),
                (Key::Home, NONE, "\x1b[H"),
                (Key::End, NONE, "\x1b[F"),
                (Key::Insert, NONE, "\x1b[2~"),
                (Key::Delete, NONE, "\x1b[3~"),
                (Key::PageUp, NONE, "\x1b[5~"),
                (Key::PageDown, NONE, "\x1b[6~"),
                (Key::F1, NONE, "\x1bOP"),
                (Key::F2, NONE, "\x1bOQ"),
                (Key::F3, NONE, "\x1bOR"),
                (Key::F4, NONE, "\x1bOS"),
                (Key::F5, NONE, "\x1b[15~"),
                (Key::F6, NONE, "\x1b[17~"),
                (Key::F7, NONE, "\x1b[18~"),
                (Key::F8, NONE, "\x1b[19~"),
                (Key::F9, NONE, "\x1b[20~"),
                (Key::F10, NONE, "\x1b[21~"),
                (Key::F11, NONE, "\x1b[23~"),
                (Key::F12, NONE, "\x1b[24~"),
            ],
        );
    }

    #[test]
    fn keys_without_text_and_modifiers() {
        check(
            TermMode::NONE,
            &[
                (Key::ArrowUp, SHIFT, "\x1b[1;2A"),
                (Key::ArrowLeft, ALT, "\x1b[1;3D"),
                (Key::ArrowRight, CTRL, "\x1b[1;5C"),
                (Key::End, CTRL | SHIFT, "\x1b[1;6F"),
                (Key::F1, CTRL, "\x1b[1;5P"),
                (Key::F3, SHIFT, "\x1b[1;2R"),
                (Key::F5, SHIFT, "\x1b[15;2~"),
                (Key::Delete, CTRL | ALT, "\x1b[3;7~"),
                (Key::Enter, SHIFT, "\r"),
                (Key::Enter, ALT, "\x1b\r"),
                (Key::Escape, ALT, "\x1b\x1b"),
                (Key::Backspace, CTRL, "\x08"),
                (Key::Backspace, ALT, "\x1b\x7f"),
                (Key::Backspace, CTRL | ALT, "\x1b\x08"),
                (Key::Tab, SHIFT, "\x1b[Z"),
                (Key::Tab, CTRL | SHIFT, "\x1b[Z"),
                (Key::Tab, ALT | SHIFT, "\x1b\x1b[Z"),
            ],
        );
    }

    #[test]
    fn the_application_cursor_mode_changes_only_plain_cursor_keys() {
        check(
            TermMode::APP_CURSOR,
            &[
                (Key::ArrowUp, NONE, "\x1bOA"),
                (Key::ArrowDown, NONE, "\x1bOB"),
                (Key::ArrowRight, NONE, "\x1bOC"),
                (Key::ArrowLeft, NONE, "\x1bOD"),
                (Key::Home, NONE, "\x1bOH"),
                (Key::End, NONE, "\x1bOF"),
                (Key::ArrowUp, CTRL, "\x1b[1;5A"),
                (Key::PageUp, NONE, "\x1b[5~"),
                (Key::F1, NONE, "\x1bOP"),
            ],
        );
    }

    #[test]
    fn the_application_keypad_mode_leaves_the_main_block_alone() {
        check(
            TermMode::APP_KEYPAD,
            &[(Key::Enter, NONE, "\r"), (Key::Num5, ALT, "\x1b5")],
        );
    }

    #[test]
    fn control_characters_and_alt() {
        check(
            TermMode::NONE,
            &[
                (Key::A, CTRL, "\x01"),
                (Key::C, CTRL, "\x03"),
                (Key::Z, CTRL, "\x1a"),
                (Key::R, CTRL | SHIFT, "\x12"),
                (Key::Space, CTRL, "\0"),
                (Key::Num1, CTRL, "1"),
                (Key::Num2, CTRL, "\0"),
                (Key::Num3, CTRL, "\x1b"),
                (Key::OpenBracket, CTRL, "\x1b"),
                (Key::Backslash, CTRL, "\x1c"),
                (Key::CloseBracket, CTRL, "\x1d"),
                (Key::Num6, CTRL | SHIFT, "\x1e"),
                (Key::Backtick, CTRL | SHIFT, "\x1e"),
                (Key::Slash, CTRL, "\x1f"),
                (Key::Minus, CTRL | SHIFT, "\x1f"),
                (Key::Minus, CTRL, "-"),
                (Key::Questionmark, CTRL | SHIFT, "\x7f"),
                (Key::Semicolon, CTRL, ";"),
                (Key::A, ALT, "\x1ba"),
                (Key::A, ALT | SHIFT, "\x1bA"),
                (Key::OpenBracket, ALT, "\x1b["),
                (Key::I, CTRL | ALT, "\x1b\t"),
                (Key::Space, CTRL | ALT, "\x1b\0"),
            ],
        );
    }

    #[test]
    fn a_letter_a_release_and_cmd_send_nothing() {
        assert_eq!(sent(Key::C, NONE, TermMode::NONE), None, "its text comes");
        assert_eq!(sent(Key::C, SHIFT, TermMode::NONE), None, "its text comes");
        let cmd = Modifiers::MAC_CMD;
        assert_eq!(sent(Key::K, cmd, TermMode::NONE), None);
        assert_eq!(sent(Key::Enter, cmd, TermMode::NONE), None);
        assert_eq!(sent(Key::ShiftLeft, SHIFT, TermMode::NONE), None);
        let up = Press {
            key: Key::Enter,
            modifiers: NONE,
            kind: PressKind::Up,
        };
        assert_eq!(up.bytes(Modes::default()), None);
    }

    #[test]
    fn text_goes_as_it_is_and_after_an_escape_with_alt() {
        let mut stroke = Stroke {
            text: "ö",
            physical: Some(Key::Semicolon),
            ..Stroke::from(Press {
                key: Key::Semicolon,
                modifiers: NONE,
                kind: PressKind::Repeat,
            })
        };
        let modes = Modes::default();
        assert_eq!(stroke.bytes(modes), Some("ö".into()));
        stroke.modifiers = ALT;
        assert_eq!(stroke.bytes(modes), Some("\x1bö".into()));
    }
}
