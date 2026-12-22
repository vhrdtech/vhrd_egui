//! A button that does one thing once.

use egui::accesskit::Role;
use egui::{Align2, Rect, Response, Sense, Ui, Widget, pos2, vec2};
use ve_theme::segments::Picture;

use crate::State;
use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_HEIGHT, CONTROL_WIDTH, Font, Look, SIGN};

/// The room on both sides of the label.
const PAD: f32 = 10.0;

/// A button that does something once and says what: `Cut 500 ms`, and for many `Cut 5`.
///
/// While the work is under way it shows [`State::Busy`]'s word and share and takes no second click.
#[must_use = "add it with ui.add"]
pub struct PanelButton<'a> {
    base: Base<'a>,
    sign: Option<Picture>,
    width: Option<f32>,
}

impl<'a> PanelButton<'a> {
    /// A button with `label`; `about` says what a click does and what follows.
    pub fn new(label: &'a str, about: &'a str) -> Self {
        Self {
            base: Base::new(label, about),
            sign: None,
            width: None,
        }
    }

    shared_builders!();

    /// A sign before the label.
    pub fn sign(mut self, sign: Picture) -> Self {
        self.sign = Some(sign);
        self
    }

    /// The width; by default as wide as the label needs, at least 96 points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

impl Widget for PanelButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let state = &self.base.state;
        let sign_room = if self.sign.is_some() { SIGN + 2.0 } else { 0.0 };
        let natural = look.width(ui, self.base.name, Font::Label) + 2.0 * PAD + sign_room;
        let width = self.width.unwrap_or(natural.max(CONTROL_WIDTH));
        let sense = self.base.sense(ui, Sense::click());
        let (rect, response) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), sense);
        let label = match state {
            State::Busy { word, .. } => word.as_str(),
            _ => self.base.name,
        };
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let c = &look.t.colors;
            let tone = look.tone(state);
            let (fill, ink) = match state {
                State::Busy { .. } => (c.status.info.soft, c.status.info.solid),
                _ if state.is_dim() => (c.surface, look.dim()),
                _ => (c.surface_raised, tone.unwrap_or(look.ink())),
            };
            look.plate(painter, rect, fill, tone.unwrap_or(look.edge(state)));
            if state.is_dim() {
                let text = vec2(look.width(ui, label, Font::Label) + sign_room, 14.0);
                look.hatch(
                    painter,
                    rect,
                    &[Rect::from_center_size(rect.center(), text)],
                );
            }
            look.progress(painter, rect, state);
            let inner = rect.shrink2(vec2(4.0, 0.0));
            let align = match self.sign {
                Some(sign) => {
                    let at = pos2(rect.left() + 4.0 + SIGN / 2.0, rect.center().y);
                    look.sign(painter, at, sign, ink);
                    Align2::LEFT_CENTER
                }
                None => Align2::CENTER_CENTER,
            };
            let mut text = inner;
            text.min.x += sign_room;
            look.text_within(ui, text, align, label, (Font::Label, ink));
        }
        let mut said = Said::new(Role::Button, "");
        if let State::Busy { word, .. } = state {
            said.value.clone_from(word);
        }
        self.base.finish(ui, response, said)
    }
}
