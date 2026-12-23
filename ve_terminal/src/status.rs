//! What a program says it is doing: OSC 7501 and OSC 9, which alacritty's parser drops (TERM-1). The same scan bounds
//! the sequences that parser keeps whole and the characters it repeats, and finds the one size request it does not
//! know.

use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

use crate::model::Report;

/// Most bytes of one of these sequences; a longer one is skipped to its end.
pub const SCAN_MAX: usize = 8 * 1024;
/// Most characters kept of each text in them; the rest is cut.
pub const TEXT_MAX: usize = 256;
/// Most bytes of any operating system command. alacritty's parser keeps one whole until it ends, so a longer one is
/// cancelled and the rest of it withheld. A clipboard text cut here is still over [`crate::CLIPBOARD_MAX`], thus
/// refused whole.
pub(crate) const OSC_MAX: usize = 128 * 1024;
/// Most parameter bytes kept of a control sequence: one more than the request looked for has.
const PARAMETERS_MAX: usize = 3;

const BEL: u8 = 0x07;
/// Cancels a sequence.
pub(crate) const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;
const ESC: u8 = 0x1b;

/// Base64 with or without its padding.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// What a program is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// It waits for its next task.
    Idle,
    /// It works.
    Working,
    /// It waits for an answer of the person.
    Blocked,
    /// It has finished its task.
    Done,
    /// It stopped at an error.
    Error,
}

/// A program's status (OSC 7501).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// What it is doing; `None` when it took its status back.
    pub phase: Option<Phase>,
    /// What it works on, in its own words; control characters removed. Empty when it did not say.
    pub text: String,
}

/// What the scan found at the end of a [`Step`].
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// A status or a notice.
    Said(Report),
    /// The request for the size of a cell (CSI 16 t).
    CellSize,
    /// A command over [`OSC_MAX`]: the parser needs a [`CAN`] after this step.
    TooLong,
    /// The end of any other command: its answer comes before what the next one changes.
    CommandEnd,
    /// The request to repeat the last character so often (CSI b). Its last byte is withheld from the parser.
    Repeat(u16),
    /// The reset of the whole terminal (ESC c).
    Reset,
}

/// A piece of the bytes, cut where the scan found something, so that answers keep the order of their requests.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Step<'a> {
    /// What alacritty's parser gets.
    pub(crate) pass: &'a [u8],
    /// What ended with it.
    pub(crate) found: Option<Found>,
}

/// Where in a sequence the bytes are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    /// In plain text, or in a sequence that matters to alacritty only.
    #[default]
    Text,
    /// After an ESC; it may be the first half of the ST that ends a command.
    Escape { ends_command: bool },
    /// In a control sequence (CSI).
    Control,
    /// In an operating system command (OSC).
    Command,
    /// In the rest of a command that was too long.
    Skipped,
}

/// The first parameter of a control sequence, counted as alacritty's parser counts it.
#[derive(Clone, Copy, Debug, Default)]
struct First {
    number: u16,
    is_over: bool,
    /// The sequence has a mark that gives its last byte another meaning.
    is_marked: bool,
}

impl First {
    fn take(&mut self, byte: u8) {
        match byte {
            b'0'..=b'9' if !self.is_over => {
                let digit = u16::from(byte - b'0');
                self.number = self.number.saturating_mul(10).saturating_add(digit);
            }
            b':' | b';' => self.is_over = true,
            b' '..=b'/' | b'<'..=b'?' => self.is_marked = true,
            _ => {}
        }
    }
}

/// Finds the sequences in bytes that arrive cut anywhere.
#[derive(Debug, Default)]
pub(crate) struct Scan {
    state: State,
    /// The bytes of the sequence so far, at most [`SCAN_MAX`].
    open: Vec<u8>,
    /// How many bytes the command has, also those not kept.
    length: usize,
    first: First,
}

impl Scan {
    /// Takes `bytes` up to the next find, and gives them with the bytes that are left.
    pub(crate) fn step<'a>(&mut self, bytes: &'a [u8]) -> (Step<'a>, &'a [u8]) {
        let bytes = self.skip(bytes);
        for (at, byte) in (1..).zip(bytes) {
            if let Some(found) = self.take(*byte) {
                let (_, rest) = bytes.split_at(at);
                let withheld = usize::from(matches!(found, Found::Repeat(_)));
                let (pass, _) = bytes.split_at(at - withheld);
                let found = Some(found);
                return (Step { pass, found }, rest);
            }
        }
        let step = Step {
            pass: bytes,
            found: None,
        };
        (step, &[])
    }

    /// Withholds the rest of a command that was too long; the ESC that may end it is passed on.
    fn skip<'a>(&mut self, bytes: &'a [u8]) -> &'a [u8] {
        if self.state != State::Skipped {
            return bytes;
        }
        let end = bytes
            .iter()
            .position(|byte| matches!(*byte, BEL | CAN | SUB | ESC));
        let Some(end) = end else {
            return &[];
        };
        self.state = State::Text;
        let (_, rest) = bytes.split_at(end);
        match rest.split_first() {
            Some((&ESC, _)) | None => rest,
            Some((_, after)) => after,
        }
    }

    fn take(&mut self, byte: u8) -> Option<Found> {
        match self.state {
            State::Text | State::Skipped => {
                if byte == ESC {
                    self.escape(false);
                }
                None
            }
            State::Escape { ends_command } => self.after_escape(byte, ends_command),
            State::Control => self.in_control(byte),
            State::Command => self.in_command(byte),
        }
    }

    fn escape(&mut self, ends_command: bool) {
        self.state = State::Escape { ends_command };
    }

    fn begin(&mut self, state: State) {
        self.state = state;
        self.open.clear();
        self.length = 0;
        self.first = First::default();
    }

    fn after_escape(&mut self, byte: u8, ends_command: bool) -> Option<Found> {
        match byte {
            b'[' => self.begin(State::Control),
            b']' => self.begin(State::Command),
            b'\\' if ends_command => return self.end_command(),
            b'c' => {
                self.state = State::Text;
                return Some(Found::Reset);
            }
            ESC => self.escape(false),
            CAN | SUB | b' '..=b'~' => self.state = State::Text,
            // alacritty's parser stays after the ESC, too.
            _ => {}
        }
        None
    }

    fn in_control(&mut self, byte: u8) -> Option<Found> {
        match byte {
            ESC => self.escape(false),
            CAN | SUB => self.state = State::Text,
            b' '..=b'?' => {
                self.first.take(byte);
                if self.open.len() < PARAMETERS_MAX {
                    self.open.push(byte);
                }
            }
            b'@'..=b'~' => {
                self.state = State::Text;
                return self.end_control(byte);
            }
            _ => {}
        }
        None
    }

    /// What the control sequence is that ends with `last`.
    fn end_control(&self, last: u8) -> Option<Found> {
        match last {
            b't' if self.open == b"16" => Some(Found::CellSize),
            b'b' if !self.first.is_marked => Some(Found::Repeat(self.first.number.max(1))),
            _ => None,
        }
    }

    fn in_command(&mut self, byte: u8) -> Option<Found> {
        match byte {
            BEL => return self.end_command().or(Some(Found::CommandEnd)),
            // alacritty's parser carries the command out at each of these, whatever comes next.
            ESC => {
                self.escape(true);
                return Some(Found::CommandEnd);
            }
            CAN | SUB => {
                self.state = State::Text;
                return Some(Found::CommandEnd);
            }
            _ => {
                self.length += 1;
                if self.length > OSC_MAX {
                    self.begin(State::Skipped);
                    return Some(Found::TooLong);
                }
                if self.length <= SCAN_MAX {
                    self.open.push(byte);
                }
            }
        }
        None
    }

    fn end_command(&mut self) -> Option<Found> {
        self.state = State::Text;
        if self.length > SCAN_MAX {
            return None;
        }
        command(&self.open).map(Found::Said)
    }
}

/// The report of the command `body`, without its start and end.
fn command(body: &[u8]) -> Option<Report> {
    if let Some(fields) = body.strip_prefix(b"7501;") {
        return status(fields).map(Report::Status);
    }
    let text = String::from_utf8_lossy(body.strip_prefix(b"9;")?);
    if is_console_command(&text) {
        return None;
    }
    let text = clean(&text);
    (!text.is_empty()).then_some(Report::Notice(text))
}

/// Whether `text` is one of the numbered commands that some consoles take after the same `9;`, such as `4;1;50` for a
/// progress of 50 %. They are no message for the person.
fn is_console_command(text: &str) -> bool {
    let number = text.split_once(';').map(|(number, _)| number.parse::<u8>());
    matches!(number, Some(Ok(1..=12)))
}

/// The status in `fields`, `key=value` between colons. An unknown key is skipped, a bad field drops all of them.
fn status(fields: &[u8]) -> Option<Status> {
    let fields = std::str::from_utf8(fields).ok()?;
    let mut state = None;
    let mut text = String::new();
    for field in fields.split(':') {
        match field.split_once('=')? {
            ("state", "clear") => state = Some(None),
            ("state", value) => state = Some(Some(phase(value)?)),
            ("msg", value) => {
                let bytes = BASE64.decode(value).ok()?;
                text = clean(std::str::from_utf8(&bytes).ok()?);
            }
            _ => {}
        }
    }
    let phase = state?;
    if phase.is_none() {
        text.clear();
    }
    Some(Status { phase, text })
}

/// The phase named `value`; `None` when there is no such name.
fn phase(value: &str) -> Option<Phase> {
    Some(match value {
        "idle" => Phase::Idle,
        "working" => Phase::Working,
        "blocked" => Phase::Blocked,
        "done" => Phase::Done,
        "error" => Phase::Error,
        _ => return None,
    })
}

/// Whether `c` has no width and may make a text read other than it is: zero-width signs and those that turn the
/// direction of the text.
fn is_hidden_sign(c: char) -> bool {
    matches!(
        c,
        '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
    )
}

/// `text` without control characters and hidden signs, at most [`TEXT_MAX`] characters of it.
pub(crate) fn clean(text: &str) -> String {
    let kept = text
        .chars()
        .filter(|c| !c.is_control() && !is_hidden_sign(*c));
    kept.take(TEXT_MAX).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that `scan` finds in `bytes` but the ends of other commands, and what it passes on.
    fn run(scan: &mut Scan, mut bytes: &[u8]) -> (Vec<Found>, Vec<u8>) {
        let (mut found, mut passed) = (Vec::new(), Vec::new());
        while !bytes.is_empty() {
            let (step, rest) = scan.step(bytes);
            passed.extend_from_slice(step.pass);
            found.extend(step.found.filter(|found| *found != Found::CommandEnd));
            bytes = rest;
        }
        (found, passed)
    }

    fn found(bytes: &[u8]) -> Vec<Found> {
        run(&mut Scan::default(), bytes).0
    }

    fn said(phase: Option<Phase>, text: &str) -> Vec<Found> {
        let text = text.to_owned();
        vec![Found::Said(Report::Status(Status { phase, text }))]
    }

    fn notice(text: &str) -> Vec<Found> {
        vec![Found::Said(Report::Notice(text.to_owned()))]
    }

    fn with_message(text: &str) -> Vec<u8> {
        let text = BASE64.encode(text);
        format!("\x1b]7501;state=working:msg={text}\x07").into_bytes()
    }

    #[test]
    fn a_status_is_found_wherever_it_is_cut() {
        let states = [
            ("idle", Some(Phase::Idle)),
            ("working", Some(Phase::Working)),
            ("blocked", Some(Phase::Blocked)),
            ("done", Some(Phase::Done)),
            ("error", Some(Phase::Error)),
        ];
        for (name, phase) in states {
            for end in ["\x07", "\x1b\\"] {
                let bytes = format!("a\x1b]7501;state={name}:msg=YnVpbGQ={end}b");
                for cut in 0..=bytes.len() {
                    let (first, second) = bytes.as_bytes().split_at(cut);
                    let mut scan = Scan::default();
                    let (mut all, mut passed) = run(&mut scan, first);
                    let (more, rest) = run(&mut scan, second);
                    all.extend(more);
                    passed.extend(rest);
                    assert_eq!(all, said(phase, "build"), "{name} cut at {cut}");
                    assert_eq!(passed, bytes.as_bytes(), "{name} cut at {cut}");
                }
            }
        }
    }

    #[test]
    fn a_notice_is_found_wherever_it_is_cut() {
        for bytes in ["\x1b]9;Wait; für dich\x07", "\x1b]9;Wait; für dich\x1b\\"] {
            for cut in 0..=bytes.len() {
                let (first, second) = bytes.as_bytes().split_at(cut);
                let mut scan = Scan::default();
                let mut all = run(&mut scan, first).0;
                all.extend(run(&mut scan, second).0);
                assert_eq!(all, notice("Wait; für dich"), "cut at {cut}");
            }
        }
    }

    #[test]
    fn a_cleared_status_has_no_text() {
        assert_eq!(found(b"\x1b]7501;state=clear\x07"), said(None, ""));
        assert_eq!(
            found(b"\x1b]7501;state=clear:msg=YnVpbGQ=\x07"),
            said(None, "")
        );
    }

    #[test]
    fn unknown_keys_are_skipped_and_bad_fields_drop_the_status() {
        let working = Some(Phase::Working);
        let good = [
            "app=x:state=working:pid=1",
            "state=working:msg=YnVpbGQ:x=",
            "msg=YnVpbGQ=:state=working",
        ];
        let texts = ["", "build", "build"];
        for (fields, text) in good.iter().zip(texts) {
            let bytes = format!("\x1b]7501;{fields}\x07");
            assert_eq!(found(bytes.as_bytes()), said(working, text), "{fields}");
        }
        // The last one is a byte that is no UTF-8.
        let bad = [
            "",
            "state=thinking",
            "msg=YnVpbGQ=",
            "state=working:msg",
            "state=working:msg=!",
            "state=working:msg=/w==",
        ];
        for fields in bad {
            let bytes = format!("\x1b]7501;{fields}\x07");
            assert_eq!(found(bytes.as_bytes()), [], "{fields}");
        }
    }

    #[test]
    fn texts_lose_control_characters_and_are_cut() {
        let working = Some(Phase::Working);
        let bytes = with_message("a\x1b[31mb\nc\u{9b}d");
        assert_eq!(found(&bytes), said(working, "a[31mbcd"));
        let bytes = with_message(&"ä".repeat(TEXT_MAX + 1));
        assert_eq!(found(&bytes), said(working, &"ä".repeat(TEXT_MAX)));
        let long = format!("\x1b]9;{}\x07", "n".repeat(TEXT_MAX + 1));
        assert_eq!(found(long.as_bytes()), notice(&"n".repeat(TEXT_MAX)));
    }

    #[test]
    fn a_progress_is_no_notice() {
        assert_eq!(found(b"\x1b]9;4;1;50\x07"), []);
        assert_eq!(found(b"\x1b]9;\x07"), []);
        assert_eq!(
            found(b"\x1b]9;2 files; 1 error\x07"),
            notice("2 files; 1 error")
        );
    }

    #[test]
    fn a_long_sequence_is_skipped_to_its_end() {
        let body = |length: usize| {
            let mut body = b"9;".to_vec();
            body.resize(length, b'x');
            [b"\x1b]".as_slice(), &body, b"\x07"].concat()
        };
        assert_eq!(found(&body(SCAN_MAX)), notice(&"x".repeat(TEXT_MAX)));
        let mut scan = Scan::default();
        assert_eq!(run(&mut scan, &body(SCAN_MAX + 1)).0, []);
        assert!(scan.open.len() <= SCAN_MAX);
        assert_eq!(run(&mut scan, b"\x1b]9;next\x07").0, notice("next"));
    }

    #[test]
    fn an_endless_command_is_withheld_from_the_parser() {
        for (end, passed_end) in [("\x07", ""), ("\x1b\\", "\x1b\\")] {
            let mut scan = Scan::default();
            let mut bytes = b"\x1b]52;c;".to_vec();
            bytes.resize(OSC_MAX + 1000, b'A');
            let (all, passed) = run(&mut scan, &bytes);
            assert_eq!(all, [Found::TooLong]);
            // ESC and ] are not part of its length.
            assert_eq!(passed.len(), OSC_MAX + 1 + 2);
            let (all, passed) = run(&mut scan, format!("AAA{end}text").as_bytes());
            assert_eq!(all, []);
            assert_eq!(passed, format!("{passed_end}text").as_bytes());
        }
    }

    #[test]
    fn a_cancelled_or_broken_off_command_says_nothing() {
        assert_eq!(found(b"\x1b]9;one\x18\x07"), []);
        assert_eq!(found(b"\x1b]9;one\x1b[0m\\"), []);
        assert_eq!(found(b"\x1b]9;one\x1b]9;two\x07"), notice("two"));
    }

    #[test]
    fn only_the_cell_size_request_is_found_among_control_sequences() {
        assert_eq!(found(b"\x1b[16t"), [Found::CellSize]);
        assert_eq!(found(b"\x1b[14t\x1b[116t\x1b[1600t\x1b[16m16t"), []);
    }
    #[test]
    fn a_repeat_is_counted_wherever_it_is_cut() {
        let bytes = b"a\x1b[65535b";
        for cut in 0..=bytes.len() {
            let (first, second) = bytes.split_at(cut);
            let mut scan = Scan::default();
            let (mut all, mut passed) = run(&mut scan, first);
            let (more, rest) = run(&mut scan, second);
            all.extend(more);
            passed.extend(rest);
            assert_eq!(all, [Found::Repeat(65535)], "cut at {cut}");
            assert_eq!(passed, b"a\x1b[65535", "cut at {cut}");
        }
        let counts = [
            ("", 1),
            ("0", 1),
            ("007;9", 7),
            (";9", 1),
            ("99999999", 65535),
        ];
        for (count, expected) in counts {
            let bytes = format!("\x1b[{count}b");
            assert_eq!(found(bytes.as_bytes()), [Found::Repeat(expected)]);
        }
        assert_eq!(found(b"\x1b[?5b\x1b[5 b\x1b[5mb"), []);
    }

    #[test]
    fn a_step_ends_with_each_command() {
        let bytes: &[u8] = b"\x1b]11;?\x07\x1b]11;#000000\x07";
        let (step, rest) = Scan::default().step(bytes);
        assert_eq!(step.pass, b"\x1b]11;?\x07");
        assert_eq!(step.found, Some(Found::CommandEnd));
        assert_eq!(rest, b"\x1b]11;#000000\x07");
    }

    #[test]
    fn texts_lose_signs_that_hide_or_turn_them() {
        assert_eq!(clean("a\u{202e}b"), "ab");
        assert_eq!(clean("\u{feff}a\u{200b}\u{2066}b\u{2069}"), "ab");
    }
}
