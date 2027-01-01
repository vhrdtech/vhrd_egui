//! What the hand and the keyboard asked for in one frame, done after every block is drawn.

use egui::{FocusDirection, Key, Modifiers, Response, Ui};
use ve_board::{BlockId, Board, Change, Direction, Editor, Place, Pt, Refusal};
use ve_i18n::t;

use super::{BoardResponse, BoardView};
use crate::tools::Act;
use crate::words;

/// What the blocks of one frame asked for.
pub(super) struct Asked<D> {
    pub(super) acts: Vec<Act<D>>,
    pub(super) step: Option<(BlockId, Direction, bool)>,
    pub(super) undo: Option<bool>,
    /// Tab, or with Shift `false`, was pressed on this block.
    pub(super) tab: Option<(BlockId, bool)>,
    /// The keyboard asked for the menu of this block.
    pub(super) menu: Option<BlockId>,
    pub(super) said: Option<String>,
}

impl<D> Asked<D> {
    pub(super) fn new() -> Self {
        Self {
            acts: Vec::new(),
            step: None,
            undo: None,
            tab: None,
            menu: None,
            said: None,
        }
    }
}

impl BoardView {
    pub(super) fn do_asked<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &mut Editor<D>,
        asked: Asked<D>,
        answer: &mut BoardResponse,
    ) {
        if let Some(text) = asked.said {
            self.say(ui, text);
        }
        for act in asked.acts {
            match act {
                Act::Settings(id) => self.ask_settings(ui, editor, id, answer),
                Act::Do(change) => self.do_change(ui, editor, &change, answer),
            }
        }
        if let Some((id, way, is_size)) = asked.step {
            match self.step(ui, editor, &id, way, is_size) {
                Ok(Some(change)) => {
                    self.do_change(ui, editor, &change, answer);
                    self.reveal = Some(id);
                }
                Ok(None) => {}
                Err(refused) => {
                    self.say(ui, words::refusal(editor, &refused));
                    answer.refused = Some(refused);
                }
            }
        }
        if let Some((id, forward)) = asked.tab {
            self.reveal = next_block(editor, &id, forward);
            if self.reveal.is_none() {
                // Past the last block the keyboard goes on to what follows the board.
                let way = if forward {
                    FocusDirection::Next
                } else {
                    FocusDirection::Previous
                };
                ui.memory_mut(|m| m.move_focus(way));
            }
            ui.ctx().request_repaint();
        }
        if let Some(is_undo) = asked.undo {
            answer.events.extend(if is_undo {
                self.undo(editor)
            } else {
                self.redo(editor)
            });
            ui.ctx().request_repaint();
        }
    }

    fn ask_settings<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &Editor<D>,
        id: BlockId,
        answer: &mut BoardResponse,
    ) {
        let kind = editor
            .board()
            .block(&id)
            .and_then(|b| editor.kinds().get(b.kind));
        if kind.is_some_and(|k| k.has_settings()) {
            answer.settings = Some(id);
        } else {
            let name = words::block_name(editor, &id);
            self.say(ui, t!("settings-entry.none", name = name));
        }
    }

    /// Does `change` and gives the keyboard to the block it was for, or to the next one when that is gone.
    fn do_change<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &mut Editor<D>,
        change: &Change<D>,
        answer: &mut BoardResponse,
    ) {
        let next = match change {
            Change::Remove { id } => {
                next_block(editor, id, true).or_else(|| next_block(editor, id, false))
            }
            Change::SetLocked { id, .. }
            | Change::SetLayer { id, .. }
            | Change::Stretch { id, .. } => Some(id.clone()),
            _ => None,
        };
        match self.try_change(ui, editor, change) {
            Ok(events) => {
                if next.is_some() {
                    self.reveal = next;
                }
                answer.events.extend(events);
            }
            Err(refused) => answer.refused = Some(refused),
        }
    }

    /// The change an arrow asks for. `None` in a narrow tile, which is said.
    fn step<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &Editor<D>,
        id: &BlockId,
        way: Direction,
        is_size: bool,
    ) -> Result<Option<Change<D>>, Refusal> {
        let by = match editor.board() {
            Board::Grid(g) if self.shape.is_some_and(|(_, columns)| columns != g.columns) => {
                self.say(ui, t!("packed", columns = g.columns));
                return Ok(None);
            }
            Board::Free(f) if !ui.input(|i| i.modifiers.command) => Pt(f.step.0.max(1)),
            Board::Grid(_) | Board::Free(_) => Pt(1),
        };
        let change = if is_size {
            editor.board().step_size(id, way, by)?
        } else {
            editor.step(id, way, by)?
        };
        Ok(Some(change))
    }
}

/// The block after `id` in the order of Tab, or the one before.
fn next_block<D: Clone + PartialEq>(
    editor: &Editor<D>,
    id: &BlockId,
    forward: bool,
) -> Option<BlockId> {
    let mut order: Vec<_> = editor.board().blocks().collect();
    order.sort_by_key(|b| match b.at {
        Place::Cells(a) => (a.y, a.x),
        Place::Points(_) => (0, 0),
    });
    let at = order.iter().position(|b| b.id == id)?;
    let next = if forward { at + 1 } else { at.checked_sub(1)? };
    order.get(next).map(|b| b.id.clone())
}

/// The keys that do more to the block that has the keyboard than move and stretch it.
pub(super) fn block_keys<D>(ui: &Ui, id: &BlockId, asked: &mut Asked<D>) {
    ui.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::Delete)
            || i.consume_key(Modifiers::NONE, Key::Backspace)
        {
            asked.acts.push(Act::Do(Change::Remove { id: id.clone() }));
        }
        if i.consume_key(Modifiers::SHIFT, Key::F10) {
            asked.menu = Some(id.clone());
        }
        if i.consume_key(Modifiers::NONE, Key::Enter) {
            asked.acts.push(Act::Settings(id.clone()));
        }
    });
}

/// The keys of the block that has the keyboard: arrows, Tab and Esc.
pub(super) fn keys<D>(ui: &Ui, r: &Response, id: &BlockId, asked: &mut Asked<D>) {
    let ways = [
        (Key::ArrowLeft, Direction::Left),
        (Key::ArrowRight, Direction::Right),
        (Key::ArrowUp, Direction::Up),
        (Key::ArrowDown, Direction::Down),
    ];
    ui.input_mut(|i| {
        let with = if i.modifiers.command {
            Modifiers::COMMAND
        } else {
            Modifiers::NONE
        };
        for (key, way) in ways {
            if i.consume_key(with | Modifiers::SHIFT, key) {
                asked.step = Some((id.clone(), way, true));
            } else if i.consume_key(with, key) {
                asked.step = Some((id.clone(), way, false));
            }
        }
        if i.consume_key(Modifiers::SHIFT, Key::Tab) {
            asked.tab = Some((id.clone(), false));
        } else if i.consume_key(Modifiers::NONE, Key::Tab) {
            asked.tab = Some((id.clone(), true));
        }
    });
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        ui.memory_mut(|m| m.surrender_focus(r.id));
    }
}
