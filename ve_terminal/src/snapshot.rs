//! The visible rows as the painter needs them, apart from alacritty's types (TERM-1).

use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::cell::{self, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{RenderableContent, Term, TermDamage, TermMode, point_to_viewport};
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

/// A snapshot, and what the next one is compared with.
pub(crate) struct Shown {
    pub(crate) shot: Snapshot,
    /// What was selected, which alacritty does not count as damage.
    selection: Option<SelectionRange>,
}

/// The snapshot of `term`, with the rows of `last` where nothing changed. Takes the damage alacritty has counted.
pub(crate) fn of<T: EventListener>(
    term: &mut Term<T>,
    access: Access,
    last: Option<&Shown>,
) -> Shown {
    let changed = changed_rows(term, last);
    let content = term.renderable_content();
    let back = content.display_offset;
    let grid = term.grid();
    let size = Size {
        columns: cells(grid.columns()),
        rows: cells(grid.screen_lines()),
    };
    let first = -i32::try_from(back).expect("the scrollback is bounded by SCROLLBACK_MAX");
    let mut are_same = changed.is_some();
    let rows = (0..size.rows).map(|at| {
        let line = Line(first + i32::from(at));
        let at = usize::from(at);
        let before = last.and_then(|last| last.shot.rows.get(at));
        let is_changed = changed
            .as_ref()
            .is_none_or(|changed| changed.get(at).copied().unwrap_or(true));
        if let Some(before) = before
            && !is_changed
        {
            return Arc::clone(before);
        }
        let cells = (0..grid.columns()).map(|column| {
            let point = Point::new(line, Column(column));
            let is_selected = content.selection.is_some_and(|s| s.contains(point));
            cell(&grid[point], is_selected, content.colors)
        });
        let cells: Vec<Cell> = cells.collect();
        match before {
            Some(before) if before.cells == cells => {
                // The same text may lead to another address now, or to none.
                are_same &= before.links.is_empty() && !has_hyperlink(grid, line);
                Arc::clone(before)
            }
            _ => {
                are_same = false;
                Arc::new(Row {
                    cells,
                    links: Vec::new(),
                })
            }
        }
    });
    let mut rows: Vec<Arc<Row>> = rows.collect();
    // An address may go on in the rows around it, so another row can change the links of one that did not change.
    // Scrolled back, that row may be one below the view.
    if !are_same || back > 0 {
        let links = links::find(term, Line(first), size.rows, access);
        for (row, links) in rows.iter_mut().zip(links) {
            if row.links != links {
                Arc::make_mut(row).links = links;
            }
        }
    }
    Shown {
        shot: Snapshot {
            size,
            rows,
            cursor: cursor(&content, size),
            modes: Modes(content.mode),
            scrolled: Scrolled {
                back,
                history: grid.history_size(),
            },
        },
        selection: content.selection,
    }
}

/// Whether the program gave an address to text in `line` (OSC 8).
fn has_hyperlink(grid: &Grid<cell::Cell>, line: Line) -> bool {
    (0..grid.columns()).any(|column| grid[Point::new(line, Column(column))].hyperlink().is_some())
}

/// Whether each visible row may differ from `last`: alacritty's damage, and the rows of a selection that changed.
/// `None` when all may, as after a scroll or a new size. Resets the damage.
fn changed_rows<T: EventListener>(term: &mut Term<T>, last: Option<&Shown>) -> Option<Vec<bool>> {
    let mut changed = vec![false; term.screen_lines()];
    let is_full = match term.damage() {
        TermDamage::Full => true,
        TermDamage::Partial(damaged) => {
            for damage in damaged {
                if let Some(is_changed) = changed.get_mut(damage.line) {
                    *is_changed = true;
                }
            }
            false
        }
    };
    term.reset_damage();
    let last = last?;
    if is_full {
        return None;
    }
    let content = term.renderable_content();
    if content.selection != last.selection {
        let first = -i32::try_from(content.display_offset)
            .expect("the scrollback is bounded by SCROLLBACK_MAX");
        for range in [content.selection, last.selection].into_iter().flatten() {
            for (line, is_changed) in (first..).zip(&mut changed) {
                *is_changed |= (range.start.line.0..=range.end.line.0).contains(&line);
            }
        }
    }
    Some(changed)
}

/// A count of cells on the screen, which its [`Size`] holds.
fn cells(count: usize) -> u16 {
    u16::try_from(count).expect("a screen is made and resized from a Size")
}

fn cursor(content: &RenderableContent<'_>, size: Size) -> Option<Cursor> {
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

fn cell(from: &cell::Cell, is_selected: bool, colors: &Colors) -> Cell {
    let flags = from.flags;
    let has = |flag| flags.intersects(flag);
    let is_blank = has(Flags::HIDDEN) || from.c.is_control();
    let marks = from
        .zerowidth()
        .filter(|marks| !is_blank && !marks.is_empty());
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
        ink: ink(from.fg, colors),
        ground: ink(from.bg, colors),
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

/// The ink of alacritty's `color`; `colors` are those the program gave another value (OSC 4, 10 and 11).
fn ink(color: Color, colors: &Colors) -> Ink {
    let (set, plain) = match color {
        Color::Named(named) => (colors[named], named_ink(named)),
        Color::Indexed(index) => (colors[usize::from(index)], indexed_ink(index)),
        Color::Spec(rgb) => (Some(rgb), Ink::Default),
    };
    set.map_or(plain, |rgb| Ink::Rgb([rgb.r, rgb.g, rgb.b]))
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
pub(crate) fn indexed_ink(color: u8) -> Ink {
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
    use alacritty_terminal::index::Side;
    use alacritty_terminal::selection::{Selection, SelectionType};

    use super::*;
    use crate::model::Terminal;

    /// A terminal of 10 by 4 with a letter in each row, and its snapshot.
    fn letters() -> (Terminal, Snapshot) {
        let size = Size {
            columns: 10,
            rows: 4,
        };
        let mut terminal = Terminal::new(size, Access::PROGRAM);
        terminal.feed(b"a\r\nb\r\nc\r\nd");
        let shot = terminal.snapshot();
        (terminal, shot)
    }

    /// Whether each row of `after` is the same one as in `before`.
    fn kept(before: &Snapshot, after: &Snapshot) -> Vec<bool> {
        let pairs = before.rows.iter().zip(&after.rows);
        pairs.map(|(a, b)| Arc::ptr_eq(a, b)).collect()
    }

    fn texts(shot: &Snapshot) -> Vec<String> {
        shot.rows.iter().map(|row| row.text()).collect()
    }

    /// Selects the first `columns` of `line`.
    fn select(terminal: &mut Terminal, line: i32, columns: usize) {
        let start = Point::new(Line(line), Column(0));
        let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
        selection.update(Point::new(Line(line), Column(columns - 1)), Side::Right);
        terminal.term.selection = Some(selection);
    }

    #[test]
    fn only_the_changed_row_is_a_new_one() {
        let (mut terminal, before) = letters();
        terminal.feed(b"\x1b[2;1HB\x1b[4;1H");
        let after = terminal.snapshot();
        assert_eq!(texts(&after), ["a", "B", "c", "d"]);
        assert_eq!(kept(&before, &after), [true, false, true, true]);
        assert_eq!(kept(&after, &terminal.snapshot()), [true; 4]);
    }

    #[test]
    fn every_way_to_change_a_row_is_seen() {
        let changes: [&[u8]; 9] = [
            b"\x1b[2K",
            b"\x1b[1;1H\x1b[X",
            b"\x1b[1;1H\x1b[@",
            b"\x1b[1;1H\x1b[P",
            b"\x1b[1;2H\xcc\x81\x1b[4;1H",
            b"\x1b[2;1H\x1b[L",
            b"\x1b[4h\x1b[2;1Hx\x1b[4l",
            b"\x1b[2J",
            b"\x1b]4;1;#123456\x07\x1b[31mred",
        ];
        for change in changes {
            let (mut terminal, _) = letters();
            terminal.feed(change);
            let read = terminal.snapshot();
            let whole = of(&mut terminal.term, Access::PROGRAM, None).shot;
            assert_eq!(read, whole, "{}", change.escape_ascii());
        }
    }

    #[test]
    fn a_scroll_reads_all_rows() {
        let (mut terminal, _) = letters();
        terminal.feed(b"\r\ne");
        assert_eq!(texts(&terminal.snapshot()), ["b", "c", "d", "e"]);
        terminal.scroll(1);
        let back = terminal.snapshot();
        assert_eq!(texts(&back), ["a", "b", "c", "d"]);
        assert_eq!(back.scrolled.back, 1);
        // Row 1 of the screen is row 2 of the view.
        terminal.feed(b"\x1b[1;1HB\x1b[4;1H");
        let after = terminal.snapshot();
        assert_eq!(texts(&after), ["a", "B", "c", "d"]);
        assert_eq!(kept(&back, &after), [true, false, true, true]);
    }

    #[test]
    fn a_selection_changes_its_rows_only() {
        let (mut terminal, plain) = letters();
        select(&mut terminal, 1, 1);
        let first = terminal.snapshot();
        assert_eq!(kept(&plain, &first), [true, false, true, true]);
        assert!(first.rows[1].cells[0].is_selected);
        select(&mut terminal, 2, 1);
        let second = terminal.snapshot();
        assert_eq!(kept(&first, &second), [true, false, false, true]);
        assert!(!second.rows[1].cells[0].is_selected);
        terminal.term.selection = None;
        assert_eq!(terminal.snapshot(), plain);
    }

    #[test]
    fn a_new_width_reflows_the_text() {
        let (mut terminal, _) = letters();
        terminal.feed(b"efghijk");
        terminal.snapshot();
        let narrow = Size {
            columns: 5,
            rows: 4,
        };
        terminal.resize(narrow);
        let shot = terminal.snapshot();
        assert_eq!(shot.size, narrow);
        assert_eq!(texts(&shot), ["b", "c", "defgh", "ijk"]);
        assert!(shot.rows.iter().all(|row| row.cells.len() == 5));
        terminal.resize(Size {
            columns: 10,
            ..narrow
        });
        assert!(texts(&terminal.snapshot()).contains(&"defghijk".to_owned()));
    }

    #[test]
    fn colours_the_program_set_are_shown() {
        let (mut terminal, _) = letters();
        terminal.feed(b"\x1b]4;1;#102030\x07\x1b]11;#405060\x07\x1b[1;1H\x1b[31mr");
        let shot = terminal.snapshot();
        assert_eq!(shot.rows[0].cells[0].ink, Ink::Rgb([0x10, 0x20, 0x30]));
        assert_eq!(shot.rows[3].cells[5].ground, Ink::Rgb([0x40, 0x50, 0x60]));
        terminal.feed(b"\x1b]104\x07\x1b]111\x07");
        let shot = terminal.snapshot();
        assert_eq!(shot.rows[0].cells[0].ink, Ink::Ansi(1));
        assert_eq!(shot.rows[3].cells[5].ground, Ink::Default);
    }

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
    fn hidden_text_hides_its_marks() {
        let mut terminal = Terminal::new(Size::CONSOLE, Access::PROGRAM);
        terminal.feed("\x1b[8me\u{301}".as_bytes());
        let shot = terminal.snapshot();
        assert_eq!(shot.rows[0].text(), "");
        assert_eq!(shot.rows[0].cells[0].marks, None);
    }

    #[test]
    fn the_same_text_leads_to_its_new_address() {
        let mut terminal = Terminal::new(Size::CONSOLE, Access::PROGRAM);
        let link = |address: &str| format!("\r\x1b]8;;{address}\x1b\\x\x1b]8;;\x1b\\");
        let mut links_after = |bytes: String| {
            terminal.feed(bytes.as_bytes());
            terminal.snapshot().rows[0].links.clone()
        };
        let first = links_after(link("https://a.example"));
        assert_eq!(first.len(), 1);
        let second = links_after(link("https://b.example"));
        assert_eq!(second.len(), 1);
        assert_ne!(first, second, "the address on the screen is the new one");
        assert_eq!(links_after(link("")), [], "and gone with the address");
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
