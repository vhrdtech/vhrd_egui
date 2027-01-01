//! The panel itself: a card with its head, the sections in it, and the quiet line at its foot.

use egui::accesskit::Role;
use egui::text::LayoutJob;
use egui::{
    Align, Align2, Color32, Frame, Layout, Margin, Rect, Response, Sense, Shape, Stroke,
    TextFormat, Ui, UiBuilder, pos2, vec2,
};
use ve_i18n::t;
use ve_theme::segments::Picture;

use crate::State;
use crate::base::{Base, Said, shared_builders};
use crate::look::{Font, LIGHT, Look};

/// The height of the card's head.
const HEAD: f32 = 40.0;
/// The least height of its foot, there also while it says nothing: what it says later moves nothing.
const FOOT: f32 = 26.0;
/// The height of a section's head.
const SECTION_HEAD: f32 = 28.0;
/// A button in the card's head.
const ACTION: f32 = 26.0;
/// From the card's edge to what stands in it.
const PAD: f32 = 12.0;
/// From the card's edge to its signs.
const SIGN_AT: f32 = 18.0;
/// Where a section's name starts.
const NAME_AT: f32 = 32.0;
/// Between the parts under each other in a section.
const ROW_GAP: f32 = 2.0;

/// The card of one device panel: who the device is and how it stands, the sections, and a quiet line at the foot.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, on: bool) {
/// use ve_device::{PanelCard, Section, WordSwitch, row, sign};
/// let card = PanelCard::new("board", "Portwright rev B")
///     .action(sign::GEAR, "Device", "Opens the Device panel")
///     .not_here("SBU as USB", "Only the Plus hub has a port wired to SBU.")
///     .show(ui, |ui| {
///         Section::new(sign::PINS, "Header").show(ui, |ui| {
///             row(ui, "pull-ups", |ui| WordSwitch::new("Pull-ups", "", Some(on)).show(ui).wanted)
///         })
///     });
/// if card.action == Some(0) {
///     // open the Device panel
/// }
/// # let _ = card.inner;
/// # }
/// ```
#[must_use = "draw it with `show`"]
pub struct PanelCard<'a> {
    name: &'a str,
    what: &'a str,
    state: State,
    live: Option<&'a str>,
    mark: Option<Color32>,
    actions: Vec<Action<'a>>,
    note: Option<Note<'a>>,
    not_here: Vec<(&'a str, &'a str)>,
}

/// A button of the head.
struct Action<'a> {
    sign: Picture,
    name: &'a str,
    /// What a click does; nothing where it can do nothing now.
    about: &'a str,
    state: State,
    /// Whether what it switches is on, where it is a switch.
    is_on: Option<bool>,
}

/// What the foot says: the matter in its colour, then what follows from it.
#[derive(Clone, Copy)]
struct Note<'a> {
    tone: Tone,
    matter: &'a str,
    then: &'a str,
}

#[derive(Clone, Copy)]
enum Tone {
    Quiet,
    Warning,
    Trouble,
}

/// What a [`PanelCard`] gives back.
pub struct PanelShown<R> {
    /// What the body returned.
    pub inner: R,
    /// Which button of the head was clicked, counted in the order they were added.
    pub action: Option<usize>,
    /// The whole card.
    pub response: Response,
}

impl<'a> PanelCard<'a> {
    /// The card of the device `name`; `what` is its model.
    pub fn new(name: &'a str, what: &'a str) -> Self {
        Self {
            name,
            what,
            state: State::Ready,
            live: None,
            mark: None,
            actions: Vec::new(),
            note: None,
            not_here: Vec::new(),
        }
    }

    /// How the connection stands, as a light and a word: live by default, `State::busy("reading")` until the first
    /// answer, `State::trouble("gone 8 s", ..)` once the device left.
    pub fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    /// The word beside the green light; `live` by default.
    pub fn live_word(mut self, word: &'a str) -> Self {
        self.live = Some(word);
        self
    }

    /// The colour the device has on the timeline, as a mark before its name.
    pub fn mark(mut self, color: Color32) -> Self {
        self.mark = Some(color);
        self
    }

    /// A button of the head, right of the state; `about` says what a click does.
    pub fn action(mut self, sign: Picture, name: &'a str, about: &'a str) -> Self {
        self.actions.push(Action {
            sign,
            name,
            about,
            state: State::Ready,
            is_on: None,
        });
        self
    }

    /// A button of the head that switches something on and off; it is on now where `is_on`. The sign tells which.
    pub fn action_switch(
        mut self,
        sign: Picture,
        (name, about): (&'a str, &'a str),
        is_on: bool,
    ) -> Self {
        self.actions.push(Action {
            sign,
            name,
            about,
            state: State::Ready,
            is_on: Some(is_on),
        });
        self
    }

    /// A button of the head that cannot be used now; `why` says why and what helps. It keeps its place and its number
    /// among the others.
    pub fn action_off(mut self, sign: Picture, name: &'a str, why: &str) -> Self {
        self.actions.push(Action {
            sign,
            name,
            about: "",
            state: State::not_now(why),
            is_on: None,
        });
        self
    }

    /// A quiet word at the foot: `Reads the state of every part.`
    pub fn note(mut self, text: &'a str) -> Self {
        self.note = Some(Note {
            tone: Tone::Quiet,
            matter: "",
            then: text,
        });
        self
    }

    /// Something to look at, at the foot in amber: `matter` says it, `then` what follows or what helps.
    pub fn warning(mut self, matter: &'a str, then: &'a str) -> Self {
        self.note = Some(Note {
            tone: Tone::Warning,
            matter,
            then,
        });
        self
    }

    /// Something that went wrong, at the foot in the red of trouble: `matter` says it, `then` what follows or helps.
    pub fn trouble(mut self, matter: &'a str, then: &'a str) -> Self {
        self.note = Some(Note {
            tone: Tone::Trouble,
            matter,
            then,
        });
        self
    }

    /// What this device never offers, in one quiet line at the foot with `why` in its tooltip. What only is not
    /// possible now stays in its place as [`State::NotNow`].
    pub fn not_here(mut self, what: &'a str, why: &'a str) -> Self {
        self.not_here.push((what, why));
        self
    }

    /// Draws the card as wide as the room given; `body` adds its [`Section`]s and [`block`]s.
    pub fn show<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> PanelShown<R> {
        let look = Look::of(ui);
        let c = &look.t.colors;
        let frame = Frame::new()
            .fill(c.surface)
            .stroke(Stroke::new(look.t.stroke.thin, c.line))
            .corner_radius(look.t.radius.l);
        let shown = frame.show(ui, |ui| {
            ui.push_id(("ve_device panel", self.name), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(ui.available_width());
                let action = self.head(ui, &look);
                let inner = body(ui);
                self.foot(ui, &look);
                (inner, action)
            })
            .inner
        });
        let (inner, action) = shown.inner;
        PanelShown {
            inner,
            action,
            response: shown.response,
        }
    }

    fn head(&self, ui: &mut Ui, look: &Look) -> Option<usize> {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::hover());
        let mut clicked = None;
        let mut right = rect.right() - 8.0;
        for (index, action) in self.actions.iter().enumerate().rev() {
            let at = Rect::from_min_size(
                pos2(right - ACTION, rect.center().y - ACTION / 2.0),
                egui::Vec2::splat(ACTION),
            );
            if head_button(ui, look, at, action).clicked() {
                clicked = Some(index);
            }
            right = at.left() - 9.0;
        }
        let word = match &self.state {
            State::Ready => self
                .live
                .map_or_else(|| t!("panel-live"), ToOwned::to_owned),
            State::Gone(_) => t!("panel-gone"),
            State::Unread(_) => t!("panel-unread"),
            State::NotNow(_) => t!("panel-not-now"),
            state => state.word().unwrap_or_default().to_owned(),
        };
        let word_width = look.width(ui, &word, Font::Word);
        let light = Rect::from_min_max(
            pos2(right - word_width - LIGHT - 6.0, rect.center().y - 12.0),
            pos2(right, rect.center().y + 12.0),
        );
        // the device being away is trouble for the whole panel, not one value that went grey
        let state = match &self.state {
            State::Gone(why) => &State::trouble(word.as_str(), why),
            state => state,
        };
        let at = pos2(light.left() + LIGHT / 2.0, light.center().y);
        look.light(ui.painter(), at, true, state);
        let ink = look.light_ink(true, state);
        let at = light.right_center();
        look.text(ui, at, Align2::RIGHT_CENTER, &word, (Font::Word, ink));
        let base = Base {
            state: state.clone(),
            ..Base::new(self.name, self.what)
        };
        let response = ui.interact(light, ui.scope_id().with("state"), Sense::hover());
        base.tooltip(ui, response, Said::new(Role::Status, word));

        let mut left = rect.left() + 10.0;
        if let Some(mark) = self.mark {
            let at = Rect::from_min_size(pos2(left, rect.top() + 9.0), vec2(4.0, 22.0));
            ui.painter().rect_filled(at, 1.0, mark);
            left = at.right() + 9.0;
        }
        let line = |top: f32, height: f32| {
            Rect::from_min_max(
                pos2(left, rect.top() + top),
                pos2(light.left() - 8.0, rect.top() + top + height),
            )
        };
        let name = (Font::Title, look.ink());
        look.text_within(ui, line(5.0, 15.0), Align2::LEFT_CENTER, self.name, name);
        let what = (Font::Note, look.quiet());
        look.text_within(ui, line(20.0, 14.0), Align2::LEFT_CENTER, self.what, what);
        clicked
    }

    fn foot(&self, ui: &mut Ui, look: &Look) {
        let width = ui.available_width() - 2.0 * PAD;
        let mut job = self
            .note
            .map_or_else(LayoutJob::default, |note| note_job(ui, look, note));
        let never = self
            .not_here
            .iter()
            .map(|(what, _)| *what)
            .collect::<Vec<_>>()
            .join(", ");
        let never = (!never.is_empty()).then(|| t!("panel-not-here", what = never.as_str()));
        let never_width = never
            .as_ref()
            .map_or(0.0, |text| look.width(ui, text, Font::Note));
        let natural = ui.painter().layout_job(job.clone()).size().x;
        let is_beside = never.is_none() || natural + 16.0 + never_width <= width;
        job.wrap.max_width = width;
        let galley = ui.painter().layout_job(job);
        let line = 18.0;
        let text_height = galley.size().y.max(line);
        let never_height = if is_beside || natural == 0.0 {
            0.0
        } else {
            line
        };
        let height = (text_height + never_height + 8.0).max(FOOT);
        let size = vec2(ui.available_width(), height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        hairline(ui, look, rect);
        let text = galley.text().to_owned();
        let at = pos2(rect.left() + 10.0, rect.top() + 4.0 + (line - 14.0) / 2.0);
        ui.painter().galley(at, galley, look.quiet());
        if !text.is_empty() {
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
        }
        if let Some(never) = never {
            let at = Rect::from_min_size(
                pos2(
                    rect.right() - 10.0 - never_width,
                    rect.bottom() - 4.0 - line,
                ),
                vec2(never_width, line),
            );
            self.never(ui, look, at, &never);
        }
    }

    /// The line of what the device never offers, dotted underneath: it explains itself on hover.
    fn never(&self, ui: &Ui, look: &Look, rect: Rect, text: &str) {
        let target = rect.expand2(vec2(4.0, 3.0));
        let response = ui.interact(target, ui.scope_id().with("not here"), Sense::hover());
        let ink = if response.hovered() {
            look.ink()
        } else {
            look.quiet()
        };
        look.text(
            ui,
            rect.left_center(),
            Align2::LEFT_CENTER,
            text,
            (Font::Note, ink),
        );
        let y = rect.bottom() - 1.0;
        let line = [pos2(rect.left(), y), pos2(rect.right(), y)];
        ui.painter()
            .extend(Shape::dotted_line(&line, look.quiet(), 2.5, 0.6));
        let why = self
            .not_here
            .iter()
            .map(|(what, why)| format!("{what}: {why}"))
            .collect::<Vec<_>>()
            .join("\n");
        let _ = Base::new(text, &why).tooltip(ui, response, Said::new(Role::Note, ""));
    }
}

/// The matter in its colour and what follows, in one text that wraps.
fn note_job(ui: &Ui, look: &Look, note: Note<'_>) -> LayoutJob {
    let ink = match note.tone {
        Tone::Quiet => look.quiet(),
        Tone::Warning => look.t.colors.warn,
        Tone::Trouble => look.t.colors.crit,
    };
    let mut job = LayoutJob::default();
    let font = look.font(ui, Font::Note);
    if !note.matter.is_empty() {
        job.append(note.matter, 0.0, TextFormat::simple(font.clone(), ink));
        job.append(" ", 4.0, TextFormat::simple(font.clone(), look.quiet()));
    }
    job.append(note.then, 0.0, TextFormat::simple(font, look.quiet()));
    job
}

fn head_button(ui: &Ui, look: &Look, rect: Rect, action: &Action<'_>) -> Response {
    let base = Base {
        state: action.state.clone(),
        ..Base::new(action.name, action.about)
    };
    let response = ui.interact(
        rect,
        ui.scope_id().with(("action", action.name)),
        base.sense(ui, Sense::click()),
    );
    let ink = if !base.is_usable(ui) {
        look.dim()
    } else if response.hovered() || action.is_on == Some(true) {
        look.ink()
    } else {
        look.quiet()
    };
    look.sign(ui.painter(), rect.center(), action.sign, ink);
    // the ground of a part reaches past it: a button of the head stays inside its place
    let said = Said::new(Role::Button, "").toggled(action.is_on);
    base.finish_in(ui, response, said)
}

fn hairline(ui: &Ui, look: &Look, rect: Rect) {
    let line = Stroke::new(look.t.stroke.thin, look.t.colors.line);
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, line);
}

/// A part of a [`PanelCard`] without a head: what the panel is about, first under the card's own head.
pub fn block<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let look = Look::of(ui);
    let from = ui.cursor().min;
    hairline(
        ui,
        &look,
        Rect::from_min_size(from, vec2(ui.available_width(), 1.0)),
    );
    padded(ui, 6, body)
}

fn padded<R>(ui: &mut Ui, top: i8, body: impl FnOnce(&mut Ui) -> R) -> R {
    let margin = Margin {
        left: PAD as i8,
        right: PAD as i8,
        top,
        bottom: 6,
    };
    Frame::new()
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            body(ui)
        })
        .inner
}

/// A section of a [`PanelCard`]: a hairline, a sign, a name, and what belongs under them.
#[must_use = "draw it with `show`"]
pub struct Section<'a> {
    base: Base<'a>,
    sign: Picture,
    fact: &'a str,
    columns: &'a [(f32, Align, &'a str)],
}

impl<'a> Section<'a> {
    /// The section `name`; `sign` is that of the thing it is about.
    pub fn new(sign: Picture, name: &'a str) -> Self {
        Self {
            base: Base::new(name, ""),
            sign,
            fact: "",
            columns: &[],
        }
    }

    shared_builders!();

    /// A quiet fact after the name: `kept in the dongle`.
    pub fn fact(mut self, fact: &'a str) -> Self {
        self.fact = fact;
        self
    }

    /// Quiet names over the columns of its rows: how far from the left end of the rows, which side of the name is there,
    /// and the name.
    pub fn columns(mut self, columns: &'a [(f32, Align, &'a str)]) -> Self {
        self.columns = columns;
        self
    }

    /// Draws the head and `body` under it.
    pub fn show<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
        self.show_with(ui, |_| (), body).1
    }

    /// As [`Self::show`] with controls at the right end of the head; `beside` adds them from the right. Gives back
    /// what both returned.
    pub fn show_with<B, R>(
        self,
        ui: &mut Ui,
        beside: impl FnOnce(&mut Ui) -> B,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> (B, R) {
        let look = Look::of(ui);
        let size = vec2(ui.available_width(), SECTION_HEAD);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        hairline(ui, &look, rect);
        let y = rect.top() + 15.0;
        let right = Rect::from_min_max(
            pos2(rect.left() + NAME_AT, rect.top() + 2.0),
            pos2(rect.right() - 10.0, rect.bottom()),
        );
        let builder = UiBuilder::new()
            .id_salt(("beside", self.base.name))
            .max_rect(right)
            .layout(Layout::right_to_left(Align::Center));
        // a child of its own: the head's height stays, whatever stands in it
        let mut child = ui.new_child(builder);
        let shown = beside(&mut child);
        let free = child.min_rect().left() - 8.0;

        let sign_ink = look.tone(&self.base.state).unwrap_or(look.quiet());
        look.sign(
            ui.painter(),
            pos2(rect.left() + SIGN_AT, y),
            self.sign,
            sign_ink,
        );
        let within =
            |left: f32| Rect::from_min_max(pos2(left, y - 8.0), pos2(free.max(left), y + 8.0));
        let name = (Font::Label, look.soft());
        let at = within(rect.left() + NAME_AT);
        let drawn = look.text_within(ui, at, Align2::LEFT_CENTER, self.base.name, name);
        let fact = (Font::Note, look.quiet());
        look.text_within(
            ui,
            within(drawn.right() + 24.0),
            Align2::LEFT_CENTER,
            self.fact,
            fact,
        );
        for (x, side, column) in self.columns {
            let at = pos2(rect.left() + PAD + x, y);
            let side = Align2([*side, Align::Center]);
            look.text(ui, at, side, column, fact);
        }
        let title = Rect::from_min_max(
            pos2(rect.left(), rect.top() + 2.0),
            pos2(drawn.right(), rect.bottom()),
        );
        let response = ui.interact(
            title,
            ui.scope_id().with(("section", self.base.name)),
            Sense::hover(),
        );
        let said = Said::new(Role::Heading, self.base.state.word().unwrap_or(self.fact));
        if self.base.state.why().is_some() {
            let _ = self.base.tooltip(ui, response, said);
        } else {
            self.base.name_only(ui, &response, &said);
        }
        let inner = ui
            .push_id(("section body", self.base.name), |ui| padded(ui, 0, body))
            .inner;
        (shown, inner)
    }
}
