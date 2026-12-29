//! A live number with its unit.

use egui::accesskit::Role;
use egui::{Align2, Response, Sense, Ui, Widget, pos2, vec2};
use ve_dash::steady_of;

use crate::base::{Base, Said, shared_builders};
use crate::look::{Font, Look, SIGN};
use crate::{Number, State, sign};

/// The room of the digits: seven of them and a sign.
const DIGITS_WIDTH: f32 = 62.0;
/// Between the digits and the unit.
const UNIT_GAP: f32 = 5.0;

/// A live number: the digits end at one line, the unit starts at the next, so nothing moves while it changes.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, volts: Option<f64>) {
/// use ve_device::{Number, Value};
/// ui.add(Value::new("Plug VBUS", "Voltage at the plug", Number::volts(volts)));
/// # }
/// ```
#[must_use = "add it with ui.add"]
pub struct Value<'a> {
    base: Base<'a>,
    number: Number,
    is_big: bool,
    is_quiet: bool,
    digits_width: f32,
}

impl<'a> Value<'a> {
    /// The value `name`; `about` says what is measured and where.
    pub fn new(name: &'a str, about: &'a str, number: Number) -> Self {
        Self {
            base: Base::new(name, about),
            number,
            is_big: false,
            is_quiet: false,
            digits_width: DIGITS_WIDTH,
        }
    }

    shared_builders!();

    /// The one number the panel is about, larger.
    pub fn big(mut self) -> Self {
        self.is_big = true;
        self.digits_width = self.digits_width.max(DIGITS_WIDTH * 1.7);
        self
    }

    /// Grey: a number that is only there to compare with, or `none`.
    pub fn quiet(mut self) -> Self {
        self.is_quiet = true;
        self
    }

    /// The room kept for the digits, points, where the default is not right for the value's range.
    pub fn digits_width(mut self, width: f32) -> Self {
        self.digits_width = width;
        self
    }
}

impl Widget for Value<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let number = match self.base.state {
            State::Unread(_) => self.number.unknown(),
            _ => self.number,
        };
        let (digits_font, unit_font) = if self.is_quiet {
            (Font::Word, Font::Word)
        } else if self.is_big {
            (Font::Big, Font::Number)
        } else {
            (Font::Number, Font::Word)
        };
        // a value and the limit on it have one name in one row, and each its own width
        let place = ui.scope_id().with((self.base.name, self.base.about));
        let number = number.written(ui, place);
        let measured = number.number_width(ui, &look.font(ui, digits_font));
        // steady for a text in a number's place, which has no width of its own to keep
        let digits_width = steady_of(ui, place, measured).max(self.digits_width);
        // the room of `mA` at least, so that the units of a column of values end alike
        let least = look.width(ui, "mA", unit_font);
        let unit_width = (number.unit_width(ui, &look.font(ui, unit_font))).max(least);
        // the sign's room is always there: a value in trouble must not push its neighbours
        let size = vec2(
            digits_width + UNIT_GAP + unit_width + SIGN,
            ui.spacing()
                .interact_size
                .y
                .max(if self.is_big { 28.0 } else { 20.0 }),
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        if ui.is_rect_visible(rect) {
            let ink = look
                .tone(&self.base.state)
                .filter(|_| !matches!(self.base.state, State::Busy { .. }));
            let digits_ink = ink.unwrap_or(match self.base.state {
                State::Gone(_) => look.quiet(),
                _ if self.is_quiet => look.quiet(),
                _ => look.ink(),
            });
            let end = pos2(rect.left() + digits_width, rect.center().y);
            look.text(
                ui,
                end,
                Align2::RIGHT_CENTER,
                number.digits(),
                (digits_font, digits_ink),
            );
            let unit_at = end + vec2(UNIT_GAP, if self.is_big { 3.0 } else { 0.0 });
            look.text(
                ui,
                unit_at,
                Align2::LEFT_CENTER,
                number.unit(),
                (unit_font, look.quiet()),
            );
            if let Some(ink) = ink {
                let at = pos2(rect.right() - SIGN / 2.0, end.y);
                look.sign(ui.painter(), at, sign::WARN, ink);
            }
        }
        self.base
            .finish(ui, response, Said::new(Role::Meter, number.to_string()))
    }
}
