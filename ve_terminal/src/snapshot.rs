//! The visible rows as the painter needs them, apart from alacritty's types (TERM-1).

use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{self, Flags};
use alacritty_terminal::term::{Term, TermMode, point_to_viewport};
use alacritty_terminal::vte::ansi::{self, Color, NamedColor};

use crate::links::{self, LinkSpan};
use crate::model::{Access, Size};

/// A cell on the visible screen, from its top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct At {
    /// The row, 0 at the top.
    pub row: u16,
    /// The column, 0 at the left.
    pub column: u16,
}

/// The colour of a cell's text or ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ink {
    /// The view's own colour: its text colour, or no ground.
    #[default]
    Default,
    /// One of the 16 ANSI colours: 0 black to 7 white, 8 to 15 their bright forms.
    Ansi(u8),
    /// A colour the program gave exactly.
    Rgb([u8; 3]),
}

/// How a cell's text looks beside its colour.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one attribute of the terminal's own model, set and read alone"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Look {
    /// Bold.
    pub bold: bool,
    /// Dim: half the strength of its colour.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined, in any of the styles.
    pub underline: bool,
    /// Struck through.
    pub strikeout: bool,
    /// Text and ground swap their colours, also the view's own.
    pub inverse: bool,
}

/// One cell of a row.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    /// Its character; a space when empty or hidden.
    pub symbol: char,
    /// Marks that combine with the character, in order; mostly none.
    pub marks: Option<Arc<str>>,
    /// How many columns it takes: 1, 2 for a wide character, 0 for the cell a wide one covers.
    pub width: u8,
    /// The colour of its text.
    pub ink: Ink,
    /// The colour under it.
    pub ground: Ink,
    /// Bold and the like.
    pub look: Look,
    /// Whether the selection holds it.
    pub is_selected: bool,
}

/// One visible row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// Its cells, one per column.
    pub cells: Vec<Cell>,
    /// The links in it, from left to right, none over another.
    pub links: Vec<LinkSpan>,
}

impl Row {
    /// Its text, trailing blanks cut.
    #[must_use]
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.cells.len());
        for cell in self.cells.iter().filter(|cell| cell.width > 0) {
            text.push(cell.symbol);
            text.push_str(cell.marks.as_deref().unwrap_or_default());
        }
        text.truncate(text.trim_end().len());
        text
    }
}

/// The shape of the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    /// The whole cell.
    Block,
    /// A line under the cell.
    Underline,
    /// A line at the cell's left.
    Beam,
}

/// Where the program's cursor is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// Its cell.
    pub at: At,
    /// Its shape.
    pub shape: CursorShape,
}

/// The modes the program set that change what is sent to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes(pub(crate) TermMode);

impl Default for Modes {
    fn default() -> Self {
        Self(TermMode::NONE)
    }
}

impl Modes {
    /// Whether a paste is sent between marks, so that the program does not take its line ends for Enter.
    #[must_use]
    pub fn has_bracketed_paste(self) -> bool {
        self.0.contains(TermMode::BRACKETED_PASTE)
    }

    /// Whether the program takes the mouse; then Shift selects text.
    #[must_use]
    pub fn takes_mouse(self) -> bool {
        self.0.intersects(TermMode::MOUSE_MODE)
    }

    /// Whether the program wants to know when the terminal gains or loses the keyboard.
    #[must_use]
    pub fn wants_focus(self) -> bool {
        self.0.contains(TermMode::FOCUS_IN_OUT)
    }
}

/// How far the view is scrolled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scrolled {
    /// Rows between the view's end and the newest row; 0 follows the output.
    pub back: usize,
    /// Rows above the screen.
    pub history: usize,
}

/// What the painter draws: the visible rows, the cursor and the modes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The screen's size.
    pub size: Size,
    /// The visible rows, top first, one per row of the screen.
    pub rows: Vec<Arc<Row>>,
    /// The cursor; `None` when hidden or scrolled away.
    pub cursor: Option<Cursor>,
    /// The modes the program set.
    pub modes: Modes,
    /// How far it is scrolled.
    pub scrolled: Scrolled,
}

/// The snapshot of `term`, with the rows of `last` where nothing changed.
pub(crate) fn of<T: EventListener>(
    term: &Term<T>,
    access: Access,
    last: Option<&Snapshot>,
) -> Snapshot {
    let content = term.renderable_content();
    let back = content.display_offset;
    let grid = term.grid();
    let size = Size {
        columns: cells(grid.columns()),
        rows: cells(grid.screen_lines()),
    };
    let first = -i32::try_from(back).expect("the scrollback is bounded by SCROLLBACK_MAX");
    let rows = (0..size.rows).map(|at| {
        let line = Line(first + i32::from(at));
        let cells = (0..grid.columns()).map(|column| {
            let point = alacritty_terminal::index::Point::new(line, Column(column));
            let is_selected = content.selection.is_some_and(|s| s.contains(point));
            cell(&grid[point], is_selected)
        });
        let mut row = Row {
            cells: cells.collect(),
            links: Vec::new(),
        };
        row.links = links::find(&row, &grid[line], access);
        let before = last.and_then(|last| last.rows.get(usize::from(at)));
        match before {
            Some(before) if **before == row => Arc::clone(before),
            _ => Arc::new(row),
        }
    });
    Snapshot {
        size,
        rows: rows.collect(),
        cursor: cursor(&content, size),
        modes: Modes(content.mode),
        scrolled: Scrolled {
            back,
            history: grid.history_size(),
        },
    }
}

/// A count of cells on the screen, which its [`Size`] holds.
fn cells(count: usize) -> u16 {
    u16::try_from(count).expect("a screen is made and resized from a Size")
}

fn cursor(content: &alacritty_terminal::term::RenderableContent<'_>, size: Size) -> Option<Cursor> {
    let shape = match content.cursor.shape {
        ansi::CursorShape::Hidden => return None,
        ansi::CursorShape::Block | ansi::CursorShape::HollowBlock => CursorShape::Block,
        ansi::CursorShape::Underline => CursorShape::Underline,
        ansi::CursorShape::Beam => CursorShape::Beam,
    };
    let point = point_to_viewport(content.display_offset, content.cursor.point)?;
    let row = u16::try_from(point.line).ok().filter(|r| *r < size.rows)?;
    Some(Cursor {
        at: At {
            row,
            column: cells(point.column.0),
        },
        shape,
    })
}

fn cell(from: &cell::Cell, is_selected: bool) -> Cell {
    let flags = from.flags;
    let has = |flag| flags.intersects(flag);
    let marks = from.zerowidth().filter(|marks| !marks.is_empty());
    let is_blank = has(Flags::HIDDEN) || from.c.is_control();
    Cell {
        symbol: if is_blank { ' ' } else { from.c },
        marks: marks.map(|marks| marks.iter().collect::<String>().into()),
        width: if has(Flags::WIDE_CHAR_SPACER) {
            0
        } else if has(Flags::WIDE_CHAR) {
            2
        } else {
            1
        },
        ink: ink(from.fg),
        ground: ink(from.bg),
        look: Look {
            bold: has(Flags::BOLD),
            dim: has(Flags::DIM),
            italic: has(Flags::ITALIC),
            underline: has(Flags::ALL_UNDERLINES),
            strikeout: has(Flags::STRIKEOUT),
            inverse: has(Flags::INVERSE),
        },
        is_selected,
    }
}

/// The ink of alacritty's `color`.
fn ink(color: Color) -> Ink {
    match color {
        Color::Named(named) => named_ink(named),
        Color::Spec(rgb) => Ink::Rgb([rgb.r, rgb.g, rgb.b]),
        Color::Indexed(index) => indexed_ink(index),
    }
}

fn named_ink(named: NamedColor) -> Ink {
    let index = named as usize;
    // Black to BrightWhite come first, 0 to 15; the dim forms come after Cursor, in the same order as 0 to 7.
    let dim = NamedColor::DimBlack as usize;
    let ansi = |index: usize| Ink::Ansi(u8::try_from(index).expect("below 16"));
    match index {
        0..=15 => ansi(index),
        _ if (dim..dim + 8).contains(&index) => ansi(index - dim),
        _ => Ink::Default,
    }
}

/// The xterm colour numbered `color`: the 16 ANSI colours, a 6 by 6 by 6 cube, then 24 greys.
fn indexed_ink(color: u8) -> Ink {
    const CUBE: u8 = 16;
    const GREYS: u8 = 232;
    let level = |step: u8| if step == 0 { 0 } else { 55 + step * 40 };
    match color {
        0..CUBE => Ink::Ansi(color),
        CUBE..GREYS => {
            let at = color - CUBE;
            Ink::Rgb([level(at / 36), level(at / 6 % 6), level(at % 6)])
        }
        GREYS.. => Ink::Rgb([8 + (color - GREYS) * 10; 3]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Terminal;

    #[test]
    fn an_unchanged_row_is_the_same_one() {
        let mut terminal = Terminal::new(Size::CONSOLE, Access::PROGRAM);
        terminal.feed(b"one\r\ntwo");
        let before = terminal.snapshot();
        terminal.feed(b"!");
        let after = terminal.snapshot();
        assert!(Arc::ptr_eq(&before.rows[0], &after.rows[0]));
        assert!(!Arc::ptr_eq(&before.rows[1], &after.rows[1]));
        assert_eq!(after.rows[1].text(), "two!");
    }

    #[test]
    fn colours_wide_cells_and_inverse() {
        let mut terminal = Terminal::new(Size::CONSOLE, Access::PROGRAM);
        terminal.feed("\x1b[1;92ma\x1b[0;38;5;196mb\x1b[0;7;31mc\x1b[0m漢".as_bytes());
        let shot = terminal.snapshot();
        let cells = &shot.rows[0].cells;
        assert_eq!((cells[0].ink, cells[0].look.bold), (Ink::Ansi(10), true));
        assert_eq!(cells[1].ink, Ink::Rgb([255, 0, 0]));
        assert_eq!((cells[2].ink, cells[2].look.inverse), (Ink::Ansi(1), true));
        assert_eq!([cells[3].width, cells[4].width], [2, 0]);
    }
}
