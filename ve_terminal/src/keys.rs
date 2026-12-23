//! Keys as the bytes a program expects: the encoding every terminal shares (TERM-3).

use egui::{Key, Modifiers};

use crate::kitty;
use crate::snapshot::Modes;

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
        if kitty::is_on(modes) {
            return kitty::bytes(self, modes);
        }
        if self.kind == PressKind::Up {
            return None;
        }
        legacy(self, modes)
    }
}

/// The old encoding.
// TODO(TERM-3): application cursor and keypad modes, F1 to F12, Insert to PageDown, modifiers as `CSI 1;m`, Alt as
// a leading escape, every control character.
pub(crate) fn legacy(press: Press, modes: Modes) -> Option<Vec<u8>> {
    let _ = modes;
    let bytes: &[u8] = match press.key {
        Key::Enter => b"\r",
        Key::Tab => b"\t",
        Key::Backspace => b"\x7f",
        Key::Escape => b"\x1b",
        Key::ArrowUp => b"\x1b[A",
        Key::ArrowDown => b"\x1b[B",
        Key::ArrowRight => b"\x1b[C",
        Key::ArrowLeft => b"\x1b[D",
        key if press.modifiers.ctrl => return control(key).map(|byte| vec![byte]),
        _ => return None,
    };
    Some(bytes.to_vec())
}

/// The control character of Ctrl and a letter.
pub(crate) fn control(key: Key) -> Option<u8> {
    match key.name().as_bytes() {
        [letter @ b'A'..=b'Z'] => Some(letter - b'A' + 1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down(key: Key, modifiers: Modifiers) -> Option<Vec<u8>> {
        let kind = PressKind::Down;
        Press {
            key,
            modifiers,
            kind,
        }
        .bytes(Modes::default())
    }

    #[test]
    fn enter_an_arrow_and_a_control_character() {
        assert_eq!(down(Key::Enter, Modifiers::NONE), Some(b"\r".to_vec()));
        assert_eq!(
            down(Key::ArrowUp, Modifiers::NONE),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(down(Key::C, Modifiers::CTRL), Some(vec![3]));
        assert_eq!(
            down(Key::C, Modifiers::NONE),
            None,
            "its text comes by itself"
        );
    }
}
