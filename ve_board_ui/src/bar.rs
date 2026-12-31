//! The tools of a board as a whole, to be put where the app likes: above it or into a tile's header.

use egui::Ui;
use ve_board::{Board, Change, Editor, Event, Where};
use ve_i18n::t;
use ve_theme::ActionButton;
use ve_theme::icons::ph;

use crate::{BoardView, tools, words};

impl BoardView {
    /// Edit and Done, undo and redo, back to the start, add and fill the gaps, in a row. Gives back what is different on
    /// the board.
    pub fn bar<D: Clone + PartialEq>(&mut self, ui: &mut Ui, editor: &mut Editor<D>) -> Vec<Event> {
        let mut events = Vec::new();
        ui.horizontal(|ui| {
            let switch = if self.is_editing() {
                ActionButton::new(t!("done"), t!("done.tooltip"))
            } else {
                ActionButton::new(t!("edit"), t!("edit.tooltip"))
            };
            if ui.add(switch).clicked() {
                self.set_editing(editor, !self.is_editing());
            }
            let in_use = (!self.is_editing()).then(|| t!("not-editing"));
            let icon = |glyph: &str, name: String, about: String, why: Option<String>| {
                ActionButton::icon(glyph, name, about).disabled_because(in_use.clone().or(why))
            };

            let deed = editor.undoes().map(|d| words::deed(editor, d));
            let why = deed.is_none().then(|| t!("undo.none"));
            let about = t!("undo.what", deed = deed.unwrap_or_default());
            if ui
                .add(icon(ph::ARROW_U_UP_LEFT, t!("undo"), about, why).key("Ctrl+Z"))
                .clicked()
            {
                events.extend(self.undo(editor));
            }
            let deed = editor.redoes().map(|d| words::deed(editor, d));
            let why = deed.is_none().then(|| t!("redo.none"));
            let about = t!("redo.what", deed = deed.unwrap_or_default());
            if ui
                .add(icon(ph::ARROW_U_UP_RIGHT, t!("redo"), about, why).key("Ctrl+Shift+Z"))
                .clicked()
            {
                events.extend(self.redo(editor));
            }
            let why = (!editor.differs()).then(|| t!("revert.none"));
            let revert = icon(
                ph::ARROW_COUNTER_CLOCKWISE,
                t!("revert"),
                t!("revert.tooltip"),
                why,
            );
            if ui.add(revert).clicked() {
                events.extend(editor.revert().unwrap_or_default());
            }
            let why = matches!(editor.board(), Board::Free(_)).then(|| t!("fill.free"));
            let fill = icon(ph::SQUARES_FOUR, t!("fill"), t!("fill.tooltip"), why);
            if ui.add(fill).clicked() {
                events.extend(self.change(ui, editor, &Change::FillGaps));
            }
            let add = ActionButton::new(format!("{} {}", ph::PLUS, t!("add")), t!("add.tooltip"));
            let add = ui.add(add.disabled_because(in_use.clone()));
            if self.is_editing()
                && let Some(kind) = tools::add_menu(&add, editor)
            {
                events.extend(self.change(ui, editor, &Change::add(kind, Where::FirstFree)));
            }
        });
        events
    }
}
