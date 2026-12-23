//! What the person does on the screen, as bytes for the program: egui's events through the encodings (TERM-3).
//!
//! egui-winit turns the keys of copy, cut and paste into events of their own, with or without Shift. They become
//! Ctrl+C, Ctrl+X and Ctrl+V for the program again, unless Shift was held (Cmd on macOS). On Windows a copy waits for
//! the release of its key, which may be Insert.
//!
//! A key that types comes as two events, the key and then its text. They are taken as one, so one sequence goes out.

use std::collections::BTreeMap;

use egui::os::OperatingSystem;
use egui::{Event, ImeEvent, Key, Modifiers, Ui};

use crate::keys::{PressKind, Stroke};
use crate::kitty;
use crate::paste::{Named, PasteWatch, Unnamed};
use crate::snapshot::Modes;

/// What the keyboard and the input method hold between frames.
#[derive(Debug, Default)]
pub(crate) struct Input {
    paste: PasteWatch,
    /// A copy or cut on Windows whose key is not known yet.
    unnamed: Unnamed,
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
    /// Something was typed for the program, so the view goes back to its newest rows. A modifier key alone, a release
    /// and a report of the keyboard's focus also send bytes, but are none.
    pub(crate) is_typing: bool,
}

impl Typed {
    /// Adds the bytes of something typed.
    fn type_in(&mut self, bytes: &[u8]) {
        self.is_typing |= !bytes.is_empty();
        self.bytes.extend_from_slice(bytes);
    }
}

/// What decides how a key is sent.
#[derive(Clone, Copy, Debug)]
struct Setup {
    /// The modes the program set.
    modes: Modes,
    /// The system, whose window library decides which events a key becomes.
    os: OperatingSystem,
}

impl Setup {
    /// Whether Cmd holds the app's shortcuts, and Option composes characters.
    fn is_mac(self) -> bool {
        self.os == OperatingSystem::Mac
    }

    /// Whether a copy or a cut may come from Insert or Delete.
    fn is_windows(self) -> bool {
        self.os == OperatingSystem::Windows
    }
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
        let os = ui.ctx().os();
        let setup = Setup { modes, os };
        ui.input(|input| {
            let typed = self.take_events(&input.events, has_focus, setup);
            self.held = input.modifiers;
            typed
        })
    }

    /// The terminal is not drawn in this frame, so it has no keyboard: the bytes that tell it to the program.
    pub(crate) fn hide(&mut self, modes: Modes) -> Vec<u8> {
        self.focus(false, modes)
    }

    /// The view goes to another window, which gets none of the releases of the last one. Whether it had the keyboard is
    /// kept, so that the program hears of the loss.
    pub(crate) fn moved(&mut self) {
        *self = Self {
            had_focus: self.had_focus,
            ..Self::default()
        };
    }

    /// Notes whether the terminal has the keyboard, and gives the report of a change to a program that asked. Without
    /// it, what was held and composed is forgotten.
    fn focus(&mut self, has_focus: bool, modes: Modes) -> Vec<u8> {
        let has_changed = has_focus != self.had_focus;
        self.had_focus = has_focus;
        if !has_focus {
            self.paste.reset();
            self.unnamed.reset();
            self.composing.clear();
            self.told.clear();
        }
        let report: &[u8] = match (has_changed && modes.wants_focus(), has_focus) {
            (false, _) => b"",
            (true, true) => b"\x1b[I",
            (true, false) => b"\x1b[O",
        };
        report.to_vec()
    }

    fn take_events(&mut self, events: &[Event], has_focus: bool, setup: Setup) -> Typed {
        let mut typed = Typed {
            bytes: self.focus(has_focus, setup.modes),
            ..Typed::default()
        };
        if !has_focus {
            return typed;
        }
        let mut events = events.iter().peekable();
        while let Some(event) = events.next() {
            self.held = held_after(event, self.held);
            if self.paste.takes(event, self.held) {
                self.shortcut(Key::V, Modifiers::CTRL, setup, &mut typed);
            }
            match self.unnamed.takes(event) {
                Some(Named::Key(key, held)) => self.shortcut(key, held, setup, &mut typed),
                Some(Named::Copy) => typed.wants_copy = true,
                None => {}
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
                typed.type_in(&kitty::text(text, setup.modes));
            }
            _ => {}
        }
    }

    /// Copy, cut and paste: Ctrl+C, X and V for the program, or the clipboard's own. On Windows Ctrl with a copy may be
    /// Insert, and Ctrl+Shift with a cut Delete: those wait for the release.
    fn clipboard(&mut self, event: &Event, setup: Setup, typed: &mut Typed) {
        let held = self.held;
        let is_for_program = !setup.is_mac() && held.ctrl && !held.shift;
        match event {
            Event::Copy if is_for_program && setup.is_windows() => {
                self.unnamed.wait(Key::C, held);
            }
            Event::Copy if is_for_program => self.shortcut(Key::C, held, setup, typed),
            Event::Copy => typed.wants_copy = true,
            Event::Paste(_) if is_for_program => self.shortcut(Key::V, held, setup, typed),
            Event::Paste(text) => typed.type_in(&paste_bytes(text, setup.modes)),
            Event::Cut if setup.is_windows() && held.ctrl && held.shift => {
                self.unnamed.wait(Key::X, held);
            }
            Event::Cut if !setup.is_mac() && held.ctrl => {
                self.shortcut(Key::X, held, setup, typed);
            }
            // Windows cuts on Shift+Delete
            Event::Cut if !setup.is_mac() && held.shift => {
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
            typed.type_in(&kitty::text(text, setup.modes));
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
        if wants_search(&stroke, setup.is_mac()) {
            typed.wants_search = true;
            return;
        }
        if !is_dead(&stroke, setup.is_mac()) {
            self.send(stroke, setup, typed);
        }
    }

    /// A key that goes down or repeats.
    fn send(&mut self, mut stroke: Stroke<'_>, setup: Setup, typed: &mut Typed) {
        if setup.is_mac() && !stroke.text.is_empty() {
            // Option is used up by the character it composed
            stroke.modifiers.alt = false;
        }
        let Some(bytes) = stroke.bytes(setup.modes) else {
            return;
        };
        if stroke.key.is_some_and(kitty::is_modifier) {
            typed.bytes.extend(bytes);
        } else {
            typed.type_in(&bytes);
        }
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
mod tests;
