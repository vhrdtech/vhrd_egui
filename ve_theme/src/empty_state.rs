//! [`EmptyState`]: what a view says while it has nothing to show, and the ways to fill it (THM-47).

use egui::{Align, Button, Layout, Response, RichText, Ui, UiBuilder, vec2};

use crate::Tokens;

/// The widest the text and the buttons grow, in points.
pub const EMPTY_STATE_WIDTH_MAX: f32 = 420.0;
/// How far down the view the content starts, as a share of its height.
const TOP_SHARE: f32 = 0.22;

/// One way to fill an empty view: a button with its help on hover, or disabled with the reason under it.
#[derive(Clone, Debug)]
pub struct EmptyAction {
    id: String,
    label: String,
    help: String,
    disabled_because: Option<String>,
}

impl EmptyAction {
    /// An action that comes back as `id` when clicked; `help` says on hover what a click does.
    pub fn new(id: impl Into<String>, label: impl Into<String>, help: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            help: help.into(),
            disabled_because: None,
        }
    }

    /// Off: greyed, with `why` (what is missing and what would enable it) under the button and on hover.
    pub fn disabled_because(mut self, why: impl Into<String>) -> Self {
        self.disabled_because = Some(why.into());
        self
    }
}

/// A view with nothing to show: a title, a line saying what will appear, and the actions that fill it.
///
/// - The content sits centred, a fifth down the view, at most [`EMPTY_STATE_WIDTH_MAX`] wide.
/// - An action that cannot run yet stays visible, disabled, with its reason under it (the ui guide: all
///   options stay visible).
///
/// ```ignore
/// let out = EmptyState::new("No session yet")
///     .text("Buses and signals of a device or a capture show here.")
///     .action(EmptyAction::new("connect", "Connect a device", "List devices on USB"))
///     .action(EmptyAction::new("demo", "Try the demo", "A recorded session").disabled_because("Not built yet"))
///     .show(ui);
/// if let Some(id) = out.clicked { run(&id); }
/// ```
#[derive(Clone, Debug)]
pub struct EmptyState {
    title: String,
    text: Option<String>,
    actions: Vec<EmptyAction>,
}

/// What an [`EmptyState`] did this frame.
#[derive(Debug)]
#[must_use = "read `clicked`: the empty state only reports it"]
pub struct EmptyStateResponse {
    /// The id of the action clicked this frame.
    pub clicked: Option<String>,
}

impl EmptyState {
    /// An empty state headed `title`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: None,
            actions: Vec::new(),
        }
    }

    /// The line under the title: what will show here, and how it gets here.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// An action, after those added before.
    pub fn action(mut self, action: EmptyAction) -> Self {
        self.actions.push(action);
        self
    }

    /// Draw into the room `ui` has left.
    pub fn show(self, ui: &mut Ui) -> EmptyStateResponse {
        let t = Tokens::of_ui(ui);
        let room = ui.available_rect_before_wrap();
        let width = room.width().min(EMPTY_STATE_WIDTH_MAX);
        let mut clicked = None;
        let builder = UiBuilder::new()
            .max_rect(room)
            .layout(Layout::top_down(Align::Center));
        ui.scope_builder(builder, |ui| {
            ui.add_space((room.height() * TOP_SHARE).max(t.space.l));
            ui.set_max_width(width);
            ui.label(
                RichText::new(&self.title)
                    .font(t.type_scale.title.font_id())
                    .color(t.colors.title),
            );
            if let Some(text) = &self.text {
                ui.add_space(t.space.s);
                ui.label(RichText::new(text).color(t.colors.text_muted));
            }
            if !self.actions.is_empty() {
                ui.add_space(t.space.l);
            }
            for action in &self.actions {
                if action_ui(ui, &t, action).clicked() {
                    clicked = Some(action.id.clone());
                }
                ui.add_space(t.space.m);
            }
        });
        EmptyStateResponse { clicked }
    }
}

/// One action's button, and its reason under it while it is off.
fn action_ui(ui: &mut Ui, t: &Tokens, action: &EmptyAction) -> Response {
    let button = Button::new(&action.label).min_size(vec2(ui.max_rect().width(), t.chrome.row));
    let enabled = action.disabled_because.is_none();
    let response = ui.add_enabled(enabled, button);
    let response = crate::Tip::new(&action.label)
        .text(&action.help)
        .off_because(action.disabled_because.as_deref())
        .show(response);
    let Some(why) = &action.disabled_because else {
        return response;
    };
    ui.add_space(t.space.xs);
    ui.label(
        RichText::new(why)
            .font(t.type_scale.caption.font_id())
            .color(t.colors.text_muted),
    );
    response
}
