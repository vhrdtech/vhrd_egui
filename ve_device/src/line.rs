//! A panel folded to one line.

use egui::accesskit::Role;
use egui::{Align, Align2, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use ve_dash::ReadingText;
use ve_i18n::t;
use ve_theme::segments::Picture;

use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_HEIGHT, Font, Look};
use crate::number::NOTHING;
use crate::{Lane, Number, State};

/// The height of a line.
const HEIGHT: f32 = 28.0;
/// Below this width the second fact goes.
const WITH_FACT: f32 = 560.0;
/// Below this width the lane goes too.
const WITH_LANE: f32 = 400.0;
/// Below this width the name goes too.
const WITH_NAME: f32 = 250.0;

/// A panel folded to one line of 28 points: its sign and name, its light, the lane of the last seconds, its value, a
/// second fact and the one control used most.
///
/// Lines under each other share their columns. When the room gets short first the second fact goes, then the lane, then
/// the name; the sign, the light, the value and the control stay. A click on the line itself is for opening the panel.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, on: bool, amps: Option<f64>, samples: &[f32]) {
/// use ve_device::{Kind, Lane, Number, PanelLine, WordSwitch, sign};
/// let line = PanelLine::new(sign::POWER, "Power", "Current to the device, the last 8 s", Number::amps(amps))
///     .lit(on)
///     .lane(Lane::new("", "").trace(Kind::Current, samples, 0.1))
///     .fact("no limit")
///     .show(ui, |ui| {
///         let width = ui.available_width();
///         WordSwitch::new("Plug VBUS", "", Some(on)).width(width).show(ui).wanted
///     });
/// if line.response.clicked() {
///     // open the panel
/// }
/// # }
/// ```
#[must_use = "draw it with `show`"]
pub struct PanelLine<'a> {
    base: Base<'a>,
    sign: Picture,
    is_first: bool,
    is_lit: bool,
    light: Option<State>,
    number: Number,
    number_state: Option<State>,
    lane: Option<Lane<'a>>,
    note: &'a str,
    fact: &'a str,
    fact_state: Option<State>,
}

/// What a [`PanelLine`] gives back.
pub struct LineShown<R> {
    /// What the control returned.
    pub inner: R,
    /// The line without its control.
    pub response: Response,
}

impl<'a> PanelLine<'a> {
    /// The line of the panel `name` with its one `number`; `about` says what the number and the lane are.
    pub fn new(sign: Picture, name: &'a str, about: &'a str, number: Number) -> Self {
        Self {
            base: Base::new(name, about),
            sign,
            is_first: false,
            is_lit: false,
            light: None,
            number,
            number_state: None,
            lane: None,
            note: "",
            fact: "",
            fact_state: None,
        }
    }

    shared_builders!();

    /// The line that stands for the whole device: its name is that of the device.
    pub fn for_device(mut self) -> Self {
        self.is_first = true;
        self
    }

    /// Whether the light is green while nothing is wrong.
    pub fn lit(mut self, lit: bool) -> Self {
        self.is_lit = lit;
        self
    }

    /// The light's own state, where it differs from the line's: the line is grey, its device gone.
    pub fn light(mut self, state: State) -> Self {
        self.light = Some(state);
        self
    }

    /// The state of the number alone: a voltage that is too high on a line that works.
    pub fn number_state(mut self, state: State) -> Self {
        self.number_state = Some(state);
        self
    }

    /// The last seconds, in the state of the line.
    pub fn lane(mut self, lane: Lane<'a>) -> Self {
        self.lane = Some(lane);
        self
    }

    /// Words in the lane's place, for a panel without one.
    pub fn note(mut self, note: &'a str) -> Self {
        self.note = note;
        self
    }

    /// A second fact: `cut at 2.00 A`.
    pub fn fact(mut self, fact: &'a str) -> Self {
        self.fact = fact;
        self
    }

    /// The state of the second fact, which gives it its colour: `over-current` in the red of trouble.
    pub fn fact_state(mut self, state: State) -> Self {
        self.fact_state = Some(state);
        self
    }

    /// Draws the line as wide as the room given. `control` adds the one control and has its room as the available
    /// width.
    pub fn show<R>(self, ui: &mut Ui, control: impl FnOnce(&mut Ui) -> R) -> LineShown<R> {
        let look = Look::of(ui);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
        let control_width = if width >= WITH_LANE { 112.0 } else { 98.0 };
        let place = Rect::from_min_size(
            pos2(rect.right() - control_width - 2.0, rect.top() + 2.0),
            vec2(control_width, CONTROL_HEIGHT),
        );
        let text = Rect::from_min_max(
            rect.min + vec2(2.0, 2.0),
            pos2(place.left() - 2.0, rect.bottom() - 1.0),
        );
        let id = ui.scope_id().with(("panel line", self.base.name));
        let response = ui.interact(text, id, Sense::click());
        let state = self.number_state.as_ref().unwrap_or(&self.base.state);
        let number = match state {
            State::Unread(_) => self.number.clone().unknown(),
            _ => self.number.clone(),
        }
        .written(ui, id);
        if ui.is_rect_visible(rect) {
            let line = Stroke::new(look.t.stroke.thin, look.t.colors.line);
            ui.painter().hline(rect.x_range(), rect.top() + 0.5, line);
            self.paint(ui, &look, rect, (place.left(), &number));
        }
        let builder = UiBuilder::new()
            .id_salt(("control", self.base.name))
            .max_rect(place)
            .layout(Layout::left_to_right(Align::Center));
        let inner = control(&mut ui.new_child(builder));
        let said = Said::new(Role::Button, number.to_string()).does(t!("line-does"));
        let response = self.base.finish_in(ui, response, said);
        LineShown { inner, response }
    }

    fn paint(&self, ui: &Ui, look: &Look, rect: Rect, (control, number): (f32, &ReadingText)) {
        let state = &self.base.state;
        let is_dim = state.is_dim();
        let (width, y) = (rect.width(), rect.center().y);
        let at = |x: f32| pos2(rect.left() + x, y);
        let has_name = width >= WITH_NAME;
        let ink = if is_dim { look.dim() } else { look.quiet() };
        look.sign(ui.painter(), at(18.0), self.sign, ink);
        if has_name {
            let font = if self.is_first {
                Font::Title
            } else {
                Font::Label
            };
            let ink = if is_dim { look.quiet() } else { look.ink() };
            let room = Rect::from_min_max(at(32.0) - vec2(0.0, 8.0), at(80.0) + vec2(0.0, 8.0));
            look.text_within(ui, room, Align2::LEFT_CENTER, self.base.name, (font, ink));
        }
        let light = self.light.as_ref().unwrap_or(state);
        look.light(
            ui.painter(),
            at(if has_name { 88.0 } else { 36.0 }),
            self.is_lit,
            light,
        );
        let number_end = if width >= WITH_FACT {
            rect.left() + 330.0
        } else {
            control - 34.0
        };
        self.paint_number(ui, look, pos2(number_end, y), number);
        if width >= WITH_LANE {
            let lane = Rect::from_min_max(
                pos2(rect.left() + 104.0, rect.top() + 5.0),
                pos2(number_end - 60.0, rect.top() + 23.0),
            );
            if let Some(lane_of) = &self.lane {
                lane_of.paint(ui, look, lane);
            } else {
                let quiet = (Font::Note, look.quiet());
                let note = match state {
                    State::Unread(_) if !self.note.is_empty() => NOTHING,
                    _ => self.note,
                };
                look.text_within(ui, lane, Align2::LEFT_CENTER, note, quiet);
            }
        }
        if width >= WITH_FACT {
            let state = self.fact_state.as_ref().unwrap_or(state);
            let ink = look
                .tone(state)
                .unwrap_or(if is_dim { look.quiet() } else { look.soft() });
            let room = Rect::from_min_max(at(368.0) - vec2(0.0, 8.0), pos2(control - 8.0, y + 8.0));
            look.text_within(ui, room, Align2::LEFT_CENTER, self.fact, (Font::Word, ink));
        }
    }

    /// The digits end at `end`, the unit starts after them, on every line at the same place.
    fn paint_number(&self, ui: &Ui, look: &Look, end: egui::Pos2, number: &ReadingText) {
        let state = self.number_state.as_ref().unwrap_or(&self.base.state);
        let ink = match state {
            State::Busy { .. } => look.ink(),
            state if state.is_dim() => look.quiet(),
            state => look.tone(state).unwrap_or(look.ink()),
        };
        look.text(
            ui,
            end,
            Align2::RIGHT_CENTER,
            number.digits(),
            (Font::Number, ink),
        );
        let unit = end + vec2(5.0, 0.0);
        look.text(
            ui,
            unit,
            Align2::LEFT_CENTER,
            number.unit(),
            (Font::Word, look.quiet()),
        );
    }
}
