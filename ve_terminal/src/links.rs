//! Links in the text: web addresses, hyperlinks the program marked (OSC 8), and the app's own, drawn as chips (TERM-4).

use std::ops::Range;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Flags, Hyperlink};

use ve_theme::icons::Icon;

use crate::model::{Access, AppLinks};

/// Most bytes of a link's address; a longer one stays plain text.
pub const URI_MAX: usize = 2048;
/// Most characters of a name inside a link's text (`sw:12/a-name`); a longer one ends the link there.
pub const NAME_MAX: usize = 64;
/// Most digits of the number in an app's own link; a longer one is no link.
const DIGITS_MAX: usize = 18;
/// The schemes of a web address.
const WEB: [&str; 2] = ["https://", "http://"];

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A whole `http` or `https` address, shown before it is opened.
    Web(String),
    /// Something of the app: `12` for `sw:12`, `sw:12/a-name` and `scopewright:12`.
    App(String),
}

/// A link in a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSpan {
    /// The columns it covers.
    pub columns: Range<u16>,
    /// Where it leads.
    pub target: Target,
}

/// What the app says about one of its own links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    /// The target's name now, drawn over the link's cells. Without room for it the chip shows the link's number.
    pub name: String,
    /// The kind of the target, before the name.
    pub icon: Option<Icon>,
    /// What the target is and what a click does.
    pub tooltip: String,
    /// The target no longer exists: the chip is grey and a click does nothing.
    pub is_gone: bool,
    /// The target is highlighted elsewhere in the app: the chip lights up with it.
    pub is_lit: bool,
}

/// The app's names for its own links. Only a link that has a chip here is one: a plain click on it is kept from the
/// program, so the app answers for the links it gave out alone.
pub trait Links {
    /// The chip for `target`, the part after the scheme; `None` leaves plain text.
    fn chip(&self, target: &str) -> Option<Chip>;
}

/// No links of the app's own.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLinks;

impl Links for NoLinks {
    fn chip(&self, _target: &str) -> Option<Chip> {
        None
    }
}

/// What the pointer does on a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkUse {
    /// The link.
    pub target: Target,
    /// Whether it was clicked; otherwise the pointer is over it.
    pub is_clicked: bool,
}

/// The links on the screen whose top row is `first`: one list for each of its `rows`, from left to right, none over
/// another. The program's own hyperlinks go before links found in the text. An address over several rows is whole in
/// each of them, also where it starts above the screen or ends below it.
pub(crate) fn find<T: EventListener>(
    term: &Term<T>,
    first: Line,
    rows: u16,
    access: Access,
) -> Vec<Vec<LinkSpan>> {
    let mut found = vec![Vec::new(); usize::from(rows)];
    // The rows an address of URI_MAX bytes can take.
    let reach = i32::try_from(URI_MAX / term.columns() + 1).unwrap_or(i32::MAX);
    let last = (first + i32::from(rows) - 1_i32).min(term.bottommost_line());
    let highest = (first - reach).max(term.topmost_line());
    let lowest = (last + reach).min(term.bottommost_line());
    let mut line = first.max(term.topmost_line());
    while line > highest && is_wrapped(term, line - 1_i32) {
        line -= 1_i32;
    }
    while line <= last {
        let mut end = line;
        while end < lowest && is_wrapped(term, end) {
            end += 1_i32;
        }
        let mut text = Joined::new(term, line..end + 1_i32);
        text.take_hyperlinks(access);
        text.take_text(access);
        for (line, span) in text.links {
            let row = usize::try_from((line - first).0).ok();
            if let Some(row) = row.and_then(|row| found.get_mut(row)) {
                row.push(span);
            }
        }
        line = end + 1_i32;
    }
    for row in &mut found {
        row.sort_by_key(|span: &LinkSpan| span.columns.start);
    }
    found
}

/// Whether the row at `line` goes on in the next one.
pub(crate) fn is_wrapped<T>(term: &Term<T>, line: Line) -> bool {
    let last = Point::new(line, term.last_column());
    term.grid()[last].flags.contains(Flags::WRAPLINE)
}

/// One character of a line, and its cell.
struct Place {
    /// Where the character starts in the text.
    byte: usize,
    line: Line,
    columns: Range<u16>,
    hyperlink: Option<Hyperlink>,
    /// Whether a link has it already.
    is_taken: bool,
}

/// A line of the program, its wrapped rows joined.
struct Joined {
    text: String,
    places: Vec<Place>,
    links: Vec<(Line, LinkSpan)>,
}

impl Joined {
    fn new<T>(term: &Term<T>, lines: Range<Line>) -> Self {
        let mut text = String::new();
        let mut places = Vec::new();
        let spacers = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
        for line in (lines.start.0..lines.end.0).map(Line) {
            for column in 0..term.columns() {
                let cell = &term.grid()[Point::new(line, Column(column))];
                if cell.flags.intersects(spacers) {
                    continue;
                }
                let start = u16::try_from(column).unwrap_or(u16::MAX);
                let width = if cell.flags.contains(Flags::WIDE_CHAR) {
                    2
                } else {
                    1
                };
                places.push(Place {
                    byte: text.len(),
                    line,
                    columns: start..start.saturating_add(width),
                    hyperlink: cell.hyperlink(),
                    is_taken: false,
                });
                // Hidden text leads nowhere: the person cannot see it.
                let is_hidden = cell.flags.contains(Flags::HIDDEN);
                text.push(if is_hidden { ' ' } else { cell.c });
                if !is_hidden {
                    text.extend(cell.zerowidth().into_iter().flatten());
                }
            }
        }
        Self {
            text,
            places,
            links: Vec::new(),
        }
    }

    /// Takes the links the program marked (OSC 8) whose scheme is allowed.
    fn take_hyperlinks(&mut self, access: Access) {
        let mut start = 0;
        while let Some(place) = self.places.get(start) {
            let link = place.hyperlink.clone();
            let rest = self.places.iter().skip(start);
            let count = rest.take_while(|place| place.hyperlink == link).count();
            let end = start + count.max(1);
            if let Some(target) = link.and_then(|link| marked(link.uri(), access.app_links)) {
                self.take(start..end, &target);
            }
            start = end;
        }
    }

    /// Takes the addresses and the app's short links in the text.
    fn take_text(&mut self, access: Access) {
        let mut before = None;
        let mut taken = 0;
        let mut links = Vec::new();
        for (at, c) in self.text.char_indices() {
            let is_start = at >= taken && !before.is_some_and(is_word);
            before = Some(c);
            if !is_start {
                continue;
            }
            let rest = self.text.get(at..).unwrap_or_default();
            let link = web(rest).or_else(|| short(rest, access.app_links?));
            if let Some((length, target)) = link {
                taken = at + length;
                links.push((at..taken, target));
            }
        }
        for (bytes, target) in links {
            let start = self.places.partition_point(|p| p.byte < bytes.start);
            let end = self.places.partition_point(|p| p.byte < bytes.end);
            self.take(start..end, &target);
        }
    }

    /// Makes `places` a link to `target`, a span per row; not when another link has some of them.
    fn take(&mut self, places: Range<usize>, target: &Target) {
        let Some(places) = self.places.get_mut(places) else {
            return;
        };
        if places.iter().any(|place| place.is_taken) {
            return;
        }
        for row in places.chunk_by_mut(|a, b| a.line == b.line) {
            row.iter_mut().for_each(|place| place.is_taken = true);
            if let (Some(first), Some(last)) = (row.first(), row.last()) {
                let span = LinkSpan {
                    columns: first.columns.start..last.columns.end,
                    target: target.clone(),
                };
                self.links.push((first.line, span));
            }
        }
    }
}

/// Whether a link cannot start right after `c`: it is inside a word or an address.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '@')
}

/// Whether `c` can stand in a web address. Signs that draw nothing or turn the text around cannot, so that the address
/// shown is the one opened.
fn is_address(c: char) -> bool {
    match c {
        '<' | '>' | '"' | '{' | '}' | '|' | '\\' | '^' | '`' => false,
        // The Hangul fillers: letters without a picture.
        '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}' => false,
        _ => c.is_ascii_graphic() || (!c.is_ascii() && c.is_alphanumeric()),
    }
}

/// What comes after `http://` or `https://`.
fn after_scheme(text: &str) -> Option<&str> {
    WEB.iter().find_map(|scheme| {
        let start = text.get(..scheme.len())?;
        let is_web = start.eq_ignore_ascii_case(scheme);
        is_web.then(|| text.get(scheme.len()..)).flatten()
    })
}

/// Where a hyperlink of the program leads; `None` for another scheme, a too long or a deceptive address.
fn marked(uri: &str, app: Option<AppLinks>) -> Option<Target> {
    if uri.len() > URI_MAX {
        return None;
    }
    if let Some(host) = after_scheme(uri) {
        let is_whole = !host.is_empty() && uri.chars().all(is_address);
        return is_whole.then(|| Target::Web(uri.to_owned()));
    }
    let number = uri.strip_prefix(app?.scheme)?.strip_prefix(':')?;
    let (length, target) = numbered(number)?;
    (length == number.len()).then_some(target)
}

/// The web address `text` starts with and its length.
fn web(text: &str) -> Option<(usize, Target)> {
    let after = after_scheme(text)?;
    let scheme = text.len() - after.len();
    let is_host = |c: char| c.is_alphanumeric() || c == '[';
    if !after.starts_with(is_host) {
        return None;
    }
    let end = Some(address_end(after)).filter(|end| *end > 0)?;
    let length = scheme + end;
    let address = text.get(..length).filter(|a| a.len() <= URI_MAX)?;
    Some((length, Target::Web(address.to_owned())))
}

/// Where the address at the start of `text` ends: before a bracket it did not open, and without the punctuation of
/// the sentence around it.
fn address_end(text: &str) -> usize {
    let mut open = Vec::new();
    let mut end = 0;
    for c in text.chars() {
        let is_part = match c {
            '(' | '[' => {
                open.push(c);
                true
            }
            ')' => open.pop() == Some('('),
            ']' => open.pop() == Some('['),
            _ => is_address(c),
        };
        if !is_part {
            break;
        }
        end += c.len_utf8();
    }
    let address = text.get(..end).unwrap_or_default();
    let around = ['.', ',', ';', ':', '!', '?', '\'', '(', '['];
    address.trim_end_matches(around).len()
}

/// The app's own link in its short form that `text` starts with, and its length.
fn short(text: &str, app: AppLinks) -> Option<(usize, Target)> {
    let number = text.strip_prefix(app.short)?.strip_prefix(':')?;
    let (length, target) = numbered(number)?;
    Some((text.len() - number.len() + length, target))
}

/// The number `text` starts with, with or without a name after it (`12`, `12/a-name`), and the length of both.
fn numbered(text: &str) -> Option<(usize, Target)> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let (number, rest) = text.split_at_checked(digits)?;
    let goes_on = rest.starts_with(|c: char| c.is_alphanumeric() || c == '_');
    if !(1..=DIGITS_MAX).contains(&digits) || goes_on {
        return None;
    }
    let is_name = |c: &char| c.is_alphanumeric() || matches!(c, '-' | '_');
    let name = rest.strip_prefix('/').map_or(0, |name| {
        let name = name.chars().take_while(is_name).take(NAME_MAX);
        name.map(char::len_utf8).sum::<usize>()
    });
    // A slash without a name after it is not part of the link.
    let length = if name == 0 { digits } else { digits + 1 + name };
    Some((length, Target::App(number.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Size, Terminal};

    const APP: Access = Access {
        app_links: Some(AppLinks {
            short: "sw",
            scheme: "scopewright",
        }),
        ..Access::PROGRAM
    };

    /// Each link of a screen of `columns` by 4 that shows `text`: its row, its cells and where it leads.
    fn links(columns: u16, text: &str) -> Vec<(usize, Range<u16>, Target)> {
        let mut terminal = Terminal::new(Size { columns, rows: 4 }, APP);
        terminal.feed(text.as_bytes());
        let back = i32::try_from(terminal.term.grid().display_offset()).expect("a short text");
        let rows = find(&terminal.term, Line(-back), 4, APP);
        assert_eq!(rows.len(), 4, "a list for each row");
        let rows = rows.into_iter().enumerate();
        rows.flat_map(|(row, spans)| {
            spans
                .into_iter()
                .map(move |span| (row, span.columns, span.target))
        })
        .collect()
    }

    fn targets(text: &str) -> Vec<Target> {
        let links = links(120, text).into_iter();
        links.map(|(_, _, target)| target).collect()
    }

    fn web(address: &str) -> Target {
        Target::Web(address.to_owned())
    }

    fn app(number: &str) -> Target {
        Target::App(number.to_owned())
    }

    #[test]
    fn addresses_end_before_the_sentence_around_them() {
        for (text, address) in [
            ("see https://a.example/b.", "https://a.example/b"),
            ("(http://a.example/b)", "http://a.example/b"),
            ("[x](https://a.example/b), y", "https://a.example/b"),
            ("https://a.example/b_(c).", "https://a.example/b_(c)"),
            (
                "<https://a.example/?q=1&r=2#s>",
                "https://a.example/?q=1&r=2#s",
            ),
            ("\"https://a.example\"", "https://a.example"),
            ("HTTPS://a.example!", "HTTPS://a.example"),
        ] {
            assert_eq!(targets(text), [web(address)], "{text}");
        }
    }

    #[test]
    fn other_schemes_and_bare_names_stay_text() {
        let text = "file:///etc/passwd ftp://a.example a.example https:// https://[ javascript:x xhttp://a.example";
        assert_eq!(targets(text), []);
    }

    #[test]
    fn the_short_form_is_a_link_with_and_without_a_name() {
        let text = "sw:12, sw:13/rail-dip. sw:14/ (sw:15) answer:16 sw:x sw:17a";
        assert_eq!(targets(text), ["12", "13", "14", "15"].map(app));
        let spans = links(40, "sw:13/rail-dip.");
        assert_eq!(spans, [(0, 0..14, app("13"))]);
    }

    #[test]
    fn an_app_without_links_has_none() {
        let mut terminal = Terminal::new(Size::CONSOLE, Access::PROGRAM);
        terminal.feed(b"sw:12 \x1b]8;;scopewright:12\x1b\\x\x1b]8;;\x1b\\");
        let rows = find(&terminal.term, Line(0), 24, Access::PROGRAM);
        assert!(rows.iter().all(Vec::is_empty), "{rows:?}");
    }

    #[test]
    fn a_marked_link_goes_before_the_text_under_it() {
        let marked = |uri: &str, text: &str| format!("\x1b]8;;{uri}\x1b\\{text}\x1b]8;;\x1b\\");
        let text = marked("https://b.example/c", "https://a.example");
        assert_eq!(targets(&text), [web("https://b.example/c")]);
        let text = marked("scopewright:12", "the dip");
        assert_eq!(links(40, &text), [(0, 0..7, app("12"))]);
        assert_eq!(targets(&marked("file:///etc/passwd", "a file")), []);
        let turned = marked("https://a.example/\u{202e}gpj", "a picture");
        assert_eq!(targets(&turned), []);
        for filler in ['\u{115f}', '\u{1160}', '\u{3164}', '\u{ffa0}'] {
            let unseen = marked(&format!("https://a.example/{filler}x"), "a picture");
            assert_eq!(targets(&unseen), [], "{filler:?}");
        }
    }

    #[test]
    fn a_wrapped_address_is_whole_in_each_row() {
        let whole = web("https://a.example/bcdef");
        let expected = [(0, 2..10, whole.clone()), (1, 0..10, whole.clone())];
        let found = links(10, "> https://a.example/bcdef end");
        assert_eq!(found.get(..2), Some(expected.as_slice()));
        assert_eq!(found.get(2..), Some([(2, 0..5, whole)].as_slice()));
    }

    #[test]
    fn an_address_that_starts_above_the_screen_is_whole() {
        let found = links(10, "https://a.example/b\r\n1\r\n2\r\n3");
        assert_eq!(found, [(0, 0..9, web("https://a.example/b"))]);
    }

    #[test]
    fn a_too_long_address_stays_text() {
        let long = format!("https://a.example/{}", "b".repeat(URI_MAX));
        let mut terminal = Terminal::new(Size::CONSOLE, APP);
        terminal.feed(long.as_bytes());
        let back = i32::try_from(terminal.term.history_size()).expect("a short text");
        let rows = find(&terminal.term, Line(-back), 24, APP);
        assert!(rows.iter().all(Vec::is_empty), "{rows:?}");
    }

    #[test]
    fn a_wide_character_before_a_link_counts_two_cells() {
        assert_eq!(links(40, "漢 sw:1"), [(0, 3..7, app("1"))]);
    }
}
