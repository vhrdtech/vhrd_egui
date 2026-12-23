//! What the person does on the screen, as bytes for the program: egui's events through the encodings (TERM-3).

use egui::{Event, ImeEvent, Modifiers, Ui};

use crate::keys::{self, Press, PressKind};
use crate::paste::PasteWatch;
use crate::snapshot::Modes;

/// What the keyboard and the input method hold between frames.
#[derive(Debug, Default)]
pub(crate) struct Input {
    paste: PasteWatch,
    /// Text being composed with an input method, not sent yet.
    pub(crate) composing: String,
    had_focus: bool,
}

/// What the person typed in a frame.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Typed {
    /// The bytes for the program.
    pub(crate) bytes: Vec<u8>,
    /// Copy the selection (Ctrl+Shift+C, Cmd+C).
    pub(crate) wants_copy: bool,
    /// Open the search bar (Ctrl+Shift+F, Cmd+F).
    pub(crate) wants_search: bool,
}

/// `text` as the bytes of a paste: line ends as Enter sends them, other control characters removed, between marks
/// when the program asked for them.
#[must_use]
pub fn paste_bytes(text: &str, modes: Modes) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    let is_kept = |c: &char| !c.is_control() || matches!(c, '\r' | '\t');
    let clean: String = text.chars().filter(is_kept).collect();
    if modes.has_bracketed_paste() {
        format!("\x1b[200~{clean}\x1b[201~").into_bytes()
    } else {
        clean.into_bytes()
    }
}

impl Input {
    /// Takes the keyboard's events of this frame, when the terminal has the keyboard.
    // TODO(TERM-3): Ctrl+Shift+C, V and F, Cmd on macOS, focus reports, repeats.
    pub(crate) fn take(&mut self, ui: &Ui, has_focus: bool, modes: Modes) -> Typed {
        let mut typed = Typed::default();
        if !has_focus {
            self.paste.reset();
            self.composing.clear();
            self.had_focus = false;
            return typed;
        }
        self.had_focus = true;
        ui.input(|input| {
            for event in &input.events {
                if self.paste.takes(event, input.modifiers) {
                    typed.bytes.extend(keys::control(egui::Key::V));
                }
                self.event(event, modes, &mut typed);
            }
        });
        typed
    }

    fn event(&mut self, event: &Event, modes: Modes, typed: &mut Typed) {
        let mut press = |key, modifiers, kind| {
            let press = Press {
                key,
                modifiers,
                kind,
            };
            typed.bytes.extend(press.bytes(modes).unwrap_or_default());
        };
        match event {
            Event::Text(text) => typed.bytes.extend(text.as_bytes()),
            Event::Paste(text) => typed.bytes.extend(paste_bytes(text, modes)),
            Event::Copy => press(egui::Key::C, Modifiers::CTRL, PressKind::Down),
            Event::Cut => press(egui::Key::X, Modifiers::CTRL, PressKind::Down),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => press(*key, *modifiers, PressKind::Down),
            Event::Ime(ImeEvent::Commit(text)) => {
                self.composing.clear();
                typed.bytes.extend(text.as_bytes());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paste_cannot_leave_its_marks() {
        let modes = Modes(alacritty_terminal::term::TermMode::BRACKETED_PASTE);
        let bytes = paste_bytes("a\r\nb\x1b[201~\x03", modes);
        assert_eq!(bytes, b"\x1b[200~a\rb[201~\x1b[201~");
        assert_eq!(paste_bytes("a\nb", Modes::default()), b"a\rb");
    }
}
