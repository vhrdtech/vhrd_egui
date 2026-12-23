//! Events of a window as bytes, per system and mode.

use alacritty_terminal::term::TermMode;

use super::*;

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::CTRL;
const LINUX: OperatingSystem = OperatingSystem::Nix;
const MAC: OperatingSystem = OperatingSystem::Mac;
const WINDOWS: OperatingSystem = OperatingSystem::Windows;
/// Cmd as egui-winit tells it on macOS.
const CMD: Modifiers = Modifiers {
    mac_cmd: true,
    command: true,
    ..Modifiers::NONE
};

/// A terminal that has the keyboard already.
fn focused() -> Input {
    Input {
        had_focus: true,
        ..Input::default()
    }
}

fn take(input: &mut Input, events: &[Event], modes: TermMode, os: OperatingSystem) -> Typed {
    let modes = Modes(modes);
    input.take_events(events, true, Setup { modes, os })
}

/// The bytes `events` send to a program with `modes`.
fn sent(events: &[Event], modes: TermMode, os: OperatingSystem) -> String {
    let typed = take(&mut focused(), events, modes, os);
    assert!(!typed.wants_copy && !typed.wants_search);
    String::from_utf8(typed.bytes).expect("keys and text are UTF-8")
}

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    }
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

fn held(modifiers: Modifiers) -> Event {
    Event::ModifiersChanged(modifiers)
}

#[test]
fn a_paste_cannot_leave_its_marks() {
    let modes = Modes(TermMode::BRACKETED_PASTE);
    let bytes = paste_bytes("a\r\nb\x1b[201~\x03", modes);
    assert_eq!(bytes, b"\x1b[200~a\rb[201~\x1b[201~");
    assert_eq!(paste_bytes("a\nb", Modes::default()), b"a\rb");
}

#[test]
fn a_letter_is_one_sequence_not_two() {
    let events = [key(Key::A, true, NONE), text("a"), key(Key::A, false, NONE)];
    let all = TermMode::REPORT_ALL_KEYS_AS_ESC;
    let kinds = TermMode::REPORT_EVENT_TYPES;
    assert_eq!(sent(&events, TermMode::NONE, LINUX), "a");
    assert_eq!(sent(&events, all, LINUX), "\x1b[97u");
    assert_eq!(
        sent(&events, all | kinds, LINUX),
        "\x1b[97u\x1b[97;1:3u",
        "and its release"
    );
}

#[test]
fn alt_is_an_escape_but_composes_on_macos() {
    let alt = Modifiers::ALT;
    let linux = [key(Key::A, true, alt), text("a")];
    assert_eq!(sent(&linux, TermMode::NONE, LINUX), "\x1ba");
    let mac = [key(Key::A, true, alt), text("å")];
    assert_eq!(sent(&mac, TermMode::NONE, MAC), "å");
    let disambiguate = TermMode::DISAMBIGUATE_ESC_CODES;
    assert_eq!(sent(&linux, disambiguate, LINUX), "\x1b[97;3u");
    assert_eq!(sent(&mac, disambiguate, MAC), "å");
    let enter = [key(Key::Enter, true, alt)];
    assert_eq!(sent(&enter, TermMode::NONE, MAC), "\x1b\r");
}

#[test]
fn a_dead_key_waits_for_its_letter() {
    let events = [
        key(Key::Quote, true, NONE),
        key(Key::Quote, false, NONE),
        key(Key::E, true, NONE),
        text("é"),
    ];
    let all = TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_EVENT_TYPES;
    assert_eq!(sent(&events, TermMode::NONE, LINUX), "é");
    assert_eq!(sent(&events, all, LINUX), "\x1b[233u");
}

#[test]
fn text_without_a_key_arrives() {
    assert_eq!(sent(&[text("*")], TermMode::NONE, LINUX), "*");
    assert_eq!(sent(&[text("ls")], TermMode::NONE, LINUX), "ls");
    let all = TermMode::REPORT_ALL_KEYS_AS_ESC;
    assert_eq!(sent(&[text("*")], all, LINUX), "\x1b[42u");
}

#[test]
fn ctrl_c_x_and_v_go_to_the_program() {
    let paste = Event::Paste("hello".to_owned());
    let rows = [
        (Event::Copy, "\x03", "\x1b[99;5u"),
        (Event::Cut, "\x18", "\x1b[120;5u"),
        (paste, "\x16", "\x1b[118;5u"),
    ];
    for (event, old, kitty) in rows {
        let events = [held(CTRL), event];
        assert_eq!(sent(&events, TermMode::NONE, LINUX), old);
        let modes = TermMode::DISAMBIGUATE_ESC_CODES;
        assert_eq!(sent(&events, modes, LINUX), kitty);
    }
    let mac = [key(Key::C, true, CTRL), key(Key::V, true, CTRL)];
    assert_eq!(sent(&mac, TermMode::NONE, MAC), "\x03\x16");
}

#[test]
fn the_apps_own_shortcuts_stay_with_the_app() {
    for (modifiers, os) in [(CTRL | Modifiers::SHIFT, LINUX), (CMD, MAC)] {
        let events = [
            held(modifiers),
            Event::Copy,
            key(Key::C, false, modifiers),
            Event::Paste("a\nb".to_owned()),
            key(Key::V, false, modifiers),
            key(Key::F, true, modifiers),
            key(Key::F, false, modifiers),
        ];
        let modes = TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_EVENT_TYPES;
        let expected = Typed {
            bytes: b"a\rb".to_vec(),
            wants_copy: true,
            wants_search: true,
            is_typing: true,
        };
        assert_eq!(take(&mut focused(), &events, modes, os), expected);
    }
    let find = [key(Key::F, true, CTRL)];
    assert_eq!(sent(&find, TermMode::NONE, LINUX), "\x06");
    assert_eq!(sent(&find, TermMode::NONE, MAC), "\x06");
}

#[test]
fn ctrl_v_over_a_picture_is_a_press_and_a_release() {
    let events = [held(CTRL), key(Key::V, false, CTRL)];
    let modes = TermMode::DISAMBIGUATE_ESC_CODES;
    assert_eq!(sent(&events, TermMode::NONE, LINUX), "\x16");
    assert_eq!(sent(&events, modes, LINUX), "\x1b[118;5u");
    let kinds = modes | TermMode::REPORT_EVENT_TYPES;
    assert_eq!(
        sent(&events, kinds, LINUX),
        "\x1b[118;5u\x1b[118;5:3u",
        "the program hears both"
    );
}

#[test]
fn shift_and_delete_on_windows_is_a_key() {
    let events = [held(Modifiers::SHIFT), Event::Cut];
    assert_eq!(sent(&events, TermMode::NONE, WINDOWS), "\x1b[3;2~");
}

#[test]
fn ctrl_insert_on_windows_copies_and_interrupts_nothing() {
    let mut input = focused();
    let events = [held(CTRL), Event::Copy, key(Key::Insert, false, CTRL)];
    let copied = Typed {
        wants_copy: true,
        ..Typed::default()
    };
    let kinds = TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_EVENT_TYPES;
    assert_eq!(take(&mut input, &events, kinds, WINDOWS), copied);
    let events = [Event::Copy, key(Key::C, false, CTRL)];
    let typed = take(&mut input, &events, kinds, WINDOWS);
    assert_eq!(
        typed.bytes, b"\x1b[99;5u\x1b[99;5:3u",
        "the next Ctrl+C is a press, not a repeat"
    );
}

#[test]
fn ctrl_c_on_windows_goes_out_once_its_key_is_known() {
    let mut input = focused();
    let events = [held(CTRL), Event::Copy, Event::Copy];
    let typed = take(&mut input, &events, TermMode::NONE, WINDOWS);
    assert_eq!(typed, Typed::default(), "it may still be Insert");
    let ctrl_first = [held(NONE), key(Key::C, false, NONE)];
    let typed = take(&mut input, &ctrl_first, TermMode::NONE, WINDOWS);
    assert_eq!(
        (typed.bytes.as_slice(), typed.wants_copy),
        (&b"\x03"[..], false)
    );
    let quick = [
        held(CTRL),
        Event::Copy,
        held(NONE),
        key(Key::L, true, NONE),
        text("l"),
        key(Key::C, false, NONE),
    ];
    assert_eq!(sent(&quick, TermMode::NONE, WINDOWS), "\x03l", "in order");
}

#[test]
fn ctrl_shift_delete_on_windows_is_no_ctrl_x() {
    let both = CTRL | Modifiers::SHIFT;
    for (named, bytes) in [(Key::Delete, "\x1b[3;6~"), (Key::X, "\x18")] {
        let events = [held(both), Event::Cut, key(named, false, both)];
        assert_eq!(sent(&events, TermMode::NONE, WINDOWS), bytes);
    }
}

#[test]
fn what_was_typed_is_told_from_bytes_that_were_not() {
    let kitty = TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_EVENT_TYPES;
    let is_typing = |events: &[Event]| {
        let typed = take(&mut focused(), events, kitty, LINUX);
        assert!(!typed.bytes.is_empty(), "{events:?}");
        typed.is_typing
    };
    assert!(is_typing(&[held(CTRL), Event::Copy]));
    assert!(is_typing(&[held(CTRL), Event::Cut]));
    let picture = [held(CTRL), key(Key::V, false, CTRL)];
    assert!(is_typing(&picture), "Ctrl+V over a picture");
    let shift = [
        key(Key::ShiftLeft, true, NONE),
        key(Key::ShiftLeft, false, Modifiers::SHIFT),
    ];
    assert!(!is_typing(&shift), "Shift, to select in the history");
}

#[test]
fn a_hidden_terminal_tells_once_that_the_keyboard_went() {
    let modes = Modes(TermMode::FOCUS_IN_OUT);
    let mut input = focused();
    assert_eq!(input.hide(modes), b"\x1b[O");
    assert_eq!(input.hide(modes), b"");
    let setup = Setup { modes, os: LINUX };
    assert_eq!(input.take_events(&[], true, setup).bytes, b"\x1b[I");
}

#[test]
fn composed_text_is_sent_once_at_its_commit() {
    let preedit = |text: &str| {
        Event::Ime(ImeEvent::Preedit {
            text: text.to_owned(),
            active_range_chars: None,
        })
    };
    let mut input = focused();
    let events = [preedit("ni"), key(Key::I, true, NONE), text("i")];
    let typed = take(&mut input, &events, TermMode::NONE, LINUX);
    assert_eq!((typed, input.composing.as_str()), (Typed::default(), "ni"));
    let events = [preedit(""), Event::Ime(ImeEvent::Commit("你".to_owned()))];
    let typed = take(&mut input, &events, TermMode::NONE, LINUX);
    assert_eq!(typed.bytes, "你".as_bytes());
    assert_eq!(input.composing, "");
}

#[test]
fn focus_is_told_only_to_a_program_that_asks() {
    for (modes, gained, lost) in [
        (TermMode::FOCUS_IN_OUT, "\x1b[I", "\x1b[O"),
        (TermMode::NONE, "", ""),
    ] {
        let setup = Setup {
            modes: Modes(modes),
            os: LINUX,
        };
        let mut input = Input::default();
        let mut told = |has_focus| input.take_events(&[], has_focus, setup).bytes;
        assert_eq!(told(false), b"", "it never had it");
        assert_eq!(told(true), gained.as_bytes());
        assert_eq!(told(true), b"", "once");
        assert_eq!(told(false), lost.as_bytes());
    }
}

#[test]
fn a_release_is_told_only_after_its_press() {
    let modes = TermMode::REPORT_ALL_KEYS_AS_ESC | TermMode::REPORT_EVENT_TYPES;
    let elsewhere = [key(Key::A, false, NONE)];
    assert_eq!(sent(&elsewhere, modes, LINUX), "");
    let shift = Modifiers::SHIFT;
    let both = [
        key(Key::ShiftLeft, true, NONE),
        key(Key::ShiftRight, true, shift),
        key(Key::ShiftLeft, false, shift),
        key(Key::ShiftRight, false, shift),
    ];
    let expected = "\x1b[57441;2u\x1b[57447;2u\x1b[57441;2:3u\x1b[57447;1:3u";
    assert_eq!(sent(&both, modes, LINUX), expected);
}
