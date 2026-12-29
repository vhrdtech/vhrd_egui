//! [`Dialog`]: the one modal layer (THM-53). A question the work cannot go on without shows over the window, takes
//! the keyboard, and closes with a typed answer: a button's, or [`DialogOutcome::Dismissed`] on Escape or a click
//! outside.

use std::fmt::Debug;
use std::hash::Hash;

use egui::{Id, Key, Modal, Ui};

use crate::{ActionButton, Tokens};

/// The width a [`Dialog`] has unless [`Dialog::width`] says another, in points.
pub const DIALOG_WIDTH: f32 = 380.0;

/// How a [`Dialog`] closed this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogOutcome<A> {
    /// A button was clicked, or Enter took the primary one or the one that takes Enter: its answer.
    Answer(A),
    /// Escape or a click outside: no answer.
    Dismissed,
}

/// The buttons of a [`Dialog`], each with the answer its click gives, in a row at the dialog's foot.
pub struct Answers<A> {
    buttons: Vec<(ActionButton, A)>,
}

impl<A> Answers<A> {
    /// Adds `button` after the ones before it, left to right; a click on it answers `answer`. One that is
    /// primary or [takes Enter](ActionButton::takes_enter), and is on, also answers on Enter, while no field holds the
    /// keyboard.
    pub fn button(&mut self, button: ActionButton, answer: A) {
        self.buttons.push((button, answer));
    }
}

/// A modal dialog (THM-53): the title, the caller's body, and a row of [`ActionButton`]s, each giving a typed answer.
///
/// - It shows over the window through egui's modal layer: a scrim (the `scrim` token) covers the rest, which takes
///   no click or key until it closes.
/// - Escape or a click on the scrim dismisses it; Enter answers with the first button that is on and primary or
///   [takes Enter](ActionButton::takes_enter), unless a field still holds the keyboard (a single-line field lets go
///   on Enter, so Enter there answers too).
/// - It is open while the caller shows it each frame: [`Dialog::show`] returns `None` while nothing answered, and
///   the caller stops showing it once it returned an outcome.
/// - The buttons follow [`ActionButton`]: each says on hover what it does, or why it is off.
///
/// ```ignore
/// let asked = Dialog::new("import", "Import take-3.wav").show(ctx, |ui, answers| {
///     ui.radio_value(&mut onto, Onto::New, "New track");
///     answers.button(ActionButton::new("Don't import", "Leaves the file unread"), Import::Skip);
///     answers.button(ActionButton::new("Import", "Reads the file").primary().disabled_because(why), Import::Go);
/// });
/// match asked {
///     Some(DialogOutcome::Answer(Import::Go)) => import(onto),
///     Some(DialogOutcome::Answer(Import::Skip) | DialogOutcome::Dismissed) => close(),
///     None => {}
/// }
/// ```
#[must_use = "a Dialog does nothing until shown"]
pub struct Dialog {
    id: Id,
    title: String,
    width: f32,
}

impl Dialog {
    /// A dialog headed `title`; `id_salt` tells it apart from the other dialogs of the app.
    pub fn new(id_salt: impl Hash + Debug, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(id_salt),
            title: title.into(),
            width: DIALOG_WIDTH,
        }
    }

    /// Its width in points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Shows the dialog over the window for this frame: `body` draws what it asks and adds its buttons. Returns how
    /// it closed this frame, `None` while it stays open.
    pub fn show<A>(
        self,
        ctx: &egui::Context,
        body: impl FnOnce(&mut Ui, &mut Answers<A>),
    ) -> Option<DialogOutcome<A>> {
        let theme = ctx.theme();
        let scrim = Tokens::of(ctx, theme).colors.scrim;
        let modal = Modal::new(self.id).backdrop_color(scrim).show(ctx, |ui| {
            ui.set_width(self.width);
            let space = Tokens::of_ui(ui).space;
            ui.heading(&self.title);
            ui.add_space(space.m);
            let mut answers = Answers {
                buttons: Vec::new(),
            };
            body(ui, &mut answers);
            ui.add_space(space.l);
            buttons(ui, answers)
        });
        if let Some(answer) = modal.inner {
            return Some(DialogOutcome::Answer(answer));
        }
        modal.should_close().then_some(DialogOutcome::Dismissed)
    }
}

/// Draws `answers`' buttons right-aligned in the order given; the answer of the one clicked, or of the one Enter
/// takes.
fn buttons<A>(ui: &mut Ui, answers: Answers<A>) -> Option<A> {
    let enter = ui.memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(Key::Enter));
    let mut clicked = None;
    egui::Sides::new().show(
        ui,
        |_| {},
        |ui| {
            // The right side lays out right to left: the last button given goes first.
            for (at, (button, _)) in answers.buttons.iter().enumerate().rev() {
                if ui.add(button.clone()).clicked() {
                    clicked = Some(at);
                }
            }
        },
    );
    let entered = enter
        .then(|| {
            answers
                .buttons
                .iter()
                .position(|(button, _)| button.answers_enter())
        })
        .flatten();
    let at = clicked.or(entered)?;
    answers
        .buttons
        .into_iter()
        .nth(at)
        .map(|(_, answer)| answer)
}
