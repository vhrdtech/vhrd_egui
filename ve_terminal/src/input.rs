//! What the person does on the screen, as bytes for the program: egui's events through the encodings (TERM-3).
//!
//! egui-winit turns the keys of copy, cut and paste into events of their own, with or without Shift. They become
//! Ctrl+C, Ctrl+X and Ctrl+V for the program again, unless Shift was held (Cmd on macOS).
//!
//! A key that types comes as two events, the key and then its text. They are taken as one, so one sequence goes out.

use std::collections::BTreeMap;

use egui::os::OperatingSystem;
use egui::{Event, ImeEvent, Key, Modifiers, Ui};

use crate::keys::{PressKind, Stroke};
use crate::kitty;
use crate::paste::PasteWatch;
use crate::snapshot::Modes;

/// What the keyboard and the input method hold between frames.
#[derive(Debug, Default)]
pub(crate) struct Input {
    paste: PasteWatch,
    /// Text being composed with an input method, not sent yet.
    pub(crate) composing: String,
    had_focus: bool,
    /// The modifiers held as of the last event.
    held: Modifiers,
    /// The keys whose press the program was told of, by their place on the keyboard where that is known, each with
    /// its character without Shift. Only their release is told too.
    told: BTreeMap<Key, Option<char>>,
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

/// What decides how a key is sent.
#[derive(Clone, Copy, Debug)]
struct Setup {
    /// The modes the program set.
    modes: Modes,
    /// Cmd holds the app's shortcuts, and Option composes characters.
    is_mac: bool,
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
    pub(crate) fn take(&mut self, ui: &Ui, has_focus: bool, modes: Modes) -> Typed {
        let is_mac = ui.ctx().os() == OperatingSystem::Mac;
        let setup = Setup { modes, is_mac };
        ui.input(|input| {
            let typed = self.take_events(&input.events, has_focus, setup);
            self.held = input.modifiers;
            typed
        })
    }

    fn take_events(&mut self, events: &[Event], has_focus: bool, setup: Setup) -> Typed {
        let mut typed = Typed::default();
        if has_focus != self.had_focus && setup.modes.wants_focus() {
            let report = if has_focus { b"\x1b[I" } else { b"\x1b[O" };
            typed.bytes.extend_from_slice(report);
        }
        self.had_focus = has_focus;
        if !has_focus {
            self.paste.reset();
            self.composing.clear();
            self.told.clear();
            return typed;
        }
        let mut events = events.iter().peekable();
        while let Some(event) = events.next() {
            self.held = held_after(event, self.held);
            if self.paste.takes(event, self.held) {
                self.shortcut(Key::V, Modifiers::CTRL, setup, &mut typed);
            }
            let text = events
                .next_if(|next| brings_text(event) && matches!(next, Event::Text(_)))
                .and_then(|next| match next {
                    Event::Text(text) => Some(text.as_str()),
                    _ => None,
                });
            self.event(event, text, setup, &mut typed);
        }
        typed
    }

    /// Takes one event; `text` is what a key typed.
    fn event(&mut self, event: &Event, text: Option<&str>, setup: Setup, typed: &mut Typed) {
        match event {
            Event::Text(text) => self.text(text, setup, typed),
            Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                modifiers,
            } => {
                let kind = match (pressed, repeat) {
                    (false, _) => PressKind::Up,
                    (true, true) => PressKind::Repeat,
                    (true, false) => PressKind::Down,
                };
                let stroke = Stroke {
                    key: Some(*key),
                    modifiers: *modifiers,
                    kind,
                    physical: *physical_key,
                    text: text.unwrap_or_default(),
                    known: None,
                };
                self.key(stroke, setup, typed);
            }
            Event::Copy | Event::Cut | Event::Paste(_) => self.clipboard(event, setup, typed),
            Event::Ime(ImeEvent::Preedit { text, .. }) => self.composing.clone_from(text),
            Event::Ime(ImeEvent::Commit(text)) => {
                self.composing.clear();
                typed.bytes.extend(kitty::text(text, setup.modes));
            }
            _ => {}
        }
    }

    /// Copy, cut and paste: Ctrl+C, X and V for the program, or the clipboard's own.
    fn clipboard(&mut self, event: &Event, setup: Setup, typed: &mut Typed) {
        let held = self.held;
        let is_for_program = !setup.is_mac && held.ctrl && !held.shift;
        match event {
            Event::Copy if is_for_program => self.shortcut(Key::C, held, setup, typed),
            Event::Copy => typed.wants_copy = true,
            Event::Paste(_) if is_for_program => self.shortcut(Key::V, held, setup, typed),
            Event::Paste(text) => typed.bytes.extend(paste_bytes(text, setup.modes)),
            Event::Cut if !setup.is_mac && held.ctrl => {
                self.shortcut(Key::X, held, setup, typed);
            }
            // Windows cuts on Shift+Delete
            Event::Cut if !setup.is_mac && held.shift => {
                self.shortcut(Key::Delete, held, setup, typed);
            }
            _ => {}
        }
    }

    /// Sends a key whose own event egui-winit kept back.
    fn shortcut(&mut self, key: Key, modifiers: Modifiers, setup: Setup, typed: &mut Typed) {
        let kind = if self.told.contains_key(&key) {
            PressKind::Repeat
        } else {
            PressKind::Down
        };
        let stroke = Stroke {
            key: Some(key),
            modifiers,
            kind,
            physical: None,
            text: "",
            known: None,
        };
        self.send(stroke, setup, typed);
    }

    /// Text without a key: one character is a key egui has no name for, more come from an input method.
    fn text(&mut self, text: &str, setup: Setup, typed: &mut Typed) {
        if !self.composing.is_empty() {
            return;
        }
        if text.chars().nth(1).is_some() {
            typed.bytes.extend(kitty::text(text, setup.modes));
            return;
        }
        let stroke = Stroke {
            key: None,
            // a window tells no text with Ctrl or Cmd, so what is held came after it
            modifiers: Modifiers {
                alt: self.held.alt,
                shift: self.held.shift,
                ..Modifiers::NONE
            },
            kind: PressKind::Down,
            physical: None,
            text,
            known: None,
        };
        self.send(stroke, setup, typed);
    }

    /// A key with its text.
    fn key(&mut self, stroke: Stroke<'_>, setup: Setup, typed: &mut Typed) {
        if stroke.kind == PressKind::Up {
            self.release(stroke, setup, typed);
            return;
        }
        if !self.composing.is_empty() {
            return;
        }
        if wants_search(&stroke, setup.is_mac) {
            typed.wants_search = true;
            return;
        }
        if !is_dead(&stroke, setup.is_mac) {
            self.send(stroke, setup, typed);
        }
    }

    /// A key that goes down or repeats.
    fn send(&mut self, mut stroke: Stroke<'_>, setup: Setup, typed: &mut Typed) {
        if setup.is_mac && !stroke.text.is_empty() {
            // Option is used up by the character it composed
            stroke.modifiers.alt = false;
        }
        let Some(bytes) = stroke.bytes(setup.modes) else {
            return;
        };
        typed.bytes.extend(bytes);
        if let Some(place) = stroke.physical.or(stroke.key) {
            self.told.insert(place, kitty::unshifted(&stroke));
        }
    }

    /// A key that comes up: told only when its press was.
    fn release(&mut self, mut stroke: Stroke<'_>, setup: Setup, typed: &mut Typed) {
        let places = [stroke.physical, stroke.key];
        let mut told = places.into_iter().flatten();
        let Some(known) = told.find_map(|place| self.told.remove(&place)) else {
            return;
        };
        stroke.known = known;
        if let Some(key) = stroke.key {
            self.lift(key, &mut stroke.modifiers);
        }
        typed
            .bytes
            .extend(stroke.bytes(setup.modes).unwrap_or_default());
    }

    /// Takes a modifier key that comes up out of `modifiers`, unless its twin is still held.
    fn lift(&self, key: Key, modifiers: &mut Modifiers) {
        let is_down = |twin| self.told.contains_key(&twin);
        match key {
            Key::ShiftLeft => modifiers.shift = is_down(Key::ShiftRight),
            Key::ShiftRight => modifiers.shift = is_down(Key::ShiftLeft),
            Key::ControlLeft => modifiers.ctrl = is_down(Key::ControlRight),
            Key::ControlRight => modifiers.ctrl = is_down(Key::ControlLeft),
            Key::AltLeft => modifiers.alt = is_down(Key::AltRight),
            Key::AltRight => modifiers.alt = is_down(Key::AltLeft),
            Key::SuperLeft => modifiers.mac_cmd = is_down(Key::SuperRight),
            Key::SuperRight => modifiers.mac_cmd = is_down(Key::SuperLeft),
            _ => {}
        }
    }
}

/// The modifiers held once `event` came, `before` it otherwise.
fn held_after(event: &Event, before: Modifiers) -> Modifiers {
    match event {
        Event::ModifiersChanged(held) => *held,
        Event::Key { modifiers, .. } => *modifiers,
        _ => before,
    }
}

/// Whether a text right after `event` is what that key typed.
fn brings_text(event: &Event) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => kitty::is_textual(*key) && !modifiers.ctrl && !modifiers.mac_cmd,
        _ => false,
    }
}

/// Whether the key typed nothing though it could: a dead key, whose accent comes with the next one. Alt alone types
/// text everywhere but on macOS, so there a missing text says nothing.
fn is_dead(stroke: &Stroke<'_>, is_mac: bool) -> bool {
    let held = stroke.modifiers;
    let has_other = held.ctrl || held.mac_cmd || (held.alt && !is_mac);
    stroke.text.is_empty() && stroke.key.is_some_and(kitty::is_textual) && !has_other
}

/// Whether it is the search shortcut: Ctrl+Shift+F, on macOS Cmd+F.
fn wants_search(stroke: &Stroke<'_>, is_mac: bool) -> bool {
    let held = stroke.modifiers;
    let is_held = if is_mac {
        held.command && !held.ctrl && !held.shift
    } else {
        held.ctrl && held.shift
    };
    stroke.key == Some(Key::F) && is_held && !held.alt
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::term::TermMode;

    use super::*;

    const NONE: Modifiers = Modifiers::NONE;
    const CTRL: Modifiers = Modifiers::CTRL;
    const LINUX: bool = false;
    const MAC: bool = true;
    /// Cmd as egui-winit tells it on macOS.
    const CMD: Modifiers = Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    };

    /// A terminal that has the keyboard already.
    fn focused() -> Input {
        Input {
            had_focus: true,
            ..Input::default()
        }
    }

    fn take(input: &mut Input, events: &[Event], modes: TermMode, is_mac: bool) -> Typed {
        let modes = Modes(modes);
        input.take_events(events, true, Setup { modes, is_mac })
    }

    /// The bytes `events` send to a program with `modes`.
    fn sent(events: &[Event], modes: TermMode, is_mac: bool) -> String {
        let typed = take(&mut focused(), events, modes, is_mac);
        assert!(!typed.wants_copy && !typed.wants_search);
        String::from_utf8(typed.bytes).expect("keys and text are UTF-8")
    }

    fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        }
    }

    fn text(text: &str) -> Event {
        Event::Text(text.to_owned())
    }

    fn held(modifiers: Modifiers) -> Event {
        Event::ModifiersChanged(modifiers)
    }

    #[test]
    fn a_paste_cannot_leave_its_marks() {
        let modes = Modes(TermMode::BRACKETED_PASTE);
        let bytes = paste_bytes("a\r\nb\x1b[201~\x03", modes);
        assert_eq!(bytes, b"\x1b[200~a\rb[201~\x1b[201~");
        assert_eq!(paste_bytes("a\nb", Modes::default()), b"a\rb");
    }

    #[test]
    fn a_letter_is_one_sequence_not_two() {
        let events = [key(Key::A, true, NONE), text("a"), key(Key::A, false, NONE)];
        let all = TermMode::REPORT_ALL_KEYS_AS_ESC;
        let kinds = TermMode::REPORT_EVENT_TYPES;
        assert_eq!(sent(&events, TermMode::NONE, LINUX), "a");
        assert_eq!(sent(&events, all, LINUX), "\x1b[97u");
        assert_eq!(
            sent(&events, all | kinds, LINUX),
            "\x1b[97u\x1b[97;1:3u",
            "and its release"
        );
    }

    #[test]
    fn alt_is_an_escape_but_composes_on_macos() {
        let alt = Modifiers::ALT;
        let linux = [key(Key::A, true, alt), text("a")];
        assert_eq!(sent(&linux, TermMode::NONE, LINUX), "\x1ba");
        let mac = [key(Key::A, true, alt), text("å")];
        assert_eq!(sent(&mac, TermMode::NONE, MAC), "å");
        let disambiguate = TermMode::DISAMBIGUATE_ESC_CODES;
        assert_eq!(sent(&linux, disambiguate, LINUX), "\x1b[97;3u");
        assert_eq!(sent(&mac, disambiguate, MAC), "å");
        let enter = [key(Key::Enter, true, alt)];
        assert_eq!(sent(&enter, TermMode::NONE, MAC), "\x1b\r");
    }

    #[test]
    fn a_dead_key_waits_for_its_letter() {
        let events = [
            key(Key::Quote, true, NONE),
            key(Key::Quote, false, NONE),
            key(Key::E, true, NONE),
            text("é"),
        ];
        let all = TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_EVENT_TYPES;
        assert_eq!(sent(&events, TermMode::NONE, LINUX), "é");
        assert_eq!(sent(&events, all, LINUX), "\x1b[233u");
    }

    #[test]
    fn text_without_a_key_arrives() {
        assert_eq!(sent(&[text("*")], TermMode::NONE, LINUX), "*");
        assert_eq!(sent(&[text("ls")], TermMode::NONE, LINUX), "ls");
        let all = TermMode::REPORT_ALL_KEYS_AS_ESC;
        assert_eq!(sent(&[text("*")], all, LINUX), "\x1b[42u");
    }

    #[test]
    fn ctrl_c_x_and_v_go_to_the_program() {
        let paste = Event::Paste("hello".to_owned());
        let rows = [
            (Event::Copy, "\x03", "\x1b[99;5u"),
            (Event::Cut, "\x18", "\x1b[120;5u"),
            (paste, "\x16", "\x1b[118;5u"),
        ];
        for (event, old, kitty) in rows {
            let events = [held(CTRL), event];
            assert_eq!(sent(&events, TermMode::NONE, LINUX), old);
            let modes = TermMode::DISAMBIGUATE_ESC_CODES;
            assert_eq!(sent(&events, modes, LINUX), kitty);
        }
        let mac = [key(Key::C, true, CTRL), key(Key::V, true, CTRL)];
        assert_eq!(sent(&mac, TermMode::NONE, MAC), "\x03\x16");
    }

    #[test]
    fn the_apps_own_shortcuts_stay_with_the_app() {
        for (modifiers, is_mac) in [(CTRL | Modifiers::SHIFT, LINUX), (CMD, MAC)] {
            let events = [
                held(modifiers),
                Event::Copy,
                key(Key::C, false, modifiers),
                Event::Paste("a\nb".to_owned()),
                key(Key::V, false, modifiers),
                key(Key::F, true, modifiers),
                key(Key::F, false, modifiers),
            ];
            let modes = TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_EVENT_TYPES;
            let expected = Typed {
                bytes: b"a\rb".to_vec(),
                wants_copy: true,
                wants_search: true,
            };
            assert_eq!(take(&mut focused(), &events, modes, is_mac), expected);
        }
        let find = [key(Key::F, true, CTRL)];
        assert_eq!(sent(&find, TermMode::NONE, LINUX), "\x06");
        assert_eq!(sent(&find, TermMode::NONE, MAC), "\x06");
    }

    #[test]
    fn ctrl_v_over_a_picture_is_a_press_and_a_release() {
        let events = [held(CTRL), key(Key::V, false, CTRL)];
        let modes = TermMode::DISAMBIGUATE_ESC_CODES;
        assert_eq!(sent(&events, TermMode::NONE, LINUX), "\x16");
        assert_eq!(sent(&events, modes, LINUX), "\x1b[118;5u");
        let kinds = modes | TermMode::REPORT_EVENT_TYPES;
        assert_eq!(
            sent(&events, kinds, LINUX),
            "\x1b[118;5u\x1b[118;5:3u",
            "the program hears both"
        );
    }

    #[test]
    fn shift_and_delete_on_windows_is_a_key() {
        let events = [held(Modifiers::SHIFT), Event::Cut];
        assert_eq!(sent(&events, TermMode::NONE, LINUX), "\x1b[3;2~");
    }

    #[test]
    fn composed_text_is_sent_once_at_its_commit() {
        let preedit = |text: &str| {
            Event::Ime(ImeEvent::Preedit {
                text: text.to_owned(),
                active_range_chars: None,
            })
        };
        let mut input = focused();
        let events = [preedit("ni"), key(Key::I, true, NONE), text("i")];
        let typed = take(&mut input, &events, TermMode::NONE, LINUX);
        assert_eq!((typed, input.composing.as_str()), (Typed::default(), "ni"));
        let events = [preedit(""), Event::Ime(ImeEvent::Commit("你".to_owned()))];
        let typed = take(&mut input, &events, TermMode::NONE, LINUX);
        assert_eq!(typed.bytes, "你".as_bytes());
        assert_eq!(input.composing, "");
    }

    #[test]
    fn focus_is_told_only_to_a_program_that_asks() {
        for (modes, gained, lost) in [
            (TermMode::FOCUS_IN_OUT, "\x1b[I", "\x1b[O"),
            (TermMode::NONE, "", ""),
        ] {
            let setup = Setup {
                modes: Modes(modes),
                is_mac: LINUX,
            };
            let mut input = Input::default();
            let mut told = |has_focus| input.take_events(&[], has_focus, setup).bytes;
            assert_eq!(told(false), b"", "it never had it");
            assert_eq!(told(true), gained.as_bytes());
            assert_eq!(told(true), b"", "once");
            assert_eq!(told(false), lost.as_bytes());
        }
    }

    #[test]
    fn a_release_is_told_only_after_its_press() {
        let modes = TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_EVENT_TYPES;
        let elsewhere = [key(Key::A, false, NONE)];
        assert_eq!(sent(&elsewhere, modes, LINUX), "");
        let shift = Modifiers::SHIFT;
        let both = [
            key(Key::ShiftLeft, true, NONE),
            key(Key::ShiftRight, true, shift),
            key(Key::ShiftLeft, false, shift),
            key(Key::ShiftRight, false, shift),
        ];
        let expected = "\x1b[57441;2u\x1b[57447;2u\x1b[57441;2:3u\x1b[57447;1:3u";
        assert_eq!(sent(&both, modes, LINUX), expected);
    }
}
