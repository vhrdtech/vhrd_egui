//! What the person and the program get from a terminal.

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

const FACTS: ViewFacts = ViewFacts {
    text: [0xee, 0xee, 0xee],
    ground: [0x10, 0x20, 0x30],
    cursor: [0xff, 0x80, 0x00],
    ansi: [[0x11, 0x22, 0x33]; 16],
    cell_px: [9, 20],
};

fn answers(terminal: &mut Terminal, bytes: &[u8]) -> Vec<String> {
    let texts = terminal.feed(bytes).into_iter().map(|report| match report {
        Report::Answer(bytes) => String::from_utf8(bytes).expect("answers are text"),
        other => panic!("not an answer: {other:?}"),
    });
    texts.collect()
}

fn rows(terminal: &mut Terminal) -> Vec<String> {
    let shot = terminal.snapshot();
    shot.rows.iter().map(|row| row.text()).collect()
}

#[test]
fn a_program_learns_the_colours_of_the_view() {
    let mut terminal = small(Access::PROGRAM);
    assert_eq!(terminal.feed(b"\x1b]11;?\x07"), [], "no view yet");
    terminal.set_view_facts(FACTS);
    let asked = b"\x1b]10;?\x07\x1b]11;?\x1b\\\x1b]12;?\x07\x1b]4;1;?;196;?\x07";
    let expected = [
        "\x1b]10;rgb:eeee/eeee/eeee\x07",
        "\x1b]11;rgb:1010/2020/3030\x1b\\",
        "\x1b]12;rgb:ffff/8080/0000\x07",
        "\x1b]4;1;rgb:1111/2222/3333\x07",
        "\x1b]4;196;rgb:ffff/0000/0000\x07",
    ];
    assert_eq!(answers(&mut terminal, asked), expected);
}

#[test]
fn a_colour_the_program_set_is_the_answer() {
    let mut terminal = small(Access::PROGRAM);
    terminal.set_view_facts(FACTS);
    let set = answers(&mut terminal, b"\x1b]11;#ffffff\x07\x1b]11;?\x07");
    assert_eq!(set, ["\x1b]11;rgb:ffff/ffff/ffff\x07"]);
    let reset = answers(&mut terminal, b"\x1b]111\x07\x1b]11;?\x07");
    assert_eq!(reset, ["\x1b]11;rgb:1010/2020/3030\x07"]);
}

#[test]
fn size_requests_are_answered_in_their_order() {
    let mut terminal = small(Access::PROGRAM);
    terminal.set_view_facts(FACTS);
    let asked = b"\x1b[14t\x1b[16t\x1b[18t\x1b[5n";
    let expected = ["\x1b[4;60;90t", "\x1b[6;20;9t", "\x1b[8;3;10t", "\x1b[0n"];
    assert_eq!(answers(&mut terminal, asked), expected);
}

#[test]
fn a_huge_screen_in_pixels_is_answered() {
    let size = Size {
        columns: 1000,
        rows: 1,
    };
    let mut terminal = Terminal::new(size, Access::PROGRAM);
    let cell_px = [100, 200];
    terminal.set_view_facts(ViewFacts { cell_px, ..FACTS });
    assert_eq!(answers(&mut terminal, b"\x1b[14t"), ["\x1b[4;200;100000t"]);
}

#[test]
fn a_status_comes_between_the_other_reports_and_not_from_a_device() {
    let bytes = b"\x07\x1b]7501;state=done\x07\x1b[5n\x1b]9;ready\x07";
    let status = Status {
        phase: Some(crate::Phase::Done),
        text: String::new(),
    };
    let expected = [
        Report::Bell,
        Report::Status(status),
        Report::Answer(b"\x1b[0n".to_vec()),
        Report::Notice("ready".to_owned()),
    ];
    assert_eq!(small(Access::PROGRAM).feed(bytes), expected);
    let expected = [Report::Bell, Report::Answer(b"\x1b[0n".to_vec())];
    assert_eq!(small(Access::DEVICE).feed(bytes), expected);
}

#[test]
fn titles_are_cut() {
    let long = format!("\x1b]0;{}\x07", "t".repeat(1000));
    let expected = "t".repeat(crate::TEXT_MAX);
    assert_eq!(
        small(Access::PROGRAM).feed(long.as_bytes()),
        [Report::Title(Some(expected))]
    );
}

/// OSC 52 with `groups` of three letters each.
fn copy(groups: usize) -> Vec<u8> {
    format!("\x1b]52;c;{}\x07", "YWFh".repeat(groups)).into_bytes()
}

#[test]
fn a_long_clipboard_text_is_refused_whole() {
    let most = CLIPBOARD_MAX / 3;
    let expected = Report::Clipboard("aaa".repeat(most));
    assert_eq!(small(Access::PROGRAM).feed(&copy(most)), [expected]);
    assert_eq!(small(Access::PROGRAM).feed(&copy(most + 1)), []);
    // So long that the scan cuts it: neither a part of it on the clipboard nor its rest on the screen.
    let mut terminal = small(Access::PROGRAM);
    assert_eq!(terminal.feed(&copy(CLIPBOARD_MAX)), []);
    terminal.feed(b"text");
    assert_eq!(rows(&mut terminal), ["text", "", ""]);
}

#[test]
fn a_clipboard_text_keeps_its_lines_and_loses_escapes() {
    // "a", a line end, a tab, ESC, "[b".
    let reports = small(Access::PROGRAM).feed(b"\x1b]52;c;YQoJG1ti\x07");
    assert_eq!(reports, [Report::Clipboard("a\n\t[b".to_owned())]);
}

#[test]
fn the_clipboard_is_never_read() {
    assert_eq!(small(Access::PROGRAM).feed(b"\x1b]52;c;?\x07"), []);
}

#[test]
fn scrolling_leaves_room_for_an_answer() {
    let mut terminal = small(Access::PROGRAM);
    terminal.feed(b"1\r\n2\r\n3\r\n4\r\n5");
    for _ in 0..ANSWERS_MAX {
        terminal.scroll(1);
        terminal.scroll(-1);
    }
    assert_eq!(answers(&mut terminal, b"\x1b[5n"), ["\x1b[0n"]);
}

#[test]
fn clear_drops_screen_and_scrollback_and_keeps_the_modes() {
    let mut terminal = small(Access::PROGRAM);
    // Red ground, bracketed paste, and more lines than the screen has.
    terminal.feed(b"\x1b[41m\x1b[?2004h1\r\n2\r\n3\r\n4\r\n5");
    terminal.scroll(1);
    terminal.snapshot();
    terminal.clear();
    let shot = terminal.snapshot();
    assert!(shot.rows.iter().all(|row| row.text().is_empty()));
    assert!(
        shot.rows
            .iter()
            .all(|row| row.cells.iter().all(|cell| cell.ground == Ink::Default)),
        "the screen is empty in the view's own colour"
    );
    assert_eq!(shot.scrolled, crate::Scrolled::default());
    assert!(shot.modes.has_bracketed_paste());
    terminal.feed(b"new");
    let shot = terminal.snapshot();
    assert_eq!(shot.rows[0].text(), "new");
    assert_eq!(shot.rows[0].cells[0].ground, Ink::Ansi(1));
}

#[test]
fn clear_leaves_an_editor_its_screen() {
    let mut terminal = small(Access::PROGRAM);
    terminal.feed(b"\x1b]0;editor\x071\r\n2\r\n3\r\n4\x1b[?1049h\x1b[Hfile");
    terminal.clear();
    assert_eq!(rows(&mut terminal), ["file", "", ""]);
    assert_eq!(terminal.feed(b"\x1b[?1049l"), [], "no title told again");
    let shot = terminal.snapshot();
    assert_eq!(shot.rows[0].text(), "2");
    assert_eq!(shot.scrolled.history, 0);
    terminal.feed(b"\r\n5");
    assert_eq!(terminal.snapshot().scrolled.history, 1, "it grows again");
}

#[test]
fn a_synchronized_update_shows_at_its_end() {
    let mut terminal = small(Access::PROGRAM);
    terminal.feed(b"old\x1b[?2026h\rnew");
    assert_eq!(rows(&mut terminal), ["old", "", ""]);
    assert!(terminal.is_updating());
    terminal.feed(b"\x1b[?2026l");
    assert!(!terminal.is_updating());
    assert_eq!(rows(&mut terminal), ["new", "", ""]);
}

#[test]
fn an_update_that_never_ends_shows_in_the_end() {
    let mut terminal = small(Access::PROGRAM);
    terminal.feed(b"old\x1b[?2026h\rnew\x1b[5n");
    for _ in 0..UPDATE_SNAPSHOTS_MAX {
        assert_eq!(rows(&mut terminal), ["old", "", ""]);
    }
    assert_eq!(rows(&mut terminal), ["new", "", ""]);
    assert!(!terminal.is_updating());
    assert_eq!(answers(&mut terminal, b"!"), ["\x1b[0n"]);
}

#[test]
fn an_update_that_still_gets_bytes_is_waited_for() {
    let mut terminal = small(Access::PROGRAM);
    terminal.feed(b"old\x1b[?2026h\r");
    for _ in 0..3 * UPDATE_SNAPSHOTS_MAX {
        terminal.feed(b"n");
        assert_eq!(rows(&mut terminal), ["old", "", ""]);
    }
}
