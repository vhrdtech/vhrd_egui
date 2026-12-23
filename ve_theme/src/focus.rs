//! [`shows_focus`]: the ring of the keyboard focus, drawn only while the keyboard is in use (THM-65).

use egui::accesskit::{Action, ActionRequest};
use egui::{Context, Event, Key, Plugin, Response, Ui};

/// Whether `response` draws the ring of the keyboard focus: it has the focus, and a key that moves the focus or a
/// value was pressed since the last press of the pointer. A click that takes the focus shows no ring.
///
/// The ring is thin and takes [`Palette::focus`](crate::Palette::focus). A field being typed in keeps its edge either
/// way.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, response: &egui::Response) {
/// let t = ve_theme::Tokens::of_ui(ui);
/// if ve_theme::shows_focus(response) {
///     let ring = egui::Stroke::new(t.stroke.medium, t.colors.focus);
///     ui.painter().rect_stroke(response.rect, t.radius.m, ring, egui::StrokeKind::Inside);
/// }
/// # }
/// ```
pub fn shows_focus(response: &Response) -> bool {
    // Asked first: the tracker is there from the first widget drawn, so it sees the click that takes the focus.
    let is_by_keyboard = response.ctx.plugin_or_default::<LastUsed>().lock().keyboard;
    is_by_keyboard && response.has_focus()
}

/// What the person used last, of the keyboard and the pointer.
struct LastUsed {
    keyboard: bool,
}

impl Default for LastUsed {
    fn default() -> Self {
        Self { keyboard: true }
    }
}

impl LastUsed {
    fn read(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::PointerButton { pressed: true, .. } => self.keyboard = false,
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.alt || moves(*key) => self.keyboard = true,
                // A screen reader moves the focus.
                Event::AccessKitActionRequest(ActionRequest {
                    action: Action::Focus,
                    ..
                }) => self.keyboard = true,
                _ => {}
            }
        }
    }
}

impl Plugin for LastUsed {
    fn debug_name(&self) -> &'static str {
        "ve_theme::focus"
    }

    fn setup(&mut self, ctx: &Context) {
        ctx.input(|i| self.read(&i.events));
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        ui.input(|i| self.read(&i.events));
    }
}

/// A key that moves the focus or the value under it. Space and letters are an app's shortcuts as well: after a click
/// they bring no ring.
fn moves(key: Key) -> bool {
    matches!(
        key,
        Key::Tab
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown
            | Key::F10
    )
}
