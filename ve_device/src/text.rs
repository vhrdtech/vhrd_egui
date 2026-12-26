//! A text the device keeps.

use egui::accesskit::Role;
use egui::{Align2, Rect, Sense, Stroke, Ui, pos2, vec2};
use ve_i18n::t;
use ve_theme::props::TextField;

use crate::asked::Asked;
use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_HEIGHT, CONTROL_WIDTH, Font, Look, SIGN};
use crate::number::NOTHING;
use crate::{State, sign};

/// A text the device keeps: a click edits it, Enter or a click elsewhere asks the device to keep it, Escape takes it
/// back.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, name: &str) {
/// use ve_device::TextEntry;
/// let asked = TextEntry::new("Name", "Up to 12 letters, kept in the dongle", name).show(ui);
/// if let Some(name) = asked.wanted {
///     // ask the device
/// }
/// # }
/// ```
pub struct TextEntry<'a> {
    base: Base<'a>,
    current: &'a str,
    width: f32,
    is_wrapped: bool,
}

impl<'a> TextEntry<'a> {
    /// The text `name` as the device last said; `about` says what it is for.
    pub fn new(name: &'a str, about: &'a str, current: &'a str) -> Self {
        Self {
            base: Base::new(name, about),
            current,
            width: CONTROL_WIDTH,
            is_wrapped: false,
        }
    }

    shared_builders!();

    /// The width; 96 points by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// A text longer than the width goes on in the next line, and the entry grows with it: for notes.
    pub fn wrapped(mut self) -> Self {
        self.is_wrapped = true;
        self
    }

    /// Draws it; the answer's `wanted` is the text to keep.
    pub fn show(self, ui: &mut Ui) -> Asked<String> {
        let look = Look::of(ui);
        let mut wanted = None;
        let response = if self.base.is_usable(ui) {
            let field = self.edit(ui, &look);
            wanted = field.committed;
            field.response
        } else {
            self.still(ui, &look)
        };
        let state = &self.base.state;
        if matches!(state, State::Warning { .. } | State::Trouble { .. }) {
            let at = pos2(
                response.rect.right() - SIGN / 2.0 - 3.0,
                response.rect.center().y,
            );
            look.sign(
                ui.painter(),
                at,
                sign::WARN,
                look.tone(state).unwrap_or(look.ink()),
            );
        }
        let said = match state {
            State::Unread(_) => NOTHING,
            _ => self.current,
        };
        let said = Said::new(Role::TextInput, said).does(t!("text-does"));
        let response = self.base.finish(ui, response, said);
        Asked {
            wanted,
            held: None,
            response,
        }
    }

    fn edit(&self, ui: &mut Ui, look: &Look) -> ve_theme::props::TextFieldResponse {
        let state = &self.base.state;
        ui.scope(|ui| {
            let edge = Stroke::new(
                look.t.stroke.thin,
                look.tone(state).unwrap_or(look.edge(state)),
            );
            let font = look.font(ui, Font::Word);
            let style = ui.style_mut();
            style.override_font_id = Some(font);
            style.spacing.interact_size.y = CONTROL_HEIGHT;
            let widgets = &mut style.visuals.widgets;
            for visuals in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                visuals.bg_stroke = edge;
                visuals.corner_radius = look.t.radius.m.into();
                visuals.expansion = 0.0;
            }
            if let State::Trouble { .. } = state {
                style.visuals.override_text_color = Some(look.t.colors.crit);
            }
            let field = TextField::new(self.current);
            let field = if self.is_wrapped {
                field.wrapped()
            } else {
                field
            };
            field
                .id_salt(self.base.name)
                .width(self.width)
                .height(CONTROL_HEIGHT)
                .fill(look.well())
                // the keyboard's outline is the one of every part, around the field
                .focus_edge(edge.color)
                .without_tooltip()
                .show(ui)
        })
        .inner
    }

    /// The field while it cannot be edited.
    fn still(&self, ui: &mut Ui, look: &Look) -> egui::Response {
        let state = &self.base.state;
        let is_busy = matches!(state, State::Busy { .. });
        let shown = match state {
            State::Unread(_) => NOTHING,
            _ => self.current,
        };
        let ink = if state.is_dim() {
            look.quiet()
        } else {
            look.ink()
        };
        let lines = self.is_wrapped.then(|| {
            // as in the field: beside its margins, whether work is under way or not
            let width = self.width - 2.0 * f32::from(look.t.space.m as i8);
            let font = look.font(ui, Font::Word);
            ui.painter().layout(shown.to_owned(), font, ink, width)
        });
        let margins = 2.0 * f32::from(look.t.space.xs as i8);
        let height = lines
            .as_ref()
            .map_or(0.0, |lines| lines.size().y + margins)
            .max(CONTROL_HEIGHT);
        let size = vec2(self.width, height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter();
        look.plate(painter, rect, look.well(), look.edge(state));
        let mut text = rect.shrink2(vec2(8.0, 0.0));
        if is_busy {
            text.max.x -= 12.0;
        }
        if matches!(state, State::NotNow(_)) {
            let label = vec2(look.width(ui, shown, Font::Word), 14.0);
            let label = Rect::from_min_size(pos2(text.left(), rect.center().y - 7.0), label);
            look.hatch(painter, rect, &[label]);
        }
        match lines {
            Some(lines) => {
                let at = Align2::LEFT_CENTER.align_size_within_rect(lines.size(), text);
                painter.galley(at.min, lines, ink);
            }
            None => {
                look.text_within(ui, text, Align2::LEFT_CENTER, shown, (Font::Word, ink));
            }
        }
        if is_busy {
            let at = pos2(rect.right() - 12.0, rect.center().y);
            look.light(painter, at, false, state);
        }
        response
    }
}
