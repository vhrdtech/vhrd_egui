//! The grid behind the escape codes, and what the program said beside its text (TERM-1).

use std::fmt;
use std::sync::Arc;

use alacritty_terminal::event::Event;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::Point;
use alacritty_terminal::term::{Config, Osc52, Term, TermMode};
use alacritty_terminal::vte::ansi::{NamedColor, Processor, Rgb, Timeout};

use self::kept::{Events, Kind};
use crate::search::Search;
use crate::snapshot::{self, Ink, Shown, Snapshot};
use crate::status::{self, CAN, Found, Scan, Status};

mod kept;

/// Most lines kept above the screen.
pub const SCROLLBACK_MAX: usize = 10_000;
/// Most answers waiting to be read; later ones are dropped, so a program that floods queries gets no answer to each.
/// Also most statuses and most notices; of those the oldest are dropped. A title, a bell and a clipboard text wait once
/// each, the last one.
pub const ANSWERS_MAX: usize = 64;
/// Most bytes a program may put on the clipboard at once; a longer text is refused whole.
pub const CLIPBOARD_MAX: usize = 64 * 1024;
/// Most snapshots in a row that show the screen from before a synchronized update which gets no more bytes; then the
/// update is shown unfinished. At 60 frames per second this is about the 150 ms that terminals allow.
const UPDATE_SNAPSHOTS_MAX: u8 = 10;
/// Most cells filled by repeats (CSI b) while the terminal is held, and most that wait in a synchronized update: a few
/// bytes ask for a whole screen of them.
const REPEATED_MAX: usize = 256 * 1024;

/// The size of the screen in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Cells per row, at least 1.
    pub columns: u16,
    /// Rows on the screen, at least 1.
    pub rows: u16,
}

impl Size {
    /// A classic console: 80 columns by 24 rows.
    pub const CONSOLE: Self = Self {
        columns: 80,
        rows: 24,
    };

    /// This size, at least one column by one row.
    #[must_use]
    pub fn at_least_one(self) -> Self {
        Self {
            columns: self.columns.max(1),
            rows: self.rows.max(1),
        }
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.rows)
    }

    fn columns(&self) -> usize {
        usize::from(self.columns)
    }
}

/// What the program behind the bytes may do beyond text on its screen. Reading the clipboard is always refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    /// Put text on the clipboard, up to [`CLIPBOARD_MAX`] ([`Report::Clipboard`]).
    pub clipboard: bool,
    /// Give a title and a status ([`Report::Title`], [`Report::Status`], [`Report::Notice`]).
    pub status: bool,
    /// Have the app's own links drawn as chips ([`crate::Target::App`]).
    pub app_links: Option<AppLinks>,
}

/// How the app's own links are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppLinks {
    /// The short form in plain text: with `sw`, `sw:12` and `sw:12/a-name` are links.
    pub short: &'static str,
    /// The scheme in a hyperlink of the program (OSC 8): with `scopewright`, `scopewright:12`.
    pub scheme: &'static str,
}

impl Access {
    /// A program the person started; an app with links of its own adds them.
    pub const PROGRAM: Self = Self {
        clipboard: true,
        status: true,
        app_links: None,
    };
    /// Bytes from outside, such as a device's serial port.
    pub const DEVICE: Self = Self {
        clipboard: false,
        status: false,
        app_links: None,
    };
}

/// How the view shows the screen, for programs that ask. Programs pick their own light or dark colours by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewFacts {
    /// The colour of plain text.
    pub text: [u8; 3],
    /// The colour under plain text.
    pub ground: [u8; 3],
    /// The colour of the cursor.
    pub cursor: [u8; 3],
    /// The 16 ANSI colours, as [`Ink::Ansi`] counts them.
    pub ansi: [[u8; 3]; 16],
    /// The width and height of a cell in physical pixels.
    pub cell_px: [u16; 2],
}

impl ViewFacts {
    /// The colour with alacritty's number `index`; `None` for one that no request can name.
    fn color(&self, index: usize) -> Option<[u8; 3]> {
        const TEXT: usize = NamedColor::Foreground as usize;
        const GROUND: usize = NamedColor::Background as usize;
        const CURSOR: usize = NamedColor::Cursor as usize;
        match index {
            TEXT => Some(self.text),
            GROUND => Some(self.ground),
            CURSOR => Some(self.cursor),
            _ => match snapshot::indexed_ink(u8::try_from(index).ok()?) {
                Ink::Rgb(color) => Some(color),
                Ink::Ansi(index) => self.ansi.get(usize::from(index)).copied(),
                Ink::Default => None,
            },
        }
    }
}

/// What the program said beside its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// Bytes the program asked for, to be sent back to it (a cursor position, a colour).
    Answer(Vec<u8>),
    /// Its title; `None` when it took the title back.
    Title(Option<String>),
    /// The bell.
    Bell,
    /// Text it wants on the clipboard. The app puts it there and says so.
    Clipboard(String),
    /// What it is doing (OSC 7501).
    Status(Status),
    /// A short message for the person (OSC 9).
    Notice(String),
}

/// A request whose answer needs the [`ViewFacts`].
enum Asked {
    /// The view's colour with this number of alacritty's, written by the function.
    Color(usize, Arc<dyn Fn(Rgb) -> String + Send + Sync>),
    /// The size of the screen in pixels.
    Screen,
    /// The size of a cell in pixels.
    Cell,
}

/// The state of a synchronized update (mode 2026), whose bytes the parser keeps until it ends. alacritty's own type
/// reads the clock, which the web does not have; [`UPDATE_SNAPSHOTS_MAX`] ends an update instead.
#[derive(Clone, Copy, Debug, Default)]
struct Update {
    is_open: bool,
    /// Goes up when an update begins or ends, and so whenever the screen may have changed around one.
    changes: u64,
    /// Goes up when an update begins.
    begun: u64,
}

impl Timeout for Update {
    fn set_timeout(&mut self, _duration: std::time::Duration) {
        if !self.is_open {
            self.begun = self.begun.wrapping_add(1);
        }
        self.is_open = true;
        self.changes = self.changes.wrapping_add(1);
    }

    fn clear_timeout(&mut self) {
        self.is_open = false;
        self.changes = self.changes.wrapping_add(1);
    }

    fn pending_timeout(&self) -> bool {
        self.is_open
    }
}

/// How long an update has stood still.
#[derive(Clone, Copy, Debug, Default)]
struct Waited {
    /// [`Update::changes`] at the last snapshot.
    changes: u64,
    /// The bytes the update held at the last snapshot.
    held: usize,
    /// The snapshots since either changed.
    snapshots: u8,
}

/// The repeats that wait in an update.
#[derive(Clone, Copy, Debug, Default)]
struct Repeated {
    /// [`Update::begun`] of that update.
    begun: u64,
    /// The cells they fill.
    cells: usize,
}

/// A terminal fed with the bytes of a program or a port.
pub struct Terminal {
    pub(crate) term: Term<Events>,
    pub(crate) search: Search,
    parser: Processor<Update>,
    events: Events,
    /// Reports that came up outside [`Self::feed`].
    late: Vec<Report>,
    /// Requests from before the first [`ViewFacts`], at most [`ANSWERS_MAX`].
    asked: Vec<Asked>,
    repeated: Repeated,
    scan: Scan,
    access: Access,
    size: Size,
    facts: Option<ViewFacts>,
    waited: Waited,
    last: Option<Shown>,
}

impl fmt::Debug for Terminal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terminal")
            .field("size", &self.size)
            .field("access", &self.access)
            .finish_non_exhaustive()
    }
}

/// alacritty's options for a program that may do what `access` says, with at most `scrollback` lines kept.
fn config(access: Access, scrollback: usize) -> Config {
    Config {
        scrolling_history: scrollback,
        kitty_keyboard: true,
        osc52: if access.clipboard {
            Osc52::OnlyCopy
        } else {
            Osc52::Disabled
        },
        ..Config::default()
    }
}

impl Terminal {
    /// An empty terminal of `size` whose program may do what `access` says.
    #[must_use]
    pub fn new(size: Size, access: Access) -> Self {
        let size = size.at_least_one();
        let events = Events::default();
        Self {
            term: Term::new(config(access, SCROLLBACK_MAX), &size, events.clone()),
            search: Search::default(),
            parser: Processor::new(),
            events,
            late: Vec::new(),
            asked: Vec::new(),
            repeated: Repeated::default(),
            scan: Scan::default(),
            access,
            size,
            facts: None,
            waited: Waited::default(),
            last: None,
        }
    }

    /// Takes bytes of the program and gives what it said beside its text, at most as many of a kind as
    /// [`ANSWERS_MAX`] says.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Report> {
        let mut reports = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            rest = self.feed_some(rest, &mut reports);
        }
        reports
    }

    /// Takes bytes up to a bounded amount of work, adds what the program said to `reports` and gives the bytes that are
    /// left.
    pub(crate) fn feed_some<'a>(&mut self, bytes: &'a [u8], reports: &mut Vec<Report>) -> &'a [u8] {
        add_all(reports, self.take_late());
        let mut rest = bytes;
        let mut repeated = 0;
        while !rest.is_empty() && repeated < REPEATED_MAX {
            let (step, after) = self.scan.step(rest);
            rest = after;
            self.parser.advance(&mut self.term, step.pass);
            self.drain(reports);
            match step.found {
                Some(Found::Repeat(count)) => repeated += self.repeat(count, reports),
                Some(found) => self.take_found(found, reports),
                None => {}
            }
        }
        rest
    }

    /// Does what alacritty does not do for `found`.
    fn take_found(&mut self, found: Found, reports: &mut Vec<Report>) {
        let report = match found {
            Found::Said(report) => self.access.status.then_some(report),
            // alacritty forgets the title without a word.
            Found::Reset => self.access.status.then_some(Report::Title(None)),
            Found::CellSize => self.ask(Asked::Cell),
            Found::TooLong => {
                self.parser.advance(&mut self.term, &[CAN]);
                self.drain(reports);
                None
            }
            Found::CommandEnd | Found::Repeat(_) => None,
        };
        add_all(reports, report);
    }

    /// Repeats the last character `count` times, at most a screen of it, in place of the request that the scan
    /// withheld. Gives the cells that fills.
    fn repeat(&mut self, count: u16, reports: &mut Vec<Report>) -> usize {
        let screen = usize::from(self.size.columns) * usize::from(self.size.rows);
        let cells = usize::from(count).min(screen);
        // The parser has the request up to its last byte.
        self.parser.advance(&mut self.term, &[CAN]);
        let begun = self.parser.sync_timeout().begun;
        if self.repeated.begun != begun {
            self.repeated = Repeated { begun, cells: 0 };
        }
        if self.is_updating() {
            self.repeated.cells += cells;
            if self.repeated.cells > REPEATED_MAX {
                self.parser.stop_sync(&mut self.term);
                self.drain(reports);
            }
        }
        let request = format!("\x1b[{cells}b");
        self.parser.advance(&mut self.term, request.as_bytes());
        cells
    }

    /// Takes the reports that came up outside [`Self::feed`]: from an update that a snapshot ended, and the answers
    /// that waited for the first [`ViewFacts`]. The next feed gives those that nobody took.
    #[must_use = "the program waits for the answers in it"]
    pub fn take_late(&mut self) -> Vec<Report> {
        std::mem::take(&mut self.late)
    }

    /// Moves alacritty's waiting events into `reports`.
    fn drain(&mut self, reports: &mut Vec<Report>) {
        for event in self.events.take() {
            let report = self.report(event);
            add_all(reports, report);
        }
    }

    /// The report for `event`, when the access allows one.
    fn report(&mut self, event: Event) -> Option<Report> {
        match event {
            Event::PtyWrite(text) => Some(Report::Answer(text.into_bytes())),
            Event::Bell => Some(Report::Bell),
            Event::Title(title) if self.access.status => {
                Some(Report::Title(Some(status::clean(&title))))
            }
            Event::ResetTitle if self.access.status => Some(Report::Title(None)),
            Event::ClipboardStore(_, text) if self.access.clipboard => {
                let is_kept = |c: &char| !c.is_control() || matches!(c, '\n' | '\r' | '\t');
                let text: String = text.chars().filter(is_kept).collect();
                (!text.is_empty()).then_some(Report::Clipboard(text))
            }
            Event::ColorRequest(index, write) => {
                // A colour the program has set itself goes before the view's.
                let set = self.term.colors()[index];
                match set {
                    Some(color) => Some(Report::Answer(write(color).into_bytes())),
                    None => self.ask(Asked::Color(index, write)),
                }
            }
            // Not alacritty's own answer, which multiplies in 16 bits.
            Event::TextAreaSizeRequest(_) => self.ask(Asked::Screen),
            _ => None,
        }
    }

    /// The answer to `asked`; without a view yet it waits for one.
    fn ask(&mut self, asked: Asked) -> Option<Report> {
        if let Some(facts) = self.facts {
            return self.answer(&facts, &asked);
        }
        if self.asked.len() < ANSWERS_MAX {
            self.asked.push(asked);
        }
        None
    }

    fn answer(&self, facts: &ViewFacts, asked: &Asked) -> Option<Report> {
        let [width, height] = facts.cell_px.map(u32::from);
        let text = match asked {
            Asked::Color(index, write) => {
                let [r, g, b] = facts.color(*index)?;
                write(Rgb { r, g, b })
            }
            Asked::Screen => {
                let width = width * u32::from(self.size.columns);
                let height = height * u32::from(self.size.rows);
                format!("\x1b[4;{height};{width}t")
            }
            Asked::Cell => format!("\x1b[6;{height};{width}t"),
        };
        Some(Report::Answer(text.into_bytes()))
    }

    /// Tells the terminal how the view shows it. Requests for a colour or a size in pixels from before the first call
    /// are answered now: [`Self::take_late`] has the answers.
    pub fn set_view_facts(&mut self, facts: ViewFacts) {
        self.facts = Some(facts);
        for asked in std::mem::take(&mut self.asked) {
            let answer = self.answer(&facts, &asked);
            add_all(&mut self.late, answer);
        }
    }

    /// Changes the size of the screen; the text reflows.
    pub fn resize(&mut self, size: Size) {
        let size = size.at_least_one();
        if size != self.size {
            self.size = size;
            self.term.resize(size);
        }
    }

    /// The size of the screen.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }

    /// What the program may do.
    #[must_use]
    pub fn access(&self) -> Access {
        self.access
    }

    /// Scrolls by `rows`, up into the scrollback when positive.
    pub fn scroll(&mut self, rows: i32) {
        self.term.scroll_display(Scroll::Delta(rows));
    }

    /// Scrolls to the newest row, where the view follows the output again.
    pub fn scroll_to_end(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    /// Empties the screen and the scrollback; the program keeps its modes and colours. A program on the alternate
    /// screen, such as an editor, also keeps that screen and the one it returns to: it would not draw them again.
    pub fn clear(&mut self) {
        self.end_update();
        self.search = Search::default();
        if self.term.mode().contains(TermMode::ALT_SCREEN) {
            // The scrollback behind the alternate screen is reached by its limit only.
            self.term.set_options(config(self.access, 0));
            self.term.set_options(config(self.access, SCROLLBACK_MAX));
            // Each change of the options tells the title again.
            drop(self.events.take());
            return;
        }
        self.term.selection = None;
        let grid = self.term.grid_mut();
        grid.clear_history();
        // Rows are emptied in the cursor's colours; the program gets those back after.
        let template = std::mem::take(&mut grid.cursor.template);
        grid.reset_region(..);
        grid.cursor.template = template;
        grid.cursor.point = Point::default();
        grid.cursor.input_needs_wrap = false;
        // alacritty does not see this change as damage.
        self.last = None;
    }

    /// Whether the program is in the middle of a synchronized update. The snapshots show the screen from before it.
    /// Ask for another frame meanwhile: an update that never ends is shown unfinished after a few snapshots.
    #[must_use]
    pub fn is_updating(&self) -> bool {
        self.parser.sync_timeout().is_open
    }

    /// Shows what an open update holds.
    fn end_update(&mut self) {
        if self.is_updating() {
            self.parser.stop_sync(&mut self.term);
            let mut late = std::mem::take(&mut self.late);
            self.drain(&mut late);
            self.late = late;
        }
    }

    /// Ends an update that got no bytes for [`UPDATE_SNAPSHOTS_MAX`] snapshots.
    fn end_stuck_update(&mut self) {
        let changes = self.parser.sync_timeout().changes;
        let held = self.parser.sync_bytes_count();
        let is_still =
            self.is_updating() && self.waited.changes == changes && self.waited.held == held;
        self.waited = Waited {
            changes,
            held,
            snapshots: if is_still {
                self.waited.snapshots.saturating_add(1)
            } else {
                0
            },
        };
        if self.waited.snapshots >= UPDATE_SNAPSHOTS_MAX {
            self.end_update();
        }
    }

    /// The visible rows as the painter needs them. A row that did not change is the same [`std::sync::Arc`] as in
    /// the snapshot before.
    pub fn snapshot(&mut self) -> Snapshot {
        self.end_stuck_update();
        let shown = snapshot::of(&mut self.term, self.access, self.last.as_ref());
        let shot = shown.shot.clone();
        self.last = Some(shown);
        shot
    }
}

/// Adds `more` to `reports`, bounded per kind.
pub(crate) fn add_all(reports: &mut Vec<Report>, more: impl IntoIterator<Item = Report>) {
    for report in more {
        kept::push(reports, report, Kind::of_report);
    }
}

#[cfg(test)]
mod tests;
