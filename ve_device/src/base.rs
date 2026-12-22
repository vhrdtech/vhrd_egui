//! What every part shares: its name, what it is about, its state, the ground under the pointer, the outline of the
//! keyboard and the tooltip.

use egui::accesskit::{Role, Toggled};
use egui::{
    EventFilter, Id, Key, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, WidgetType,
};
use ve_basics::hover_link_outline;
use ve_theme::Tokens;

use crate::State;
use crate::look::Look;

/// How far the pale ground and the outline reach past a part.
const REACH: Vec2 = egui::vec2(4.0, 3.0);
/// The pale ground under the pointer: this much of the text's ink.
const GROUND: f32 = 0.07;
/// A tooltip's widest line, points.
const TIP_WIDTH: f32 = 280.0;

/// How the parts inside [`show_as`] are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    /// As the pointer and the keyboard have it.
    #[default]
    AsIs,
    /// As if the pointer rested on them.
    Pointed,
    /// As if the keyboard were there.
    Focused,
}

/// Draws the parts in `body` as if pointed at or reached by keyboard, for a picture that shows every state at once.
pub fn show_as<R>(ui: &mut Ui, shown: Shown, body: impl FnOnce(&mut Ui) -> R) -> R {
    let slot = Id::new("ve_device::show_as");
    let before = ui.data(|d| d.get_temp::<Shown>(slot)).unwrap_or_default();
    ui.data_mut(|d| d.insert_temp(slot, shown));
    let out = body(ui);
    ui.data_mut(|d| d.insert_temp(slot, before));
    out
}

fn shown(ui: &Ui) -> Shown {
    ui.data(|d| d.get_temp(Id::new("ve_device::show_as")))
        .unwrap_or_default()
}

/// The fields every part has.
pub(crate) struct Base<'a> {
    pub name: &'a str,
    pub about: &'a str,
    pub state: State,
    pub link: Option<Id>,
}

impl<'a> Base<'a> {
    pub fn new(name: &'a str, about: &'a str) -> Self {
        Self {
            name,
            about,
            state: State::Ready,
            link: None,
        }
    }

    /// `sense` where the state takes input, else only the hover its tooltip needs.
    pub fn sense(&self, ui: &Ui, sense: Sense) -> Sense {
        if self.is_usable(ui) {
            sense
        } else {
            Sense::hover()
        }
    }

    pub fn is_usable(&self, ui: &Ui) -> bool {
        ui.is_enabled() && self.state.takes_input()
    }

    /// The ground, the outline, the tooltip and the name for a screen reader, after the part is painted.
    pub fn finish(&self, ui: &Ui, response: Response, said: Said) -> Response {
        let linked = self
            .link
            .is_some_and(|key| hover_link_outline(ui, key, &response, Stroke::NONE, 0));
        ground(ui, response.rect.expand2(REACH), &response, linked);
        self.tooltip(ui, response, said)
    }

    /// As [`Self::finish`] for a part whose target is its own size: the ground does not reach past it.
    pub fn finish_in(&self, ui: &Ui, response: Response, said: Said) -> Response {
        let linked = self
            .link
            .is_some_and(|key| hover_link_outline(ui, key, &response, Stroke::NONE, 0));
        ground(ui, response.rect, &response, linked);
        self.tooltip(ui, response, said)
    }

    /// The tooltip and the name for a screen reader alone, for a piece of a part.
    pub fn tooltip(&self, ui: &Ui, response: Response, said: Said) -> Response {
        self.name_only(ui, &response, &said);
        let does = said.does.as_deref().filter(|_| self.is_usable(ui));
        response.on_hover_ui(|ui| tip(ui, (self.name, &said.value), &self.lines(), does))
    }

    /// The name for a screen reader alone, where the text on screen says everything.
    pub fn name_only(&self, ui: &Ui, response: &Response, said: &Said) {
        let usable = self.is_usable(ui);
        // egui gives only what takes a click its place in the tree; a part that is off has one too
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Other, usable, self.name));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(said.role);
            node.set_label(self.name);
            if !said.value.is_empty() {
                node.set_value(said.value.clone());
            }
            if let Some(on) = said.toggled {
                node.set_toggled(if on { Toggled::True } else { Toggled::False });
            }
            if let Some(why) = self.state.why() {
                node.set_description(why);
            }
            if !usable && takes_input(said.role) {
                node.set_disabled();
            }
        });
    }

    /// The tooltip's middle: why it is so, else what it is about; both where the part still works.
    fn lines(&self) -> Vec<&str> {
        let why = self.state.why();
        let about = Some(self.about).filter(|a| !a.is_empty());
        if self.state.takes_input() {
            why.into_iter().chain(about).collect()
        } else {
            why.or(about).into_iter().collect()
        }
    }
}

/// Whether a part of `role` is there to be used, not only read.
fn takes_input(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::CheckBox
            | Role::RadioButton
            | Role::RadioGroup
            | Role::Slider
            | Role::Switch
            | Role::TextInput
    )
}

/// What a part tells the tooltip and a screen reader.
pub(crate) struct Said {
    pub role: Role,
    /// Its value or state in words: `on`, `5.077 V`.
    pub value: String,
    /// What a click or a drag does.
    pub does: Option<String>,
    pub toggled: Option<bool>,
}

impl Said {
    pub fn new(role: Role, value: impl Into<String>) -> Self {
        Self {
            role,
            value: value.into(),
            does: None,
            toggled: None,
        }
    }

    pub fn does(mut self, does: impl Into<String>) -> Self {
        self.does = Some(does.into());
        self
    }

    pub fn toggled(mut self, on: Option<bool>) -> Self {
        self.toggled = on;
        self
    }
}

/// The pale ground where the pointer or a linked value is, the thin red outline where the keyboard is.
pub(crate) fn ground(ui: &Ui, rect: Rect, response: &Response, linked: bool) {
    let look = Look::of(ui);
    let shown = shown(ui);
    if response.hovered() || linked || shown == Shown::Pointed {
        let fill = look.ink().gamma_multiply(GROUND);
        ui.painter().rect_filled(rect, look.t.radius.s, fill);
    }
    if response.has_focus() || shown == Shown::Focused {
        focus_outline(ui, rect, &look.t);
    }
}

fn focus_outline(ui: &Ui, rect: Rect, t: &Tokens) {
    let stroke = Stroke::new(t.stroke.medium, t.colors.focus);
    ui.painter()
        .rect_stroke(rect, t.radius.s, stroke, StrokeKind::Middle);
}

/// The tooltip of every part: its name and state, what that means, and below a line what a click does.
fn tip(ui: &mut Ui, (name, value): (&str, &str), lines: &[&str], does: Option<&str>) {
    let look = Look::of(ui);
    ui.set_max_width(TIP_WIDTH);
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).strong().color(look.ink()));
        if !value.is_empty() {
            let font = look.font(ui, crate::look::Font::Number);
            ui.label(RichText::new(value).font(font).color(look.ink()));
        }
    });
    for line in lines {
        ui.label(RichText::new(*line).size(12.0).color(look.soft()));
    }
    if let Some(does) = does {
        ui.separator();
        ui.label(RichText::new(does).size(11.0).color(look.quiet()));
    }
}

/// The steps the arrow keys ask for while `response` has the keyboard: right and up count one, left and down minus
/// one.
pub(crate) fn arrow_steps(ui: &Ui, response: &Response) -> f32 {
    if !response.has_focus() {
        return 0.0;
    }
    let arrows = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
    let presses = |key| ui.input(|i| i.num_presses(key)) as f32;
    presses(Key::ArrowRight) + presses(Key::ArrowUp)
        - presses(Key::ArrowLeft)
        - presses(Key::ArrowDown)
}

/// The builders every part has: `.state(..)` and `.link(..)`.
macro_rules! shared_builders {
    () => {
        /// The state it is in; at rest it is [`State::Ready`](crate::State::Ready).
        pub fn state(mut self, state: crate::State) -> Self {
            self.base.state = state;
            self
        }

        /// The value it stands for: everything with the same `key` lights up when one of them is pointed at.
        pub fn link(mut self, key: impl std::hash::Hash + std::fmt::Debug) -> Self {
            self.base.link = Some(egui::Id::new(key));
            self
        }
    };
}
pub(crate) use shared_builders;
