//! The keys that are down and who got their press: a repeat and the release go the same way (CHR-69).

use super::Chord;
use egui::{Event, Key, Modifiers};
use std::collections::HashMap;

/// Who got the press of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// An action: its id and the chord that was pressed.
    App(&'static str, Chord),
    /// The widgets.
    Widget,
}

/// The keys that are down, at most one entry per key egui knows, and the modifiers.
#[derive(Debug, Default)]
pub(super) struct Held {
    ways: HashMap<Key, Way>,
    /// As of the last event.
    pub(super) modifiers: Modifiers,
}

impl Held {
    /// Follows the modifiers, and forgets all when the window loses the keyboard: it hears of no release then.
    pub(super) fn follow(&mut self, event: &Event) {
        match event {
            Event::ModifiersChanged(modifiers) | Event::Key { modifiers, .. } => {
                self.modifiers = *modifiers;
            }
            Event::WindowFocused(false) => *self = Self::default(),
            _ => {}
        }
    }

    /// The key at `place` went down.
    pub(super) fn press(&mut self, place: Key, way: Way) {
        self.ways.insert(place, way);
    }

    /// Who got the press of the key at `place`, if it was seen.
    pub(super) fn way(&self, place: Key) -> Option<Way> {
        self.ways.get(&place).copied()
    }

    /// A key came up: who got its press. Copy, Cut and Paste do not say which key they were, so theirs is found by its
    /// letter.
    pub(super) fn release(&mut self, key: Key, physical: Option<Key>) -> Option<Way> {
        let places = [physical, Some(key)];
        let mut places = places.into_iter().flatten();
        places.find_map(|place| self.ways.remove(&place))
    }
}
