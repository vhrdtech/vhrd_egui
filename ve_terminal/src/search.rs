//! Finding text in the screen and the scrollback (TERM-4).

use egui::Ui;

use crate::model::Terminal;
use crate::shared::SharedTerminal;

/// Most bytes of a search pattern.
pub const PATTERN_MAX: usize = 256;

/// Which way a search goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    /// To older rows.
    Older,
    /// To newer rows.
    Newer,
}

/// What a search says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// A match: it is selected and in view.
    Match,
    /// No match in all rows.
    Nothing,
    /// The pattern is not a regular expression; why, in the words of the parser.
    BadPattern(String),
}

impl Terminal {
    /// Goes to the next match of the regular expression `pattern`, on from the match before.
    // TODO(TERM-4): alacritty's `RegexSearch`, kept while the pattern stays the same.
    pub fn find(&mut self, pattern: &str, toward: Toward) -> Found {
        let _ = (pattern, toward, &mut self.term);
        Found::Nothing
    }
}

/// The search bar over the top right of the screen.
#[derive(Debug, Default)]
pub(crate) struct SearchBar {
    /// The pattern, while the bar is open.
    pattern: Option<String>,
}

impl SearchBar {
    /// Opens the bar, with the pattern of last time.
    pub(crate) fn open(&mut self) {
        self.pattern.get_or_insert_default();
    }

    /// Whether it is open and takes the keyboard.
    pub(crate) fn is_open(&self) -> bool {
        self.pattern.is_some()
    }

    /// Draws the open bar and searches `terminal` as the person types.
    // TODO(TERM-4): the field, older and newer with Enter and Shift+Enter, the count, Esc closes.
    pub(crate) fn show(&mut self, ui: &mut Ui, terminal: &SharedTerminal) {
        let _ = (ui, terminal);
        self.pattern = None;
    }
}
