//! How far something got.

use egui::accesskit::Role;
use egui::{Align2, Response, Sense, Stroke, Ui, Widget, pos2, vec2};
use ve_dash::Status;
use ve_i18n::t;

use crate::State;
use crate::base::{Base, Said, shared_builders};
use crate::look::{Font, Look};

/// From one light to the next without names.
const PITCH: f32 = 34.0;
/// The room between a light and the line to the next.
const GAP: f32 = 9.0;

/// The steps of something that takes several: a light each, green when done. The state belongs to the step it is at:
/// blue while it runs, amber or red where it stopped.
#[must_use = "add it with ui.add"]
pub struct Steps<'a> {
    base: Base<'a>,
    steps: &'a [&'a str],
    done: usize,
    has_names: bool,
}

impl<'a> Steps<'a> {
    /// The `steps` of `name`, the first `done` of them finished.
    pub fn new(name: &'a str, about: &'a str, steps: &'a [&'a str], done: usize) -> Self {
        Self {
            base: Base::new(name, about),
            steps,
            done,
            has_names: false,
        }
    }

    shared_builders!();

    /// Writes each step's name under its light.
    pub fn with_names(mut self) -> Self {
        self.has_names = true;
        self
    }

    /// The light of the step `index`.
    fn status(&self, index: usize) -> Status {
        match &self.base.state {
            state if state.is_dim() => Status::Off,
            _ if index < self.done => Status::Good,
            State::Busy { .. } if index == self.done => Status::Info,
            State::Warning { .. } if index == self.done => Status::Warn,
            State::Trouble { .. } if index == self.done => Status::Crit,
            _ => Status::Off,
        }
    }
}

impl Widget for Steps<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let widest = self
            .steps
            .iter()
            .map(|s| look.width(ui, s, Font::Note))
            .fold(0.0, f32::max);
        let pitch = if self.has_names {
            PITCH.max(widest + 12.0)
        } else {
            PITCH
        };
        let margin = if self.has_names {
            (widest / 2.0).max(12.0)
        } else {
            12.0
        };
        let between = self.steps.len().saturating_sub(1) as f32;
        let height = if self.has_names { 32.0 } else { 24.0 };
        let size = vec2(2.0 * margin + between * pitch, height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        if ui.is_rect_visible(rect) {
            let y = rect.top() + if self.has_names { 9.0 } else { 12.0 };
            for (index, name) in self.steps.iter().enumerate() {
                let at = pos2(rect.left() + margin + index as f32 * pitch, y);
                let status = self.status(index);
                look.status(ui.painter(), at, status, &self.base.state);
                if index + 1 < self.steps.len() {
                    let is_done = status == Status::Good;
                    let ink = if is_done {
                        look.t.colors.good
                    } else {
                        look.dim()
                    };
                    let line = [at + vec2(GAP, 0.0), at + vec2(pitch - GAP, 0.0)];
                    ui.painter().line_segment(line, Stroke::new(1.4, ink));
                }
                if self.has_names {
                    let ink = match status {
                        Status::Info | Status::Warn | Status::Crit => {
                            look.tone(&self.base.state).unwrap_or(look.quiet())
                        }
                        Status::Good => look.ink(),
                        Status::Off => look.quiet(),
                    };
                    let at = at + vec2(0.0, 15.0);
                    look.text(ui, at, Align2::CENTER_CENTER, name, (Font::Note, ink));
                }
            }
        }
        let said = match self.steps.get(self.done) {
            None => t!("steps-done"),
            Some(step) => t!(
                "steps-at",
                step = *step,
                done = self.done,
                all = self.steps.len()
            ),
        };
        self.base
            .finish(ui, response, Said::new(Role::ProgressIndicator, said))
    }
}
