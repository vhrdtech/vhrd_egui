//! The grid behind the escape codes, and what the program said beside its text (TERM-1).

use std::fmt;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::{Config, Osc52, Term};
use alacritty_terminal::vte::ansi::Processor;

use crate::snapshot::{self, Snapshot};
use crate::status::{Scan, Status};

/// Most lines kept above the screen.
pub const SCROLLBACK_MAX: usize = 10_000;
/// Most reports waiting to be read; later ones are dropped, so a program that floods queries gets no answer to each.
pub const ANSWERS_MAX: usize = 64;
/// Most bytes a program may put on the clipboard at once; a longer text is refused whole.
pub const CLIPBOARD_MAX: usize = 64 * 1024;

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

/// Takes alacritty's events; the terminal turns them into reports.
pub(crate) struct Events {
    sender: SyncSender<Event>,
}

impl EventListener for Events {
    fn send_event(&self, event: Event) {
        // A full queue drops the event, as ANSWERS_MAX says; a dropped terminal needs none.
        match self.sender.try_send(event) {
            Ok(()) | Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {}
        }
    }
}

/// A terminal fed with the bytes of a program or a port.
pub struct Terminal {
    pub(crate) term: Term<Events>,
    parser: Processor,
    events: Receiver<Event>,
    scan: Scan,
    access: Access,
    size: Size,
    last: Option<Snapshot>,
}

impl fmt::Debug for Terminal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terminal")
            .field("size", &self.size)
            .field("access", &self.access)
            .finish_non_exhaustive()
    }
}

impl Terminal {
    /// An empty terminal of `size` whose program may do what `access` says.
    #[must_use]
    pub fn new(size: Size, access: Access) -> Self {
        let size = size.at_least_one();
        let (sender, events) = sync_channel(ANSWERS_MAX);
        let config = Config {
            scrolling_history: SCROLLBACK_MAX,
            kitty_keyboard: true,
            osc52: if access.clipboard {
                Osc52::OnlyCopy
            } else {
                Osc52::Disabled
            },
            ..Config::default()
        };
        Self {
            term: Term::new(config, &size, Events { sender }),
            parser: Processor::new(),
            events,
            scan: Scan::default(),
            access,
            size,
            last: None,
        }
    }

    /// Takes bytes of the program and gives what it said beside its text, at most [`ANSWERS_MAX`] at once.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Report> {
        self.parser.advance(&mut self.term, bytes);
        let mut reports = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            reports.extend(self.report(event));
        }
        if self.access.status {
            self.scan.feed(bytes, &mut |report| reports.push(report));
        }
        reports.truncate(ANSWERS_MAX);
        reports
    }

    /// The report for `event`, when the access allows one.
    // TODO(TERM-1): answer colour and size requests.
    fn report(&self, event: Event) -> Option<Report> {
        match event {
            Event::PtyWrite(text) => Some(Report::Answer(text.into_bytes())),
            Event::Bell => Some(Report::Bell),
            Event::Title(title) if self.access.status => Some(Report::Title(Some(title))),
            Event::ResetTitle if self.access.status => Some(Report::Title(None)),
            Event::ClipboardStore(_, text)
                if self.access.clipboard && text.len() <= CLIPBOARD_MAX =>
            {
                Some(Report::Clipboard(text))
            }
            _ => None,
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

    /// Empties the screen and the scrollback.
    pub fn clear(&mut self) {
        *self = Self::new(self.size, self.access);
    }

    /// The visible rows as the painter needs them. A row that did not change is the same [`std::sync::Arc`] as in
    /// the snapshot before.
    // TODO(TERM-1): read only the rows alacritty marks as damaged.
    pub fn snapshot(&mut self) -> Snapshot {
        let next = snapshot::of(&self.term, self.access, self.last.as_ref());
        self.last = Some(next.clone());
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small(access: Access) -> Terminal {
        Terminal::new(
            Size {
                columns: 10,
                rows: 3,
            },
            access,
        )
    }

    #[test]
    fn bytes_become_rows() {
        let mut terminal = small(Access::DEVICE);
        assert_eq!(
            terminal.feed(b"boot\r\n\x1b[31mERR\x1b[0m ok\r\n10%\r50%"),
            []
        );
        let shot = terminal.snapshot();
        let rows: Vec<String> = shot.rows.iter().map(|row| row.text()).collect();
        assert_eq!(rows, ["boot", "ERR ok", "50%"]);
    }

    #[test]
    fn a_cursor_query_is_answered() {
        let mut terminal = small(Access::DEVICE);
        let reports = terminal.feed(b"ab\x1b[6n");
        assert_eq!(reports, [Report::Answer(b"\x1b[1;3R".to_vec())]);
    }

    #[test]
    fn a_device_reaches_neither_title_nor_clipboard() {
        let bytes = b"\x1b]0;mine\x07\x1b]52;c;aGVsbG8=\x07";
        assert_eq!(small(Access::DEVICE).feed(bytes), []);
        let expected = [
            Report::Title(Some("mine".to_owned())),
            Report::Clipboard("hello".to_owned()),
        ];
        assert_eq!(small(Access::PROGRAM).feed(bytes), expected);
    }
}
