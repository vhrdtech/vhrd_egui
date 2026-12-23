//! Selecting text with the mouse, and the text for the clipboard (TERM-4).

use crate::model::Terminal;
use crate::snapshot::At;

/// What a selection grows by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectBy {
    /// Characters: a drag.
    #[default]
    Character,
    /// Words: a double click.
    Word,
    /// Rows, a wrapped line as one: a triple click.
    Line,
    /// A rectangle: a drag with Alt.
    Block,
}

/// One step of selecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectStep {
    /// Starts at a cell. `is_right_half`: the pointer is on the right half of it.
    Start {
        /// The cell.
        at: At,
        /// On its right half, so that it stays out.
        is_right_half: bool,
        /// What it grows by.
        by: SelectBy,
    },
    /// Goes on to a cell.
    To {
        /// The cell.
        at: At,
        /// On its right half, so that it belongs to the selection.
        is_right_half: bool,
    },
    /// Everything, the scrollback too.
    All,
    /// Nothing.
    Clear,
}

impl Terminal {
    /// Takes one step of selecting; cells count from the top of the visible screen.
    // TODO(TERM-4): start, go on and take all, on alacritty's selection.
    pub fn select(&mut self, step: SelectStep) {
        if step == SelectStep::Clear {
            self.term.selection = None;
        }
    }

    /// The selected text, wrapped lines joined; `None` without a selection.
    #[must_use]
    pub fn selected_text(&self) -> Option<String> {
        self.term.selection_to_string()
    }
}
