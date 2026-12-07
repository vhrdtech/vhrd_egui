//! The input method's echo on Wayland, dropped before egui sees it (PLT-17).
//!
//! With a text field focused, egui-winit hands the field's place to the input method again on every frame
//! that had input (`set_ime_cursor_area`, a text-input commit on Wayland). fcitx5 behind Hyprland answers
//! each commit, and winit turns the answer into an empty `Preedit`. That event is input, so egui paints
//! another frame, which commits again: the app repaints without end while a field has the focus, and with
//! heavy frames it starves the event loop until the compositor calls it unresponsive.
//!
//! egui's `TextEdit` already ignores an empty preedit or commit while nothing is being composed;
//! [`ImeEchoFilter`] drops the same events from the raw input, so they no longer count as input. Run it from
//! `eframe::App::raw_input_hook`.

use egui::{Event, ImeEvent, RawInput};

/// Drops the input method's empty `Preedit` and `Commit` events while nothing is being composed.
///
/// An empty one that ends a composition (after a non-empty `Preedit`) passes, so cancelling a composition
/// still clears it. Keep one per window and run it on every frame's input:
///
/// ```ignore
/// fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
///     self.ime.filter(raw);
/// }
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct ImeEchoFilter {
    /// A non-empty preedit came last: the input method is composing.
    composing: bool,
}

impl ImeEchoFilter {
    /// A filter that has seen no composition.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes the echoes from `raw`'s events and keeps track of compositions; other events stay in order.
    pub fn filter(&mut self, raw: &mut RawInput) {
        raw.events.retain(|e| self.keep(e));
    }

    /// Whether the input method is composing now, as far as the events seen tell.
    #[must_use]
    pub fn composing(&self) -> bool {
        self.composing
    }

    fn keep(&mut self, event: &Event) -> bool {
        let Event::Ime(ime) = event else {
            return true;
        };
        match ime {
            ImeEvent::Preedit { text, .. } | ImeEvent::Commit(text) if text.is_empty() => {
                std::mem::replace(&mut self.composing, false)
            }
            ImeEvent::Preedit { .. } => {
                self.composing = true;
                true
            }
            ImeEvent::Commit(_) => {
                self.composing = false;
                true
            }
            // Deleting around the cursor, and what egui no longer sends, leave the composition as it is.
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preedit(text: &str) -> Event {
        Event::Ime(ImeEvent::Preedit {
            text: text.to_owned(),
            active_range_chars: None,
        })
    }

    fn commit(text: &str) -> Event {
        Event::Ime(ImeEvent::Commit(text.to_owned()))
    }

    fn filtered(f: &mut ImeEchoFilter, events: Vec<Event>) -> Vec<Event> {
        let mut raw = RawInput {
            events,
            ..RawInput::default()
        };
        f.filter(&mut raw);
        raw.events
    }

    #[test]
    fn echoes_outside_a_composition_are_dropped() {
        let mut f = ImeEchoFilter::new();
        let key = Event::Text("a".to_owned());
        let out = filtered(
            &mut f,
            vec![preedit(""), key.clone(), preedit(""), commit("")],
        );
        assert_eq!(out, [key]);
        assert!(!f.composing());
    }

    #[test]
    fn a_composition_and_its_end_pass() {
        let mut f = ImeEchoFilter::new();
        let out = filtered(&mut f, vec![preedit("ni"), preedit("nih")]);
        assert_eq!(out.len(), 2);
        assert!(f.composing());
        // Cancelled across frames: the empty preedit clears the field's composition.
        assert_eq!(filtered(&mut f, vec![preedit("")]), [preedit("")]);
        assert!(!f.composing());
        // The echo after it is dropped again.
        assert!(filtered(&mut f, vec![preedit("")]).is_empty());
        // Committed: the text passes, the echo after it does not.
        let out = filtered(&mut f, vec![preedit("x"), commit("你"), preedit("")]);
        assert_eq!(out, [preedit("x"), commit("你")]);
    }
}
