//! A device at a narrow edge: a strip of 64 points with a cell per value.

use egui::accesskit::Role;
use egui::{
    Align2, Color32, Frame, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget, pos2, vec2,
};
use ve_theme::segments::Picture;

use crate::asked::{Asked, asked_switch};
use crate::base::{Base, Said, shared_builders};
use crate::look::{Font, Look, SIGN};
use crate::number::NOTHING;
use crate::panel::PanelShown;
use crate::switch::{switch_does, switch_word};
use crate::{Kind, Lane, Number, State};

/// The strip's width.
const WIDTH: f32 = 64.0;

/// One device in 64 points: its name and light on top, under them a cell per value.
///
/// A cell with an edge can be clicked, one without only shows. Words here are short, the tooltip has the rest.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, on: bool, amps: Option<f64>) {
/// use ve_device::{Number, Strip, StripSwitch, StripValue};
/// let strip = Strip::new("board", "Portwright rev B").show(ui, |ui| {
///     let asked = StripSwitch::new("VBUS", "Power to the device", Some(on)).show(ui);
///     ui.add(StripValue::new("now", "Current to the device", Number::amps(amps)));
///     asked.wanted
/// });
/// if strip.response.clicked() {
///     // open the full panel
/// }
/// # }
/// ```
#[must_use = "draw it with `show`"]
pub struct Strip<'a> {
    base: Base<'a>,
}

impl<'a> Strip<'a> {
    /// The strip of the device `name`; `about` is its model.
    pub fn new(name: &'a str, about: &'a str) -> Self {
        Self {
            base: Base::new(name, about),
        }
    }

    shared_builders!();

    /// Draws it; `cells` adds the values under the name. The answer's `response` is the name cell: a click is for
    /// opening the full panel.
    pub fn show<R>(self, ui: &mut Ui, cells: impl FnOnce(&mut Ui) -> R) -> PanelShown<R> {
        let look = Look::of(ui);
        let c = &look.t.colors;
        let frame = Frame::new()
            .fill(c.surface)
            .stroke(Stroke::new(look.t.stroke.thin, c.line))
            .corner_radius(look.t.radius.l);
        let shown = frame.show(ui, |ui| {
            ui.push_id(("ve_device strip", self.base.name), |ui| {
                ui.set_width(WIDTH);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let response = self.name(ui, &look);
                    (cells(ui), response)
                })
                .inner
            })
            .inner
        });
        let (inner, response) = shown.inner;
        PanelShown {
            inner,
            action: None,
            response,
        }
    }

    fn name(&self, ui: &mut Ui, look: &Look) -> Response {
        let (rect, response) = cell(ui, 44.0, Sense::click());
        let state = &self.base.state;
        let is_away = !matches!(state, State::Ready | State::Warning { .. });
        let ink = if is_away { look.quiet() } else { look.ink() };
        let name = Rect::from_center_size(rect.center_top() + vec2(0.0, 14.0), vec2(56.0, 16.0));
        let font = (Font::Word, ink);
        look.text_within(ui, name, Align2::CENTER_CENTER, self.base.name, font);
        let at = rect.center_top() + vec2(0.0, 31.0);
        look.light(ui.painter(), at, true, state);
        hairline(ui, look, rect);
        let said = Said::new(Role::Button, state.word().unwrap_or_default());
        self.base.finish_in(ui, response, said)
    }
}

/// A value in a [`Strip`]: its name and unit over the number, with room for the last seconds under it.
#[must_use = "add it with ui.add"]
pub struct StripValue<'a> {
    base: Base<'a>,
    number: Number,
    lane: Option<Lane<'a>>,
}

impl<'a> StripValue<'a> {
    /// The value `name`, a short word: `now`; `about` says what is measured and where.
    pub fn new(name: &'a str, about: &'a str, number: Number) -> Self {
        Self {
            base: Base::new(name, about),
            number,
            lane: None,
        }
    }

    shared_builders!();

    /// The last seconds, 48 points wide.
    pub fn lane(mut self, lane: Lane<'a>) -> Self {
        self.lane = Some(lane);
        self
    }
}

impl Widget for StripValue<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let height = if self.lane.is_some() { 50.0 } else { 36.0 };
        let (rect, response) = cell(ui, height, Sense::hover());
        let state = &self.base.state;
        let number = match state {
            State::Unread(_) => self.number.unknown(),
            _ => self.number,
        }
        .written(ui, response.id);
        if ui.is_rect_visible(rect) {
            let at = |x: f32, y: f32| rect.min + vec2(x, y);
            let quiet = look.quiet();
            let tone = look.tone(state);
            let name = (Font::Note, quiet);
            look.text(ui, at(8.0, 10.0), Align2::LEFT_CENTER, self.base.name, name);
            let unit = (Font::Tick, quiet);
            look.text(
                ui,
                at(56.0, 10.0),
                Align2::RIGHT_CENTER,
                number.unit(),
                unit,
            );
            let ink = tone.unwrap_or(if state.is_dim() { quiet } else { look.ink() });
            let digits = (Font::Number, ink);
            look.text(
                ui,
                at(56.0, 26.0),
                Align2::RIGHT_CENTER,
                number.digits(),
                digits,
            );
            if let Some(tone) = tone {
                // a sign as well as a colour: the number alone would only be red
                let edge = Rect::from_min_size(at(5.0, 3.0), vec2(54.0, 31.0));
                let line = Stroke::new(look.t.stroke.thin, tone);
                let radius = look.t.radius.s;
                ui.painter()
                    .rect_stroke(edge, radius, line, StrokeKind::Inside);
                look.text(
                    ui,
                    at(8.0, 26.0),
                    Align2::LEFT_CENTER,
                    "!",
                    (Font::Number, tone),
                );
            }
            if let Some(lane) = &self.lane {
                let place = Rect::from_min_size(at(8.0, 35.0), vec2(48.0, 10.0));
                lane.paint(ui, &look, place);
            }
            hairline(ui, &look, rect);
        }
        let said = Said::new(Role::Meter, number.to_string());
        self.base.finish_in(ui, response, said)
    }
}

/// A switch in a [`Strip`]: a name over a light and a word, or a sign and a word.
///
/// It shows what the device reported; a click only asks ([`Asked`]).
pub struct StripSwitch<'a> {
    base: Base<'a>,
    on: Option<bool>,
    words: Option<(&'a str, &'a str)>,
    kind: Option<Kind>,
}

impl<'a> StripSwitch<'a> {
    /// The switch `name`, `on` or off as the device last said, `None` where it does not say.
    pub fn new(name: &'a str, about: &'a str, on: Option<bool>) -> Self {
        Self {
            base: Base::new(name, about),
            on,
            words: None,
            kind: None,
        }
    }

    shared_builders!();

    /// The words while it is on and off, five letters at most; `on` and `off` by default.
    pub fn words(mut self, on: &'a str, off: &'a str) -> Self {
        self.words = Some((on, off));
        self
    }

    /// A lower cell with the sign and the colour of `kind` in place of the name and the light.
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Draws it; the answer's `wanted` is the position asked for.
    pub fn show(self, ui: &mut Ui) -> Asked<bool> {
        let look = Look::of(ui);
        let height = if self.kind.is_some() { 34.0 } else { 48.0 };
        let (rect, response) = cell(ui, height, self.base.sense(ui, Sense::click()));
        let state = &self.base.state;
        let is_on = self.on == Some(true);
        let word = match state {
            State::Unread(_) => NOTHING.to_owned(),
            _ => state
                .word()
                .map_or_else(|| switch_word(self.on, self.words), str::to_owned),
        };
        if ui.is_rect_visible(rect) {
            let word_width = look.width(ui, &word, Font::Word);
            if let Some(kind) = self.kind {
                let label = Rect::from_center_size(rect.center(), vec2(50.0, 16.0));
                boxed(ui, &look, rect, state, label);
                let is_live = is_on && !state.is_dim();
                let tone = look.tone(state);
                let live = tone.unwrap_or(if is_live {
                    kind.color(&look.t)
                } else {
                    look.dim()
                });
                let at = rect.left_center() + vec2(18.0, 0.0);
                look.sign(ui.painter(), at, kind.sign(), live);
                let ink = tone.unwrap_or(if is_live {
                    kind.ink(&look.t)
                } else {
                    look.quiet()
                });
                let at = rect.right_center() - vec2(8.0, 0.0);
                look.text(ui, at, Align2::RIGHT_CENTER, &word, (Font::Word, ink));
            } else {
                let label = Rect::from_min_max(
                    rect.min + vec2(8.0, 5.0),
                    pos2(rect.left() + 28.0 + word_width, rect.bottom() - 8.0),
                );
                boxed(ui, &look, rect, state, label);
                let at = rect.center_top() + vec2(0.0, 11.0);
                let name = (Font::Note, look.quiet());
                look.text(ui, at, Align2::CENTER_CENTER, self.base.name, name);
                let at = rect.min + vec2(16.0, 31.0);
                look.light(ui.painter(), at, is_on, state);
                let ink = look.light_ink(is_on, state);
                let at = rect.min + vec2(25.0, 31.0);
                look.text(ui, at, Align2::LEFT_CENTER, &word, (Font::Word, ink));
            }
        }
        let wanted = asked_switch(ui, &response, self.on);
        let said = Said::new(Role::Switch, word)
            .does(switch_does(self.on))
            .toggled(self.on);
        let response = self.base.finish_in(ui, response, said);
        Asked {
            wanted,
            held: None,
            response,
        }
    }
}

/// A button in a [`Strip`]: only a sign, its name is in the tooltip.
#[must_use = "add it with ui.add"]
pub struct StripButton<'a> {
    base: Base<'a>,
    sign: Picture,
}

impl<'a> StripButton<'a> {
    /// The button `name`; `about` says what a click does.
    pub fn new(sign: Picture, name: &'a str, about: &'a str) -> Self {
        Self {
            base: Base::new(name, about),
            sign,
        }
    }

    shared_builders!();
}

impl Widget for StripButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (rect, response) = cell(ui, 28.0, self.base.sense(ui, Sense::click()));
        let state = &self.base.state;
        let sign = Rect::from_center_size(rect.center(), egui::Vec2::splat(SIGN));
        boxed(ui, &look, rect, state, sign);
        look.progress(ui.painter(), rect.shrink2(vec2(4.0, 2.0)), state);
        let ink = look.tone(state).unwrap_or(if state.is_dim() {
            look.dim()
        } else {
            look.ink()
        });
        look.sign(ui.painter(), rect.center(), self.sign, ink);
        let said = Said::new(Role::Button, state.word().unwrap_or_default());
        self.base.finish_in(ui, response, said)
    }
}

/// What uses a line of the device, in a [`Strip`]: the sign and the colour of its kind and a word.
#[must_use = "add it with ui.add"]
pub struct StripTag<'a> {
    base: Base<'a>,
    kind: Kind,
    word: &'a str,
    is_used: bool,
}

impl<'a> StripTag<'a> {
    /// The line `name` of `kind`, free or off: `word` says which.
    pub fn new(name: &'a str, about: &'a str, kind: Kind, word: &'a str) -> Self {
        Self {
            base: Base::new(name, about),
            kind,
            word,
            is_used: false,
        }
    }

    shared_builders!();

    /// Something uses it: `word` says what, in the colour of the kind.
    pub fn used(mut self, used: bool) -> Self {
        self.is_used = used;
        self
    }
}

impl Widget for StripTag<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (rect, response) = cell(ui, 28.0, Sense::hover());
        let state = &self.base.state;
        let word = match state {
            State::Unread(_) => NOTHING,
            _ => state.word().unwrap_or(self.word),
        };
        let live = |used: Color32, idle: Color32| {
            look.tone(state)
                .unwrap_or(if self.is_used && !state.is_dim() {
                    used
                } else {
                    idle
                })
        };
        let at = rect.left_center() + vec2(18.0, 0.0);
        let mark = live(self.kind.color(&look.t), look.dim());
        look.sign(ui.painter(), at, self.kind.sign(), mark);
        let at = rect.right_center() - vec2(8.0, 0.0);
        look.text(
            ui,
            at,
            Align2::RIGHT_CENTER,
            word,
            (Font::Word, live(self.kind.ink(&look.t), look.quiet())),
        );
        hairline(ui, &look, rect);
        self.base
            .finish_in(ui, response, Said::new(Role::Status, word))
    }
}

/// A cell over the strip's width; what is painted for the pointer stays inside it.
fn cell(ui: &mut Ui, height: f32, sense: Sense) -> (Rect, Response) {
    let (rect, mut response) = ui.allocate_exact_size(vec2(WIDTH, height), sense);
    response.rect = rect.shrink2(vec2(4.0, 2.0));
    (rect, response)
}

/// The plate of a cell that can be clicked, hatched around `label` while it cannot.
fn boxed(ui: &Ui, look: &Look, cell: Rect, state: &State, label: Rect) {
    let rect = cell.shrink2(vec2(4.0, 2.0));
    look.plate(ui.painter(), rect, look.well(), look.edge(state));
    if matches!(state, State::NotNow(_)) {
        look.hatch(ui.painter(), rect, &[label]);
    }
}

/// The short line under a cell that only shows.
fn hairline(ui: &Ui, look: &Look, cell: Rect) {
    let line = Stroke::new(look.t.stroke.thin, look.t.colors.line);
    let x = cell.shrink2(vec2(10.0, 0.0)).x_range();
    ui.painter().hline(x, cell.bottom() - 0.5, line);
}
