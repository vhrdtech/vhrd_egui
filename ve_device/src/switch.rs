//! On and off with a light and a word.

use egui::accesskit::Role;
use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use ve_i18n::t;

use crate::asked::{Asked, asked_switch};
use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_HEIGHT, CONTROL_WIDTH, Font, Look, SIGN};
use crate::number::NOTHING;
use crate::{State, sign};

/// What a click on a switch does, for its tooltip.
pub(crate) fn switch_does(now: Option<bool>) -> String {
    match now {
        Some(true) => t!("switch-does-off"),
        Some(false) => t!("switch-does-on"),
        None => t!("switch-does-ask"),
    }
}

/// A switch for something without a wire to draw: a light and a word that names its state.
///
/// It shows what the device reported; a click only asks ([`Asked`]).
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, on: bool) {
/// use ve_device::WordSwitch;
/// let asked = WordSwitch::new("Pull-ups", "4.7 kΩ to VIO on both lines", Some(on)).show(ui);
/// if let Some(on) = asked.wanted {
///     // ask the device
/// }
/// # }
/// ```
pub struct WordSwitch<'a> {
    base: Base<'a>,
    on: Option<bool>,
    words: Option<(&'a str, &'a str)>,
    width: f32,
}

impl<'a> WordSwitch<'a> {
    /// The switch `name`, `on` or off as the device last said, `None` where it does not say. `about` says what it does.
    pub fn new(name: &'a str, about: &'a str, on: Option<bool>) -> Self {
        Self {
            base: Base::new(name, about),
            on,
            words: None,
            width: CONTROL_WIDTH,
        }
    }

    shared_builders!();

    /// The words beside the light while it is on and off; `on` and `off` by default.
    pub fn words(mut self, on: &'a str, off: &'a str) -> Self {
        self.words = Some((on, off));
        self
    }

    /// The width; 96 points by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Draws it; the answer's `wanted` is the position asked for.
    pub fn show(self, ui: &mut Ui) -> Asked<bool> {
        let look = Look::of(ui);
        let sense = self.base.sense(ui, Sense::click());
        let (rect, response) = ui.allocate_exact_size(vec2(self.width, CONTROL_HEIGHT), sense);
        let state = &self.base.state;
        let is_on = self.on == Some(true);
        let word = switch_word(self.on, self.words);
        // a warning keeps the word: the switch still is what it says, the sign asks for a look
        let word = match state {
            State::Unread(_) => NOTHING.to_owned(),
            State::Busy { word, .. } | State::Trouble { word, .. } => word.clone(),
            _ => word,
        };
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            look.plate(painter, rect, look.well(), look.edge(state));
            let is_warning = matches!(state, State::Warning { .. });
            let light_state = if is_warning { &State::Ready } else { state };
            let ink = look.light_ink(is_on, light_state);
            let room = if is_warning { SIGN + 3.0 } else { 4.0 };
            let text = Rect::from_min_max(
                pos2(rect.left() + 22.0, rect.top()),
                pos2(rect.right() - room, rect.bottom()),
            );
            if matches!(state, State::NotNow(_)) {
                let label = vec2(look.width(ui, &word, Font::Word) + 14.0, 14.0);
                let label = Rect::from_center_size(
                    pos2(rect.left() + 8.0 + label.x / 2.0, rect.center().y),
                    label,
                );
                look.hatch(painter, rect, &[label]);
            }
            look.light(
                painter,
                pos2(rect.left() + 12.0, rect.center().y),
                is_on,
                light_state,
            );
            look.text_within(ui, text, Align2::LEFT_CENTER, &word, (Font::Word, ink));
            if is_warning {
                let at = pos2(rect.right() - SIGN / 2.0 - 3.0, rect.center().y);
                look.sign(painter, at, sign::WARN, look.t.colors.warn);
            }
        }
        let wanted = asked_switch(ui, &response, self.on);
        let said = Said::new(Role::Switch, word)
            .does(switch_does(self.on))
            .toggled(self.on);
        let response = self.base.finish(ui, response, said);
        Asked {
            wanted,
            held: None,
            response,
        }
    }
}

/// The word of a switch at rest.
pub(crate) fn switch_word(on: Option<bool>, words: Option<(&str, &str)>) -> String {
    match (on, words) {
        (None, _) => t!("switch-unknown"),
        (Some(true), Some((word, _))) | (Some(false), Some((_, word))) => word.to_owned(),
        (Some(true), None) => t!("switch-is-on"),
        (Some(false), None) => t!("switch-is-off"),
    }
}
