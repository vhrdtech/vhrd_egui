//! The keys that egui-winit swallows for the clipboard (TERM-3).
//!
//! # Ctrl+V while the clipboard holds a picture
//!
//! egui-winit takes the press of Ctrl+V for a paste. With no text on the clipboard it says nothing at all, so a
//! program that would take the picture itself never hears of the key. The release of V still comes through. A
//! release without a press or a paste before it is therefore such a swallowed Ctrl+V.
//!
//! # Copy and cut on Windows
//!
//! There egui-winit makes the same event of Ctrl+C and Ctrl+Insert, and of Ctrl+Shift+X and Ctrl+Shift+Delete. Only
//! the release names the key, so such an event waits for it.

use egui::{Event, Key, Modifiers};

/// Watches for a Ctrl+V that egui-winit swallowed.
#[derive(Debug, Default)]
pub(crate) struct PasteWatch {
    /// Ctrl went down while the terminal had the keyboard, and V has not come up since.
    is_armed: bool,
    /// Shift was held with Ctrl: the person asked for a paste of text, not for Ctrl+V.
    has_shift: bool,
    /// The press of V arrived, as a key or as a paste.
    was_seen: bool,
}

impl PasteWatch {
    /// Takes the next event of a frame in which the terminal has the keyboard; `held` are the modifiers as of this
    /// event. Says whether a Ctrl+V was swallowed.
    pub(crate) fn takes(&mut self, event: &Event, held: Modifiers) -> bool {
        if held.ctrl {
            self.is_armed = true;
            self.has_shift = held.shift;
        }
        match event {
            // Windows also pastes on Shift+Insert, which no release of V follows
            Event::Paste(_) => {
                self.was_seen |= held.ctrl;
                false
            }
            Event::Key {
                key: Key::V,
                pressed: true,
                ..
            } => {
                self.was_seen = true;
                false
            }
            Event::Key {
                key: Key::V,
                pressed: false,
                ..
            } => {
                let was_swallowed = self.is_armed && !self.was_seen && !self.has_shift;
                *self = Self::default();
                was_swallowed
            }
            // another key ends it: a Ctrl held long ago says nothing about the next V
            Event::Key { pressed: true, .. } | Event::Text(_) => {
                self.is_armed = held.ctrl;
                false
            }
            _ => false,
        }
    }

    /// Forgets what it saw: the terminal lost the keyboard.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// What a copy or a cut turned out to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Named {
    /// This key with these modifiers, for the program.
    Key(Key, Modifiers),
    /// Ctrl+Insert: copy the selection.
    Copy,
}

/// Keeps a copy or a cut of Windows until its key is known.
#[derive(Debug, Default)]
pub(crate) struct Unnamed {
    /// The key it most likely was, and the modifiers held with it.
    waiting: Option<(Key, Modifiers)>,
}

impl Unnamed {
    /// Keeps a copy or a cut whose key is `likely`, [`Key::C`] or [`Key::X`]. While the key is held it comes again.
    pub(crate) fn wait(&mut self, likely: Key, held: Modifiers) {
        self.waiting.get_or_insert((likely, held));
    }

    /// Takes the next event: what the waiting one was, once `event` tells. Another key before the release tells
    /// nothing, and what was typed must arrive in order: then it was the likely key.
    pub(crate) fn takes(&mut self, event: &Event) -> Option<Named> {
        let (likely, held) = self.waiting?;
        let named = match event {
            Event::Key {
                key: Key::Insert,
                pressed: false,
                ..
            } if likely == Key::C => Named::Copy,
            Event::Key {
                key: Key::Delete,
                pressed: false,
                ..
            } if likely == Key::X => Named::Key(Key::Delete, held),
            Event::Key {
                key,
                pressed: false,
                ..
            } if *key != likely => return None,
            Event::Key { .. } | Event::Text(_) | Event::Paste(_) => Named::Key(likely, held),
            _ => return None,
        };
        self.waiting = None;
        Some(named)
    }

    /// Forgets it: the terminal lost the keyboard, so nobody can say what it was.
    pub(crate) fn reset(&mut self) {
        self.waiting = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key {
            key: Key::V,
            physical_key: Some(Key::V),
            pressed,
            repeat: false,
            modifiers,
        }
    }

    /// Whether a swallowed Ctrl+V is seen in `events`, as a real window sent them.
    fn swallowed(events: &[Event]) -> usize {
        let (mut watch, mut held) = (PasteWatch::default(), Modifiers::NONE);
        let mut takes = |event: &Event| {
            if let Event::ModifiersChanged(now) = event {
                held = *now;
            }
            watch.takes(event, held)
        };
        events.iter().filter(|event| takes(event)).count()
    }

    #[test]
    fn a_picture_is_told_from_text_and_from_the_letter() {
        let ctrl = Event::ModifiersChanged(Modifiers::COMMAND | Modifiers::CTRL);
        let none = Event::ModifiersChanged(Modifiers::NONE);
        let up = v(false, Modifiers::CTRL);
        assert_eq!(swallowed(&[ctrl.clone(), up.clone(), none.clone()]), 1);
        let ctrl_first = [ctrl.clone(), none.clone(), v(false, Modifiers::NONE)];
        assert_eq!(swallowed(&ctrl_first), 1, "Ctrl came up before V");
        let text = Event::Paste("hello".to_owned());
        assert_eq!(swallowed(&[ctrl.clone(), text, up.clone(), none]), 0);
        let letter = [
            v(true, Modifiers::NONE),
            Event::Text("v".to_owned()),
            v(false, Modifiers::NONE),
        ];
        assert_eq!(swallowed(&letter), 0);
        assert_eq!(swallowed(&[ctrl, up.clone(), up]), 2, "Ctrl held, V twice");
    }

    #[test]
    fn ctrl_shift_v_over_a_picture_is_no_ctrl_v() {
        let both = Modifiers::CTRL | Modifiers::SHIFT;
        let held = Event::ModifiersChanged(both);
        assert_eq!(swallowed(&[held, v(false, both)]), 0);
        let shift_first = [
            Event::ModifiersChanged(both),
            Event::ModifiersChanged(Modifiers::CTRL),
            v(false, Modifiers::CTRL),
        ];
        assert_eq!(swallowed(&shift_first), 1, "Shift came up before V");
    }

    #[test]
    fn a_paste_without_ctrl_hides_no_later_picture() {
        let events = [
            Event::ModifiersChanged(Modifiers::SHIFT),
            Event::Paste("text".to_owned()),
            Event::ModifiersChanged(Modifiers::CTRL),
            v(false, Modifiers::CTRL),
        ];
        assert_eq!(swallowed(&events), 1);
    }

    #[test]
    fn ctrl_v_as_a_key_on_macos_is_not_seen_twice() {
        let ctrl = Event::ModifiersChanged(Modifiers::CTRL);
        let press = [ctrl, v(true, Modifiers::CTRL), v(false, Modifiers::CTRL)];
        assert_eq!(swallowed(&press), 0);
    }

    #[test]
    fn a_v_pressed_elsewhere_says_nothing() {
        assert_eq!(swallowed(&[v(false, Modifiers::NONE)]), 0);
    }
}
