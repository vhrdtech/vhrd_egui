//! A pin or a contact.

use egui::accesskit::Role;
use egui::{Align2, Response, Sense, Stroke, Ui, Widget, pos2, vec2};
use ve_i18n::t;
use ve_theme::paint::arc;

use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_HEIGHT, CONTROL_WIDTH, Font, Look};
use crate::number::NOTHING;
use crate::{Kind, State};

/// A pin's radius.
const RADIUS: f32 = 7.0;

/// A pin or a contact: filled in the colour of what it carries, hollow while it is free.
#[must_use = "add it with ui.add"]
pub struct Pin<'a> {
    base: Base<'a>,
    carries: Option<(Kind, &'a str)>,
    width: f32,
}

impl<'a> Pin<'a> {
    /// The pin `name`; `about` says what it can do.
    pub fn new(name: &'a str, about: &'a str) -> Self {
        Self {
            base: Base::new(name, about),
            carries: None,
            width: CONTROL_WIDTH,
        }
    }

    shared_builders!();

    /// What it carries now, and its word: `UART`.
    pub fn carries(mut self, kind: Kind, word: &'a str) -> Self {
        self.carries = Some((kind, word));
        self
    }

    /// The width with its word; 96 points by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for Pin<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let c = &look.t.colors;
        let state = &self.base.state;
        let sense = self.base.sense(ui, Sense::click());
        let (rect, response) = ui.allocate_exact_size(vec2(self.width, CONTROL_HEIGHT), sense);
        let word = match (state, self.carries) {
            (State::Unread(_), _) => NOTHING.to_owned(),
            (_, _) if state.word().is_some() => state.word().unwrap_or_default().to_owned(),
            (_, Some((_, word))) => word.to_owned(),
            (_, None) => t!("pin-free"),
        };
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let at = pos2(rect.left() + 12.0, rect.center().y);
            let fill = match (state, self.carries) {
                (State::Warning { .. }, _) => Some(c.warn),
                (State::Trouble { .. }, _) => Some(c.crit),
                (_, Some((kind, _))) if !state.is_dim() => Some(kind.color(&look.t)),
                _ => None,
            };
            let edge = fill.unwrap_or(if state.is_dim() {
                look.dim()
            } else {
                look.quiet()
            });
            painter.circle(
                at,
                RADIUS,
                fill.unwrap_or(look.well()),
                Stroke::new(1.4, edge),
            );
            if let State::Busy { share, .. } = state {
                let start = -std::f32::consts::FRAC_PI_2;
                let end = start + share.unwrap_or(0.32) * std::f32::consts::TAU;
                arc(painter, at, 10.0, (start, end), 1.4, |_| {
                    c.status.info.solid
                });
            }
            let ink = fill.unwrap_or(look.quiet());
            let text = pos2(rect.left() + 26.0, rect.center().y);
            look.text(
                ui,
                text,
                Align2::LEFT_CENTER,
                &word,
                (Font::Word, look.t.legible(ink, c.surface)),
            );
        }
        self.base
            .finish(ui, response, Said::new(Role::Button, word))
    }
}
