//! Selecting text with the mouse, and the text for the clipboard (TERM-4).

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::viewport_to_point;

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

impl From<SelectBy> for SelectionType {
    fn from(by: SelectBy) -> Self {
        match by {
            SelectBy::Character => Self::Simple,
            SelectBy::Word => Self::Semantic,
            SelectBy::Line => Self::Lines,
            SelectBy::Block => Self::Block,
        }
    }
}

/// The side of a cell the pointer is on.
fn side(is_right_half: bool) -> Side {
    if is_right_half {
        Side::Right
    } else {
        Side::Left
    }
}

impl Terminal {
    /// Takes one step of selecting; cells count from the top of the visible screen.
    pub fn select(&mut self, step: SelectStep) {
        match step {
            SelectStep::Start {
                at,
                is_right_half,
                by,
            } => {
                let point = self.point(at);
                self.term.selection = Some(Selection::new(by.into(), point, side(is_right_half)));
            }
            SelectStep::To { at, is_right_half } => {
                let point = self.point(at);
                if let Some(selection) = &mut self.term.selection {
                    selection.update(point, side(is_right_half));
                }
            }
            SelectStep::All => self.select_all(),
            SelectStep::Clear => self.term.selection = None,
        }
    }

    /// The selected text, wrapped lines joined and without a line end after the last; `None` without a selection.
    #[must_use]
    pub fn selected_text(&self) -> Option<String> {
        let mut text = self.term.selection_to_string()?;
        let is_lines = |selection: &Selection| selection.ty == SelectionType::Lines;
        // A pasted line end is an Enter, which the person has not pressed.
        if self.term.selection.as_ref().is_some_and(is_lines) && text.ends_with('\n') {
            text.pop();
        }
        text.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
        Some(text)
    }

    /// Selects from the oldest row to the last one with text.
    fn select_all(&mut self) {
        let grid = self.term.grid();
        let (top, bottom) = (grid.topmost_line().0, grid.bottommost_line().0);
        let has_text = |line: &i32| !grid[Line(*line)].is_clear();
        let last = (top..=bottom).rev().find(has_text);
        let last_column = grid.last_column();
        self.term.selection = last.map(|last| {
            let start = Point::new(Line(top), Column(0));
            let mut all = Selection::new(SelectionType::Simple, start, Side::Left);
            all.update(Point::new(Line(last), last_column), Side::Right);
            all
        });
    }

    /// The point of the grid under the cell `at` of the visible screen; a cell outside it is its nearest one.
    fn point(&self, at: At) -> Point {
        let size = self.size();
        let row = at.row.min(size.rows.saturating_sub(1));
        let column = at.column.min(size.columns.saturating_sub(1));
        let on_screen = Point::new(usize::from(row), Column(usize::from(column)));
        viewport_to_point(self.term.grid().display_offset(), on_screen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Access, Size};

    fn terminal(text: &str) -> Terminal {
        let size = Size {
            columns: 10,
            rows: 3,
        };
        let mut terminal = Terminal::new(size, Access::PROGRAM);
        terminal.feed(text.as_bytes());
        terminal
    }

    /// What is selected after a drag from the left of the first cell to the right of the second.
    fn dragged(terminal: &mut Terminal, by: SelectBy, from: (u16, u16), to: (u16, u16)) -> String {
        let at = |(row, column)| At { row, column };
        terminal.select(SelectStep::Start {
            at: at(from),
            is_right_half: false,
            by,
        });
        terminal.select(SelectStep::To {
            at: at(to),
            is_right_half: true,
        });
        terminal.selected_text().unwrap_or_default()
    }

    #[test]
    fn a_drag_copies_the_cells_it_covers() {
        let mut terminal = terminal("one two\r\nthree");
        let text = dragged(&mut terminal, SelectBy::Character, (0, 4), (1, 1));
        assert_eq!(text, "two\nth");
    }

    #[test]
    fn a_press_alone_selects_nothing() {
        let mut terminal = terminal("one");
        terminal.select(SelectStep::Start {
            at: At::default(),
            is_right_half: false,
            by: SelectBy::Character,
        });
        assert_eq!(terminal.selected_text(), None);
    }

    #[test]
    fn a_double_click_takes_the_word_and_a_triple_click_the_line() {
        let mut terminal = terminal("one two\r\nthree");
        let word = dragged(&mut terminal, SelectBy::Word, (0, 5), (0, 5));
        assert_eq!(word, "two");
        let line = dragged(&mut terminal, SelectBy::Line, (0, 5), (0, 5));
        assert_eq!(line, "one two", "no line end, which a paste makes an Enter");
    }

    #[test]
    fn a_wrapped_line_is_copied_as_one() {
        let mut terminal = terminal("0123456789abc\r\nend");
        let line = dragged(&mut terminal, SelectBy::Line, (1, 0), (1, 0));
        assert_eq!(line, "0123456789abc");
        let drag = dragged(&mut terminal, SelectBy::Character, (0, 8), (2, 2));
        assert_eq!(drag, "89abc\nend");
    }

    #[test]
    fn a_rectangle_takes_the_same_columns_of_each_row() {
        let mut terminal = terminal("abcd\r\nefgh\r\nijkl");
        let text = dragged(&mut terminal, SelectBy::Block, (0, 1), (2, 2));
        assert_eq!(text, "bc\nfg\njk");
    }

    #[test]
    fn everything_reaches_into_the_scrollback_and_ends_with_the_text() {
        let mut terminal = terminal("1\r\n2\r\n3\r\n4\r\n");
        terminal.select(SelectStep::All);
        assert_eq!(terminal.selected_text().as_deref(), Some("1\n2\n3\n4"));
        terminal.select(SelectStep::Clear);
        assert_eq!(terminal.selected_text(), None);
    }

    #[test]
    fn a_drag_in_the_scrollback_takes_the_rows_in_view() {
        let mut terminal = terminal("1\r\n2\r\n3\r\n4\r\n5");
        terminal.scroll(2);
        let text = dragged(&mut terminal, SelectBy::Character, (0, 0), (1, 0));
        assert_eq!(text, "1\n2");
    }

    #[test]
    fn a_cell_outside_the_screen_is_its_nearest_one() {
        let mut terminal = terminal("ab");
        let text = dragged(&mut terminal, SelectBy::Character, (0, 0), (90, 90));
        assert_eq!(text.trim_end(), "ab");
    }
}
