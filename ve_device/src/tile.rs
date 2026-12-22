//! A mode with a picture of its own.

use egui::accesskit::Role;
use egui::{
    Align2, CornerRadius, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Widget, pos2, vec2,
};
use ve_i18n::t;

use crate::base::{Base, Said, shared_builders};
use crate::look::{EDGE, Font, Look};
use crate::{Kind, State};

/// A tile's size.
const TILE: egui::Vec2 = vec2(72.0, 46.0);

/// The picture of a tile: lines in a box of 40 by 18 points, x to the right and y down.
pub type Traces = &'static [&'static [(f32, f32)]];

/// A mode that has a shape of its own: its waveform or its pins as a picture over its name. Tiles stand side by side
/// and one is picked; for plain words use [`Choice`](crate::Choice).
#[must_use = "add it with ui.add"]
pub struct Tile<'a> {
    base: Base<'a>,
    kind: Kind,
    picture: Traces,
    is_picked: bool,
}

impl<'a> Tile<'a> {
    /// The mode `name` with its `picture`, in the colour of `kind` while it is picked.
    pub fn new(name: &'a str, about: &'a str, kind: Kind, picture: Traces) -> Self {
        Self {
            base: Base::new(name, about),
            kind,
            picture,
            is_picked: false,
        }
    }

    shared_builders!();

    /// It is the one in use.
    pub fn picked(mut self, is_picked: bool) -> Self {
        self.is_picked = is_picked;
        self
    }
}

impl Widget for Tile<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let c = &look.t.colors;
        let state = &self.base.state;
        let sense = self.base.sense(ui, Sense::click());
        let (rect, response) = ui.allocate_exact_size(TILE, sense);
        let label = state
            .word()
            .filter(|_| !matches!(state, State::Warning { .. }))
            .unwrap_or(self.base.name);
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let is_gone = matches!(state, State::Gone(_));
            let radius = look.t.radius.m;
            let (edge, picture, ink) = match (self.is_picked, state.is_dim()) {
                (true, true) => (look.dim(), look.quiet(), look.quiet()),
                (true, false) => match look.tone(state) {
                    Some(tone) if !matches!(state, State::Warning { .. }) => {
                        (look.quiet(), tone, tone)
                    }
                    _ => (look.quiet(), self.kind.color(&look.t), look.ink()),
                },
                (false, true) => (c.line, look.dim(), look.dim()),
                (false, false) => (c.line, look.soft(), look.soft()),
            };
            painter.rect_filled(rect, radius, look.well());
            if self.is_picked {
                painter.rect_filled(rect, radius, if is_gone { c.hover } else { c.wash });
            } else if state.is_dim() {
                let text = vec2(look.width(ui, label, Font::Label), 14.0);
                let text =
                    Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 11.0), text);
                look.hatch(painter, rect, &[text]);
            }
            let stroke = Stroke::new(look.t.stroke.thin, edge);
            painter.rect_stroke(rect, radius, stroke, StrokeKind::Inside);
            if self.is_picked {
                let mark = if state.is_dim() {
                    look.dim()
                } else {
                    c.primary
                };
                let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - EDGE), rect.max);
                painter.rect_filled(bar, CornerRadius::ZERO, mark);
            }
            let from = rect.min + vec2(16.0, 8.0);
            for line in self.picture {
                let points = line.iter().map(|&(x, y)| from + vec2(x, y)).collect();
                painter.add(Shape::line(points, Stroke::new(1.3, picture)));
            }
            let at = pos2(rect.center().x, rect.bottom() - 11.0);
            look.text(ui, at, Align2::CENTER_CENTER, label, (Font::Label, ink));
            if let State::Warning { .. } = state {
                let at = rect.right_top() + vec2(-9.0, 9.0);
                look.sign(painter, at, crate::sign::WARN, c.warn);
            }
        }
        let mut said = Said::new(Role::RadioButton, state.word().unwrap_or_default());
        said.toggled = Some(self.is_picked);
        if !self.is_picked {
            said = said.does(t!("choice-does"));
        }
        self.base.finish(ui, response, said)
    }
}
