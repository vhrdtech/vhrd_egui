//! Finding text in the screen and the scrollback (TERM-4).

mod walk;

use std::error::Error;

use alacritty_terminal::grid::{Dimensions as _, Scroll};
use alacritty_terminal::index::{Boundary, Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::search::{Match, RegexSearch};
use egui::{
    Align, EventFilter, Frame, Id, Key, KeyboardShortcut, Layout, Margin, Modifiers, Rect, Sense,
    Stroke, TextEdit, Ui, UiBuilder, pos2, vec2,
};
use ve_i18n::t;
use ve_theme::{ActionButton, Tip, UiExt as _};

use crate::model::Terminal;
use crate::shared::SharedTerminal;
use walk::{Hunt, Tally, count};

/// Most bytes of a search pattern.
pub const PATTERN_MAX: usize = 256;
/// Most matches counted; a pattern with more is only said to have more.
const COUNT_MAX: usize = 1_000;
/// Rows at the top of the screen that the search bar may cover; a match under it is brought further down.
const COVERED_ROWS: i32 = 3;
/// The width of the search bar, where the screen has it.
const BAR_WIDTH: f32 = 380.0;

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

/// The pattern searched last, compiled.
#[derive(Debug, Default)]
pub(crate) struct Search {
    kept: Option<(String, RegexSearch)>,
}

/// How many matches a pattern has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Count {
    /// Which one is selected, 1 for the newest; `None` when it is not among those counted.
    at: Option<usize>,
    /// All of them, at most one more than [`COUNT_MAX`].
    of: usize,
}

/// Why `error` came, in the words of its first cause, on one line.
fn reason(error: &dyn Error) -> String {
    let mut cause = error;
    while let Some(deeper) = cause.source() {
        cause = deeper;
    }
    // The parser draws the pattern first and gives the reason in the last line.
    let text = cause.to_string();
    let last = text.lines().last().unwrap_or_default().trim();
    last.strip_prefix("error: ").unwrap_or(last).to_owned()
}

impl Terminal {
    /// Goes to the next match of the regular expression `pattern`, on from the match before and around at the end. A
    /// match is selected and in view. A new pattern takes the match before too, so that it stays while the person
    /// types on. A pattern without a capital finds both cases.
    pub fn find(&mut self, pattern: &str, toward: Toward) -> Found {
        let mut hunt = match self.look(pattern, toward) {
            Ok(hunt) => hunt,
            Err(found) => return found,
        };
        loop {
            if let Some(found) = self.hunt(&mut hunt) {
                return found;
            }
        }
    }

    /// Starts [`Self::find`], which [`Self::hunt`] goes on with in parts; the error is what it says at once.
    pub(crate) fn look(&mut self, pattern: &str, toward: Toward) -> Result<Hunt, Found> {
        let is_same = |(kept, _): &(String, RegexSearch)| kept == pattern;
        let goes_on = self.search.kept.as_ref().is_some_and(is_same);
        if !goes_on {
            // Also after a bad pattern the one before is a new one, which stays at its match.
            self.search.kept = None;
            if pattern.is_empty() {
                self.term.selection = None;
                return Err(Found::Nothing);
            }
            if pattern.len() > PATTERN_MAX {
                let why = t!("search-too-long", max = PATTERN_MAX);
                return Err(Found::BadPattern(why));
            }
            let regex =
                RegexSearch::new(pattern).map_err(|error| Found::BadPattern(reason(&*error)))?;
            self.search.kept = Some((pattern.to_owned(), regex));
        }
        Ok(self.hunt_from(self.origin(toward, goes_on), toward))
    }

    /// Where a search starts: at the selection, or past it when it `goes_on`; else at the end of the view it leaves.
    fn origin(&self, toward: Toward, goes_on: bool) -> Point {
        let term = &self.term;
        let selection = term.selection.as_ref().and_then(|s| s.to_range(term));
        if let Some(selected) = selection {
            return match toward {
                _ if !goes_on => selected.start,
                Toward::Older => selected.start.sub(term, Boundary::None, 1),
                Toward::Newer => selected.start.add(term, Boundary::None, 1),
            };
        }
        let top = term.topmost_line() + (term.history_size() - term.grid().display_offset());
        match toward {
            Toward::Older => Point::new(top + (term.screen_lines() - 1), term.last_column()),
            Toward::Newer => Point::new(top, Column(0)),
        }
    }

    /// Selects `found` and scrolls it into view, clear of the search bar.
    fn show_match(&mut self, found: &Match) {
        let mut selection = Selection::new(SelectionType::Simple, *found.start(), Side::Left);
        selection.update(*found.end(), Side::Right);
        self.term.selection = Some(selection);
        let back = count(self.term.grid().display_offset());
        let rows = count(self.term.screen_lines());
        let row = found.start().line.0 + back;
        if !(COVERED_ROWS.min(rows - 1)..rows).contains(&row) {
            self.term.scroll_display(Scroll::Delta(rows / 2 - row));
        }
    }
}

/// The search bar over the top right of the screen.
#[derive(Debug, Default)]
pub(crate) struct SearchBar {
    /// The pattern, kept while the bar is closed.
    pattern: String,
    is_open: bool,
    /// The field takes the keyboard in the next frame.
    wants_keyboard: bool,
    /// What the last search said.
    said: Option<(Found, Option<Count>)>,
    /// What goes on in the next frame.
    work: Option<Work>,
}

/// A search under way, a part per frame.
#[derive(Clone, Copy, Debug)]
enum Work {
    Hunt(Hunt),
    /// The count after a match; `None` before its first part.
    Tally(Option<Tally>),
}

/// What the person asked of the bar in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Find(Toward),
    Close,
}

impl SearchBar {
    /// Opens the bar, with the pattern of last time.
    pub(crate) fn open(&mut self) {
        self.is_open = true;
        self.wants_keyboard = true;
        self.forget();
    }

    /// Forgets what the last search said and ends the one under way: for another terminal.
    pub(crate) fn forget(&mut self) {
        self.said = None;
        self.work = None;
    }

    /// Whether it is open.
    pub(crate) fn is_open(&self) -> bool {
        self.is_open
    }

    /// Draws the open bar over `screen` and searches `terminal` as the person types. A closed bar gives the keyboard
    /// back to the widget `owner`.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        terminal: &SharedTerminal,
        (screen, owner): (Rect, Id),
    ) {
        let field = owner.with("search");
        let mut asked = keys(ui, field);
        let tokens = ui.tokens();
        let width = BAR_WIDTH.min(screen.width());
        let corner = pos2(screen.right() - width, screen.top());
        let builder = UiBuilder::new()
            .id_salt("search")
            .max_rect(Rect::from_min_size(corner, vec2(width, screen.height())))
            .layout(Layout::top_down(Align::Min))
            // A click on its ground does not reach the screen under it.
            .sense(Sense::click_and_drag());
        let mut bar = ui.new_child(builder);
        bar.set_clip_rect(ui.clip_rect().intersect(screen));
        let frame = Frame::new()
            .fill(tokens.colors.surface_raised)
            .stroke(Stroke::new(tokens.stroke.thin, tokens.colors.line))
            .inner_margin(Margin::same(6));
        frame.show(&mut bar, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    asked = self.buttons(ui).or(asked);
                    if self.field(ui, field) {
                        asked = Some(Asked::Find(Toward::Older));
                    }
                });
            });
            ui.muted_label(self.line());
        });
        match asked {
            Some(Asked::Find(toward)) => {
                self.look(terminal, toward);
                ui.request_repaint();
            }
            Some(Asked::Close) => {
                self.is_open = false;
                self.work = None;
                ui.memory_mut(|memory| memory.request_focus(owner));
            }
            None => self.go_on(ui, terminal),
        }
    }

    /// Starts a search with its first part.
    fn look(&mut self, terminal: &SharedTerminal, toward: Toward) {
        self.forget();
        if self.pattern.is_empty() {
            return;
        }
        let begun: Result<_, Found> = terminal.with(|terminal| {
            let mut hunt = terminal.look(&self.pattern, toward)?;
            let found = terminal.hunt(&mut hunt);
            Ok((hunt, found))
        });
        match begun {
            Ok((hunt, None)) => self.work = Some(Work::Hunt(hunt)),
            Ok((_, Some(found))) | Err(found) => self.found(found),
        }
    }

    /// Does one part of the search under way and asks for the frame of the next.
    fn go_on(&mut self, ui: &Ui, terminal: &SharedTerminal) {
        let Some(work) = self.work.take() else {
            return;
        };
        ui.request_repaint();
        match work {
            Work::Hunt(mut hunt) => match terminal.with(|terminal| terminal.hunt(&mut hunt)) {
                Some(found) => self.found(found),
                None => self.work = Some(Work::Hunt(hunt)),
            },
            Work::Tally(tally) => {
                let (tally, count) = terminal.with(|terminal| {
                    let mut tally = tally.unwrap_or_else(|| terminal.tally_all());
                    let count = terminal.tally(&mut tally);
                    (tally, count)
                });
                match count {
                    Some(count) => self.said = Some((Found::Match, Some(count))),
                    None => self.work = Some(Work::Tally(Some(tally))),
                }
            }
        }
    }

    /// Takes the end of a search; a match is counted next.
    fn found(&mut self, found: Found) {
        self.work = (found == Found::Match).then_some(Work::Tally(None));
        self.said = Some((found, None));
    }

    /// The buttons, from the right: close, newer, older.
    fn buttons(&mut self, ui: &mut Ui) -> Option<Asked> {
        let key = |modifiers, key| {
            ui.ctx()
                .format_shortcut(&KeyboardShortcut::new(modifiers, key))
        };
        let [enter, shift_enter, escape] = [
            key(Modifiers::NONE, Key::Enter),
            key(Modifiers::SHIFT, Key::Enter),
            key(Modifiers::NONE, Key::Escape),
        ];
        let off = self.pattern.is_empty().then(|| t!("search-off"));
        let close = ActionButton::new(t!("search-close"), t!("search-close.tooltip")).key(escape);
        let newer = ActionButton::new(t!("search-newer"), t!("search-newer.tooltip"))
            .key(shift_enter)
            .disabled_because(off.clone());
        let older = ActionButton::new(t!("search-older"), t!("search-older.tooltip"))
            .key(enter)
            .disabled_because(off);
        let mut asked = None;
        for (button, act) in [
            (close, Asked::Close),
            (newer, Asked::Find(Toward::Newer)),
            (older, Asked::Find(Toward::Older)),
        ] {
            if ui.add(button).clicked() {
                asked = Some(act);
                // The click took the keyboard from the field.
                self.wants_keyboard = act != Asked::Close;
            }
        }
        asked
    }

    /// The field in the width that is left; whether the pattern changed.
    fn field(&mut self, ui: &mut Ui, id: Id) -> bool {
        let edit = TextEdit::singleline(&mut self.pattern)
            .id(id)
            .char_limit(PATTERN_MAX)
            .hint_text(t!("search-hint"))
            .desired_width(ui.available_width())
            .event_filter(EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                // Esc closes the bar; without this it only takes the keyboard away.
                escape: true,
                tab: false,
            });
        let response = ui.add(edit);
        let name = t!("search");
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_label(name.clone());
        });
        let response = Tip::new(name).text(t!("search.tooltip")).show(response);
        if std::mem::take(&mut self.wants_keyboard) {
            response.request_focus();
        }
        response.changed()
    }

    /// The line under the field: what the last search said, or how to go on.
    fn line(&self) -> String {
        match &self.said {
            None if self.work.is_some() => t!("search-running"),
            None => t!("search-keys"),
            Some((Found::Nothing, _)) => t!("search-nothing"),
            Some((Found::BadPattern(why), _)) => t!("search-bad", why = why.as_str()),
            Some((Found::Match, None)) => String::new(),
            Some((Found::Match, Some(count))) => said(*count),
        }
    }
}

/// `count` in words.
fn said(count: Count) -> String {
    match count {
        Count { of, .. } if of > COUNT_MAX => t!("search-many", max = COUNT_MAX),
        Count { at: Some(at), of } => t!("search-count", at = at, of = of),
        Count { at: None, of } => t!("search-all", of = of),
    }
}

/// Takes the bar's keys while its `field` has the keyboard. Esc also counts when nothing has it, as after a click on a
/// button of the bar.
fn keys(ui: &Ui, field: Id) -> Option<Asked> {
    let focused = ui.memory(egui::Memory::focused);
    if focused.is_some_and(|focused| focused != field) {
        return None;
    }
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::Escape) {
            return Some(Asked::Close);
        }
        focused?;
        // A pattern without modifiers also takes Shift, so that one goes first.
        if input.consume_key(Modifiers::SHIFT, Key::Enter) {
            return Some(Asked::Find(Toward::Newer));
        }
        let is_older = input.consume_key(Modifiers::NONE, Key::Enter);
        is_older.then_some(Asked::Find(Toward::Older))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Access, Size};

    /// Ten rows of history over a screen of five; each row is its number and a word.
    fn terminal() -> Terminal {
        let size = Size {
            columns: 20,
            rows: 5,
        };
        let mut terminal = Terminal::new(size, Access::PROGRAM);
        let rows: Vec<String> = (0..15)
            .map(|row| {
                let word = if row % 5 == 0 { "Rail" } else { "other" };
                format!("{row} {word}")
            })
            .collect();
        terminal.feed(rows.join("\r\n").as_bytes());
        terminal
    }

    /// The row selected, and whether it is in view.
    fn selected(terminal: &mut Terminal) -> (String, bool) {
        let text = terminal.selected_text().unwrap_or_default();
        let shot = terminal.snapshot();
        let is_in_view = shot
            .rows
            .iter()
            .any(|row| row.cells.iter().any(|cell| cell.is_selected));
        (text, is_in_view)
    }

    #[test]
    fn older_goes_up_through_the_scrollback_and_around() {
        let mut terminal = terminal();
        for expected in ["10 Rail", "5 Rail", "0 Rail", "10 Rail"] {
            assert_eq!(terminal.find(r"\d+ rail", Toward::Older), Found::Match);
            assert_eq!(selected(&mut terminal), (expected.to_owned(), true));
        }
    }

    #[test]
    fn newer_goes_back_down() {
        let mut terminal = terminal();
        terminal.find(r"\d+ rail", Toward::Older);
        terminal.find(r"\d+ rail", Toward::Older);
        assert_eq!(selected(&mut terminal).0, "5 Rail");
        terminal.find(r"\d+ rail", Toward::Newer);
        assert_eq!(selected(&mut terminal), ("10 Rail".to_owned(), true));
    }

    #[test]
    fn typing_on_stays_at_the_match() {
        let mut terminal = terminal();
        terminal.find("5 r", Toward::Older);
        assert_eq!(selected(&mut terminal).0, "5 R");
        terminal.find("5 rai", Toward::Older);
        assert_eq!(selected(&mut terminal).0, "5 Rai");
    }

    #[test]
    fn a_bad_pattern_on_the_way_keeps_the_match() {
        let mut terminal = terminal();
        for pattern in ["rail", "rail(", "rail"] {
            terminal.find(pattern, Toward::Older);
            let row = terminal.term.selection.as_ref();
            let row = row.and_then(|s| s.to_range(&terminal.term));
            // "10 Rail", four rows over the last.
            assert_eq!(row.map(|row| row.start.line.0), Some(0), "{pattern}");
        }
    }

    #[test]
    fn a_capital_makes_the_case_count() {
        let mut terminal = terminal();
        assert_eq!(terminal.find("RAIL", Toward::Older), Found::Nothing);
        assert_eq!(terminal.selected_text(), None);
        assert_eq!(terminal.find("Rail", Toward::Older), Found::Match);
    }

    #[test]
    fn a_bad_pattern_says_why() {
        let mut terminal = terminal();
        let Found::BadPattern(why) = terminal.find("rail(", Toward::Older) else {
            panic!("an open group is no pattern");
        };
        assert!(why.contains("unclosed group"), "{why}");
        assert!(!why.contains('\n'), "{why}");
        let long = "a".repeat(PATTERN_MAX + 1);
        let found = terminal.find(&long, Toward::Older);
        assert!(matches!(found, Found::BadPattern(_)), "{found:?}");
    }

    #[test]
    fn a_match_across_a_wrap_is_found() {
        let size = Size {
            columns: 5,
            rows: 3,
        };
        let mut terminal = Terminal::new(size, Access::PROGRAM);
        terminal.feed(b"abcdefgh");
        assert_eq!(terminal.find("defg", Toward::Older), Found::Match);
        assert_eq!(terminal.selected_text().as_deref(), Some("defg"));
    }

    #[test]
    fn matches_are_counted_from_the_newest() {
        let mut terminal = terminal();
        terminal.find("rail", Toward::Older);
        terminal.find("rail", Toward::Older);
        let expected = Count { at: Some(2), of: 3 };
        let mut tally = terminal.tally_all();
        assert_eq!(terminal.tally(&mut tally), Some(expected));
    }
}
