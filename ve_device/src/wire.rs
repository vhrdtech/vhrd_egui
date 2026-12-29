//! The path a device switches, drawn as its wires: a gap in the wire is the switch.

use egui::accesskit::Role;
use egui::{
    Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Widget, pos2, vec2,
};

use crate::asked::{Asked, asked_switch};
use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_WIDTH, Font, Look};
use crate::number::NOTHING;
use crate::switch::{switch_does, switch_word};
use crate::{Kind, Number, State};

/// The height of a [`wire_row`]: a caption, a number or an open contact over the wire, a light and a word under it.
const ROW_HEIGHT: f32 = 72.0;
/// The height of a switch that stands alone.
const SWITCH_HEIGHT: f32 = 52.0;
/// The wire's place, from the bottom of a part.
const UNDER_WIRE: f32 = 28.0;
/// The room of the number a wire starts from.
const FROM: f32 = 54.0;
/// The room of the contact in a switch.
const CONTACT: f32 = 44.0;
/// A contact's end.
const END_RADIUS: f32 = 3.5;

/// What a wire carries now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Power or a signal, live.
    Live,
    /// A signal of this kind, in the kind's colour.
    Carries(Kind),
    /// Nothing: behind an open switch, or free.
    Idle,
    /// Something wrong comes in here.
    Trouble,
}

impl Flow {
    fn color(self, look: &Look) -> Color32 {
        self.tint(&look.t)
    }

    /// Its colour in the theme of `tokens`, for a picture that draws its own wires.
    pub fn tint(self, tokens: &ve_theme::Tokens) -> Color32 {
        match self {
            Self::Live => tokens.colors.good,
            Self::Carries(kind) => kind.color(tokens),
            Self::Idle => tokens.colors.line_strong,
            Self::Trouble => tokens.colors.crit,
        }
    }
}

/// Lays the pieces of one path from left to right without a gap: [`Wire`], [`WireSwitch`], [`PlugEnd`].
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, on: bool, amps: Option<f64>) {
/// use ve_device::{Flow, Number, PlugEnd, Wire, WireSwitch, wire_row};
/// wire_row(ui, |ui| {
///     ui.add(Wire::new(Flow::Live).length(60.0).caption("computer"));
///     let asked = WireSwitch::new("Plug VBUS", "Power to the device", Some(on)).show(ui);
///     let after = if on { Flow::Live } else { Flow::Idle };
///     ui.add(Wire::new(after).length(120.0).number(&Number::amps(amps)).arrow());
///     ui.add(PlugEnd::new(after).caption("device"));
///     asked.wanted
/// });
/// # }
/// ```
pub fn wire_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.spacing_mut().interact_size.y = ROW_HEIGHT;
        ui.horizontal(add).inner
    })
    .inner
}

/// A piece of wire. As a widget it is one straight piece of a [`wire_row`]; a panel that draws its own path uses
/// [`Self::line`], [`Self::junction`] and [`Self::arrow_at`].
#[derive(Clone, Copy)]
#[must_use = "add it with ui.add, or draw it with `line`"]
pub struct Wire<'a> {
    flow: Flow,
    width: f32,
    length: f32,
    has_arrow: bool,
    has_junction: bool,
    caption: &'a str,
    number: Option<&'a Number>,
    from: Option<&'a Number>,
    state: Option<&'a State>,
}

impl<'a> Wire<'a> {
    /// A wire that carries `flow`.
    pub fn new(flow: Flow) -> Self {
        Self {
            flow,
            width: 3.0,
            length: 26.0,
            has_arrow: false,
            has_junction: false,
            caption: "",
            number: None,
            from: None,
            state: None,
        }
    }

    /// Thinner, for a signal beside the power.
    pub fn thin(mut self) -> Self {
        self.width = 2.0;
        self
    }

    /// Its length in a [`wire_row`], points.
    pub fn length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    /// An arrow near its right end: which way it flows.
    pub fn arrow(mut self) -> Self {
        self.has_arrow = true;
        self
    }

    /// A dot in its middle where another wire leaves it.
    pub fn with_junction(mut self) -> Self {
        self.has_junction = true;
        self
    }

    /// A quiet name over it.
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = caption;
        self
    }

    /// The number the panel is about, large over the wire.
    pub fn number(mut self, number: &'a Number) -> Self {
        self.number = Some(number);
        self
    }

    /// The number the wire starts from, left of it: the voltage that comes in. It takes 54 points of the length, and
    /// the caption stands over it.
    pub fn from(mut self, number: &'a Number) -> Self {
        self.from = Some(number);
        self
    }

    /// The state of its numbers: grey once the device is away, red where the voltage is wrong.
    pub fn state(mut self, state: &'a State) -> Self {
        self.state = Some(state);
        self
    }

    /// Draws the wire through `points`.
    pub fn line(&self, ui: &Ui, points: &[Pos2]) {
        let stroke = Stroke::new(self.width, self.flow.color(&Look::of(ui)));
        ui.painter().add(Shape::line(points.to_vec(), stroke));
    }

    /// Draws the dot where another wire leaves this one.
    pub fn junction(&self, ui: &Ui, at: Pos2) {
        let color = self.flow.color(&Look::of(ui));
        ui.painter().circle_filled(at, self.width + 0.5, color);
    }

    /// Draws the arrow of its direction, pointing right at `at`.
    pub fn arrow_at(&self, ui: &Ui, at: Pos2) {
        let stroke = Stroke::new(2.0, self.flow.color(&Look::of(ui)));
        let points = vec![at + vec2(-6.0, -5.0), at, at + vec2(-6.0, 5.0)];
        ui.painter().add(Shape::line(points, stroke));
    }
}

impl Widget for Wire<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response, y) = piece(ui, self.length, Sense::hover());
        if ui.is_rect_visible(rect) {
            let look = Look::of(ui);
            let ink = match self.state {
                Some(state) if state.is_dim() => look.quiet(),
                Some(state) => look.tone(state).unwrap_or(look.ink()),
                None => look.ink(),
            };
            let mut start = rect.left();
            if let Some(number) = self.from {
                let number = number.written(ui, response.id.with("from"));
                let at = pos2(start, y);
                let digits = look.text(
                    ui,
                    at,
                    Align2::LEFT_CENTER,
                    number.digits(),
                    (Font::Number, ink),
                );
                let unit = pos2(digits.right() + 3.0, y);
                look.text(
                    ui,
                    unit,
                    Align2::LEFT_CENTER,
                    number.unit(),
                    (Font::Word, look.quiet()),
                );
                let over = pos2(start, rect.top() + 7.0);
                look.text(
                    ui,
                    over,
                    Align2::LEFT_CENTER,
                    self.caption,
                    (Font::Note, look.quiet()),
                );
                start += FROM;
            } else {
                caption(ui, &look, rect, self.caption);
            }
            self.line(ui, &[pos2(start, y), pos2(rect.right(), y)]);
            if self.has_junction {
                self.junction(ui, pos2(rect.center().x, y));
            }
            if self.has_arrow && self.flow != Flow::Idle {
                self.arrow_at(ui, pos2(rect.right() - 24.0, y));
            }
            if let Some(number) = self.number {
                let number = number.written(ui, response.id.with("number"));
                let end = pos2(rect.right() - 74.0, y - 18.0);
                look.text(
                    ui,
                    end,
                    Align2::RIGHT_CENTER,
                    number.digits(),
                    (Font::Big, ink),
                );
                let unit = end + vec2(6.0, 4.0);
                look.text(
                    ui,
                    unit,
                    Align2::LEFT_CENTER,
                    number.unit(),
                    (Font::Number, look.quiet()),
                );
            }
        }
        response
    }
}

/// A plug or a connector at the end of a path.
#[must_use = "add it with ui.add"]
pub struct PlugEnd<'a> {
    flow: Flow,
    caption: &'a str,
    note: &'a str,
}

impl<'a> PlugEnd<'a> {
    /// The end of a path that carries `flow`.
    pub fn new(flow: Flow) -> Self {
        Self {
            flow,
            caption: "",
            note: "",
        }
    }

    /// What is there, over it.
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = caption;
        self
    }

    /// A word under it: `PD`.
    pub fn note(mut self, note: &'a str) -> Self {
        self.note = note;
        self
    }
}

impl Widget for PlugEnd<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response, y) = piece(ui, 38.0, Sense::hover());
        if ui.is_rect_visible(rect) {
            let look = Look::of(ui);
            let shell = Rect::from_center_size(pos2(rect.center().x, y), vec2(38.0, 26.0));
            let outline = Stroke::new(1.4, look.quiet());
            let fill = look.t.colors.surface_raised;
            ui.painter()
                .rect(shell, look.t.radius.l, fill, outline, StrokeKind::Inside);
            Wire::new(self.flow).line(ui, &[pos2(rect.left(), y), pos2(rect.left() + 12.0, y)]);
            caption(ui, &look, rect, self.caption);
            let at = pos2(rect.center().x, y + 21.0);
            look.text(
                ui,
                at,
                Align2::CENTER_CENTER,
                self.note,
                (Font::Note, look.quiet()),
            );
        }
        response
    }
}

/// A switch drawn as the gap in the wire it opens: closed the wire runs through, open the lever stands up.
///
/// It shows what the device reported; a click only asks ([`Asked`]).
pub struct WireSwitch<'a> {
    base: Base<'a>,
    closed: Option<bool>,
    words: Option<(&'a str, &'a str)>,
    kind: Option<Kind>,
    caption: &'a str,
    width: f32,
}

impl<'a> WireSwitch<'a> {
    /// The switch `name`, `closed` or open as the device last said, `None` where it does not say. `about` says what
    /// hangs behind it.
    pub fn new(name: &'a str, about: &'a str, closed: Option<bool>) -> Self {
        Self {
            base: Base::new(name, about),
            closed,
            words: None,
            kind: None,
            caption: "",
            width: CONTROL_WIDTH,
        }
    }

    shared_builders!();

    /// The words under it while it is closed and open; `on` and `off` by default.
    pub fn words(mut self, closed: &'a str, open: &'a str) -> Self {
        self.words = Some((closed, open));
        self
    }

    /// The wire carries a signal of this kind, in its colour; without it the wire is green while live.
    pub fn carries(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// A quiet name over it, in a [`wire_row`].
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = caption;
        self
    }

    /// The width with the wire on both sides; 96 points by default, 44 of them the contact.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(CONTACT + 2.0 * END_RADIUS);
        self
    }

    /// Draws it; the answer's `wanted` is the position asked for.
    pub fn show(self, ui: &mut Ui) -> Asked<bool> {
        let sense = self.base.sense(ui, Sense::click());
        let (rect, response, y) = piece(ui, self.width, sense);
        self.finish(ui, rect, response, y)
    }

    /// Draws it at a place of a path the panel lays out itself: `from` is the wire's left end. It takes no room in the
    /// layout.
    pub fn show_at(self, ui: &mut Ui, from: Pos2) -> Asked<bool> {
        let top = from.y - (SWITCH_HEIGHT - UNDER_WIRE);
        let rect = Rect::from_min_size(pos2(from.x, top), vec2(self.width, SWITCH_HEIGHT));
        let id = ui.scope_id().with(("wire switch", self.base.name));
        let response = ui.interact(rect, id, self.base.sense(ui, Sense::click()));
        self.finish(ui, rect, response, from.y)
    }

    fn finish(self, ui: &mut Ui, rect: Rect, response: Response, y: f32) -> Asked<bool> {
        let look = Look::of(ui);
        let state = &self.base.state;
        let word = match state {
            State::Unread(_) => NOTHING.to_owned(),
            _ => state
                .word()
                .map_or_else(|| switch_word(self.closed, self.words), str::to_owned),
        };
        if ui.is_rect_visible(rect) {
            let contact = Contact {
                state,
                closed: self.closed,
                kind: self.kind,
                is_fed: true,
                gap: CONTACT,
                wire: 3.0,
            };
            contact.paint(&look, ui.painter(), rect, pos2(rect.center().x, y));
            let is_closed = self.closed == Some(true);
            // the light keeps its place under the contact, so on and off do not move it; a long word starts earlier
            let is_long = look.width(ui, &word, Font::Word) > CONTACT;
            let left = rect.center().x - if is_long { 40.0 } else { 32.0 };
            let line = y + 18.0;
            look.light(ui.painter(), pos2(left + 4.0, line), is_closed, state);
            let ink = look.light_ink(is_closed, state);
            look.text(
                ui,
                pos2(left + 14.0, line),
                Align2::LEFT_CENTER,
                &word,
                (Font::Word, ink),
            );
            caption(ui, &look, rect, self.caption);
        }
        let wanted = asked_switch(ui, &response, self.closed);
        let said = Said::new(Role::Switch, word)
            .does(switch_does(self.closed))
            .toggled(self.closed);
        let response = self.base.finish(ui, response, said);
        Asked {
            wanted,
            held: None,
            response,
        }
    }
}

/// A contact and the wire on both sides of it.
struct Contact<'a> {
    state: &'a State,
    closed: Option<bool>,
    kind: Option<Kind>,
    /// The wire before it is live also while it is open.
    is_fed: bool,
    /// Between the two ends.
    gap: f32,
    /// The wire's width.
    wire: f32,
}

impl Contact<'_> {
    /// Draws it from `rect`'s left edge to its right one at the height `y`, the contact around `center`.
    fn paint(&self, look: &Look, painter: &egui::Painter, rect: Rect, center: Pos2) {
        let state = self.state;
        let y = center.y;
        let live = match self.kind {
            _ if state.is_dim() => look.quiet(),
            Some(kind) => kind.color(&look.t),
            None => look.t.colors.good,
        };
        let idle = look.t.colors.line_strong;
        let is_known = !matches!(state, State::Unread(_));
        let is_closed = is_known && self.closed == Some(true);
        let is_away = matches!(state, State::Unread(_) | State::Gone(_));
        let feed = if is_away || !(self.is_fed || is_closed) {
            idle
        } else {
            live
        };
        let tail = if is_closed && !state.is_dim() {
            live
        } else {
            idle
        };
        let (a, b) = (
            pos2(center.x - self.gap / 2.0, y),
            pos2(center.x + self.gap / 2.0, y),
        );
        let wire = |from: f32, to: f32, color| {
            painter.line_segment([pos2(from, y), pos2(to, y)], Stroke::new(self.wire, color));
        };
        wire(rect.left(), a.x - 3.0, feed);
        wire(b.x + 3.0, rect.right(), tail);
        let ring = Stroke::new(1.5, if is_closed { live } else { look.quiet() });
        for end in [a, b] {
            painter.circle(end, END_RADIUS, look.t.colors.surface, ring);
        }
        if is_closed {
            wire(a.x + 3.0, b.x - 3.0, live);
        } else if is_known && self.closed.is_some() {
            let lever = [a + vec2(3.0, -1.0), b + vec2(-5.0, -0.42 * self.gap)];
            painter.line_segment(lever, Stroke::new(2.2, look.soft()));
            for end in lever {
                painter.circle_filled(end, 1.1, look.soft());
            }
        } else {
            let gap = [a + vec2(5.0, 0.0), b - vec2(5.0, 0.0)];
            let dots = Shape::dashed_line(&gap, Stroke::new(2.0, look.dim()), 2.0, 5.0);
            painter.extend(dots);
        }
    }
}

/// A contact of its own in a well: a relay, the power pin of a header. It names itself, so it needs no [`row`](crate::row).
///
/// It shows what the device reported; a click only asks ([`Asked`]).
pub struct ContactBox<'a> {
    base: Base<'a>,
    closed: Option<bool>,
    words: Option<(&'a str, &'a str)>,
    place: &'a str,
    rating: &'a str,
    width: f32,
}

/// The size of a contact box: two of them and the space between fill a panel of 400 points.
const BOX: egui::Vec2 = vec2(182.0, 54.0);

impl<'a> ContactBox<'a> {
    /// The contact `name`, `closed` or open as the device last said, `None` where it does not say. `about` says what
    /// it switches and how much it stands.
    pub fn new(name: &'a str, about: &'a str, closed: Option<bool>) -> Self {
        Self {
            base: Base::new(name, about),
            closed,
            words: None,
            place: "",
            rating: "",
            width: BOX.x,
        }
    }

    shared_builders!();

    /// The words beside it while it is closed and open; `on` and `off` by default.
    pub fn words(mut self, closed: &'a str, open: &'a str) -> Self {
        self.words = Some((closed, open));
        self
    }

    /// Where it is on the device: `pins 11 and 12`.
    pub fn place(mut self, place: &'a str) -> Self {
        self.place = place;
        self
    }

    /// The most it takes: `60 V`.
    pub fn rating(mut self, rating: &'a str) -> Self {
        self.rating = rating;
        self
    }

    /// The width; 182 points by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Draws it; the answer's `wanted` is the position asked for.
    pub fn show(self, ui: &mut Ui) -> Asked<bool> {
        let look = Look::of(ui);
        let state = &self.base.state;
        let sense = self.base.sense(ui, Sense::click());
        let (rect, response) = ui.allocate_exact_size(vec2(self.width, BOX.y), sense);
        let word = match state {
            State::Unread(_) => NOTHING.to_owned(),
            _ => state
                .word()
                .map_or_else(|| switch_word(self.closed, self.words), str::to_owned),
        };
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            look.plate(
                painter,
                rect,
                look.well(),
                look.tone(state).unwrap_or(look.t.colors.line),
            );
            let (upper, y) = (rect.top() + 12.0, rect.top() + 38.0);
            let inner = Rect::from_min_max(
                pos2(rect.left() + 10.0, rect.top()),
                rect.max - vec2(10.0, 0.0),
            );
            let quiet = look.quiet();
            if matches!(state, State::NotNow(_)) {
                let words = Rect::from_min_max(
                    inner.left_top() + vec2(-2.0, 4.0),
                    pos2(inner.right() + 2.0, upper + 7.0),
                );
                let lower = Rect::from_min_max(
                    pos2(inner.left() + 74.0, y - 8.0),
                    pos2(inner.right() + 2.0, y + 8.0),
                );
                look.hatch(painter, rect, &[words, lower]);
            }
            let at = pos2(inner.left(), upper);
            look.text(
                ui,
                at,
                Align2::LEFT_CENTER,
                self.base.name,
                (Font::Label, look.soft()),
            );
            let at = pos2(inner.right(), upper);
            look.text(
                ui,
                at,
                Align2::RIGHT_CENTER,
                self.place,
                (Font::Tick, quiet),
            );
            let contact = Contact {
                state,
                closed: self.closed,
                kind: None,
                is_fed: false,
                gap: 34.0,
                wire: 2.4,
            };
            let wire = Rect::from_x_y_ranges(inner.left()..=inner.left() + 68.0, rect.y_range());
            contact.paint(&look, painter, wire, pos2(inner.left() + 33.0, y));
            let rating = look.text(
                ui,
                pos2(inner.right(), y),
                Align2::RIGHT_CENTER,
                self.rating,
                (Font::Word, quiet),
            );
            let text = Rect::from_min_max(
                pos2(inner.left() + 78.0, y - 8.0),
                pos2(rating.left() - 4.0, y + 8.0),
            );
            let ink = look.light_ink(self.closed == Some(true), state);
            look.text_within(ui, text, Align2::LEFT_CENTER, &word, (Font::Word, ink));
        }
        let wanted = asked_switch(ui, &response, self.closed);
        let said = Said::new(Role::Switch, word)
            .does(switch_does(self.closed))
            .toggled(self.closed);
        let response = self.base.finish_in(ui, response, said);
        Asked {
            wanted,
            held: None,
            response,
        }
    }
}

/// The room of one piece of a path, and the wire's height in it.
fn piece(ui: &mut Ui, width: f32, sense: Sense) -> (Rect, Response, f32) {
    let height = ui.spacing().interact_size.y.max(SWITCH_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    (rect, response, rect.bottom() - UNDER_WIRE)
}

/// The quiet name over a piece.
fn caption(ui: &Ui, look: &Look, rect: Rect, text: &str) {
    if !text.is_empty() {
        let at = rect.center_top() + vec2(0.0, 7.0);
        look.text(
            ui,
            at,
            Align2::CENTER_CENTER,
            text,
            (Font::Note, look.quiet()),
        );
    }
}
