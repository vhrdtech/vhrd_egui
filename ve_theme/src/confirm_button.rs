//! [`ConfirmButton`]: a button that asks in place before it throws work away (THM-51).
//!
//! The first click arms it: the button gives way, in the same spot, to the question, a Cancel and the confirm. No
//! popup covers the work. Its armed state lives in egui's memory under its id, so the caller keeps none.

use std::fmt::Debug;
use std::hash::Hash;

use egui::{Id, Key, Modifiers, Response, Ui, WidgetText};

use crate::{ActionButton, Tone, UiExt as _};

/// A two-step button for an action that throws work away (THM-51): "Remove…" turns, in place, into the question,
/// "Cancel" and "Confirm remove".
///
/// - The first click arms it. Armed, it shows the question in plain words (what will be lost), a plain Cancel and
///   the confirm in the crit tone: never filled, never the prominent one, so a click without reading lands on
///   nothing destructive (ux-guide: "a destructive one never stands out").
/// - Cancel or Escape disarms it. Confirming disarms it and reports [`ConfirmResponse::confirmed`] for that frame.
/// - Armed from the keyboard, the focus moves to Cancel, so a second Enter does not confirm.
/// - [`disabled_because`](ConfirmButton::disabled_because) turns it off with the reason, as an [`ActionButton`];
///   an armed button that goes off disarms.
/// - The armed state is transient, kept in egui's memory under `id_salt` in the parent `Ui`'s id: give each
///   button its own salt (the row's key), never stored by the caller, never saved.
///
/// ```ignore
/// let asked = ConfirmButton::new(("remove", name), "Remove…", "Takes this role out of the session")
///     .question(format!("Remove {name}? Its device gets a new role when it comes back."))
///     .confirm("Confirm remove", "Takes this role out of the session")
///     .disabled_because(busy.then_some("The last command for this role is still on its way"))
///     .show(ui);
/// if asked.confirmed {
///     remove(name);
/// }
/// ```
#[must_use = "a ConfirmButton does nothing until shown"]
pub struct ConfirmButton {
    id_salt: Id,
    text: String,
    tooltip: WidgetText,
    question: Option<String>,
    confirm: String,
    confirm_tooltip: Option<WidgetText>,
    disabled_because: Option<String>,
}

/// What a [`ConfirmButton`] did this frame.
#[derive(Clone, Debug)]
#[must_use = "read `confirmed`: the button only reports it"]
pub struct ConfirmResponse {
    /// The confirm was clicked this frame: run the action now.
    pub confirmed: bool,
    /// It shows the question, Cancel and the confirm after this frame.
    pub armed: bool,
    /// The button this frame (armed: the confirm), for `ve_basics::hover_link` with the thing it acts on.
    pub response: Response,
}

/// The label of the button that disarms an armed [`ConfirmButton`].
pub const CONFIRM_CANCEL: &str = "Cancel";

impl ConfirmButton {
    /// A button labelled `text` (a verb ending in "…": "Remove…"), whose `tooltip` says what confirming will do;
    /// `id_salt` tells it apart from the other confirm buttons of the same `Ui`.
    pub fn new(
        id_salt: impl Hash + Debug,
        text: impl Into<String>,
        tooltip: impl Into<WidgetText>,
    ) -> Self {
        Self {
            id_salt: Id::unique(id_salt),
            text: text.into(),
            tooltip: tooltip.into(),
            question: None,
            confirm: "Confirm".to_owned(),
            confirm_tooltip: None,
            disabled_because: None,
        }
    }

    /// The question shown while armed, in plain words: what will be lost ("Remove bench-psu? Its traces stay").
    /// Without one, the text without its "…" and a question mark.
    pub fn question(mut self, question: impl Into<String>) -> Self {
        self.question = Some(question.into());
        self
    }

    /// The confirm's label (default "Confirm") and what it does on hover (default the question).
    pub fn confirm(mut self, text: impl Into<String>, tooltip: impl Into<WidgetText>) -> Self {
        self.confirm = text.into();
        self.confirm_tooltip = Some(tooltip.into());
        self
    }

    /// Off while `why` is `Some`: what stops it and what would turn it on, shown on hover.
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.disabled_because = why.map(Into::into);
        self
    }

    /// Show it: the button, or armed, the question, Cancel and the confirm.
    pub fn show(self, ui: &mut Ui) -> ConfirmResponse {
        let id = ui.make_persistent_id(self.id_salt);
        let enabled = ui.is_enabled() && self.disabled_because.is_none();
        let mut armed = enabled && is_armed(ui, id);
        let mut confirmed = false;
        if armed && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            armed = false;
        }
        let response = if armed {
            let question = self
                .question
                .unwrap_or_else(|| default_question(&self.text));
            ui.muted_label(&question);
            let cancel = ui.add(ActionButton::new(
                CONFIRM_CANCEL,
                "Keeps everything as it is (Escape)",
            ));
            if take_focus(ui, id) {
                cancel.request_focus();
            }
            let tooltip = self.confirm_tooltip.unwrap_or_else(|| question.into());
            let confirm = ui.add(ActionButton::new(self.confirm, tooltip).tone(Tone::Crit));
            if cancel.clicked() {
                armed = false;
            } else if confirm.clicked() {
                armed = false;
                confirmed = true;
            }
            confirm
        } else {
            let button =
                ActionButton::new(self.text, self.tooltip).disabled_because(self.disabled_because);
            let response = ui.add(button);
            if response.clicked() {
                armed = true;
                let keyboard = response.has_focus();
                ui.data_mut(|d| d.insert_temp(focus_id(id), keyboard));
            }
            response
        };
        set_armed(ui, id, armed);
        ConfirmResponse {
            confirmed,
            armed,
            response,
        }
    }
}

/// "Remove…" asks "Remove?".
fn default_question(text: &str) -> String {
    format!("{}?", text.trim_end_matches(['…', '.']).trim_end())
}

fn is_armed(ui: &Ui, id: Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false)
}

fn set_armed(ui: &Ui, id: Id, armed: bool) {
    ui.data_mut(|d| {
        if armed {
            d.insert_temp(id, true);
        } else {
            d.remove::<bool>(id);
            d.remove::<bool>(focus_id(id));
        }
    });
}

fn focus_id(id: Id) -> Id {
    id.with("focus_cancel")
}

/// Whether the button was armed from the keyboard and Cancel has not taken the focus yet; true once.
fn take_focus(ui: &Ui, id: Id) -> bool {
    ui.data_mut(|d| d.remove_temp::<bool>(focus_id(id)))
        .unwrap_or(false)
}
