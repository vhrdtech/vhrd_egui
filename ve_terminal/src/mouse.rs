//! The mouse as the bytes a program that takes it expects (TERM-3).

use alacritty_terminal::term::TermMode;
use egui::{Modifiers, PointerButton};

use crate::snapshot::{At, Modes};

/// Most rows one act of the wheel sends; the rest of a longer turn is dropped.
const WHEEL_ROWS_MAX: u32 = 100;
/// The most a column or row can be in the old encoding, counted from 1: one byte, 32 above it.
const OLD_PLACE_MAX: u32 = 223;
/// The most in the UTF-8 encoding: a character of two bytes.
const UTF8_PLACE_MAX: u32 = 2015;
/// Added to a button while the mouse moves.
const MOTION: u8 = 32;
/// The button of a move with none held, and of every release in the encodings before SGR.
const NO_BUTTON: u8 = 3;

/// What the mouse did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    /// A button went down.
    Down(PointerButton),
    /// A button came up.
    Up(PointerButton),
    /// It moved, with the button that is held.
    Move(Option<PointerButton>),
    /// The wheel turned by this many rows, up when positive.
    Wheel(i32),
}

/// One act of the mouse on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseAct {
    /// What it did.
    pub kind: MouseKind,
    /// The cell under it.
    pub at: At,
    /// The modifiers held.
    pub modifiers: Modifiers,
}

impl MouseAct {
    /// The bytes for a program that set `modes`; `None` when it does not take this act, and the view uses it.
    ///
    /// Shift keeps the mouse for the view. A move is worth sending once per cell: the caller compares the cells.
    #[must_use]
    pub fn bytes(self, modes: Modes) -> Option<Vec<u8>> {
        if self.modifiers.shift {
            return None;
        }
        if modes.takes_mouse() {
            return self.report(modes);
        }
        match self.kind {
            MouseKind::Wheel(rows) => wheel_as_arrows(rows, modes),
            _ => None,
        }
    }

    /// The act for a program that takes the mouse.
    fn report(self, modes: Modes) -> Option<Vec<u8>> {
        let (button, is_up, times) = match self.kind {
            MouseKind::Down(button) => (code(button), false, 1),
            MouseKind::Up(button) => (code(button), true, 1),
            MouseKind::Move(held) => {
                let has = |mode| modes.0.contains(mode);
                let is_wanted =
                    has(TermMode::MOUSE_MOTION) || (has(TermMode::MOUSE_DRAG) && held.is_some());
                if !is_wanted {
                    return None;
                }
                (held.map_or(NO_BUTTON, code) + MOTION, false, 1)
            }
            MouseKind::Wheel(0) => return None,
            MouseKind::Wheel(rows) => (if rows > 0 { 64 } else { 65 }, false, times(rows)),
        };
        let one = encoded(button + held(self.modifiers), is_up, self.at, modes)?;
        Some(one.repeat(times))
    }
}

/// The wheel for a program that takes no mouse: arrow keys on the alternate screen, which has no history.
fn wheel_as_arrows(rows: i32, modes: Modes) -> Option<Vec<u8>> {
    let is_wanted = modes
        .0
        .contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL);
    if !is_wanted || rows == 0 {
        return None;
    }
    let is_application = modes.0.contains(TermMode::APP_CURSOR);
    let arrow: &[u8] = match (is_application, rows > 0) {
        (false, true) => b"\x1b[A",
        (false, false) => b"\x1b[B",
        (true, true) => b"\x1bOA",
        (true, false) => b"\x1bOB",
    };
    Some(arrow.repeat(times(rows)))
}

/// How often a turn by `rows` is sent.
fn times(rows: i32) -> usize {
    let rows = rows.unsigned_abs().min(WHEEL_ROWS_MAX);
    usize::try_from(rows).expect("at most WHEEL_ROWS_MAX")
}

/// The number of a button; the two at the side are the mouse's buttons 8 and 9.
fn code(button: PointerButton) -> u8 {
    match button {
        PointerButton::Primary => 0,
        PointerButton::Middle => 1,
        PointerButton::Secondary => 2,
        PointerButton::Extra1 => 128,
        PointerButton::Extra2 => 129,
    }
}

/// The modifiers as they are added to a button.
fn held(modifiers: Modifiers) -> u8 {
    u8::from(modifiers.alt) * 8 + u8::from(modifiers.ctrl) * 16
}

/// One report in the encoding of `modes`; `None` where it cannot name the cell.
fn encoded(button: u8, is_up: bool, at: At, modes: Modes) -> Option<Vec<u8>> {
    let (column, row) = (u32::from(at.column) + 1, u32::from(at.row) + 1);
    if modes.0.contains(TermMode::SGR_MOUSE) {
        let end = if is_up { 'm' } else { 'M' };
        return Some(format!("\x1b[<{button};{column};{row}{end}").into_bytes());
    }
    let button = if is_up {
        // which button came up is not told, the modifiers are
        (button & 0b1_1100) | NO_BUTTON
    } else {
        button
    };
    let mut bytes = b"\x1b[M".to_vec();
    if modes.0.contains(TermMode::UTF8_MOUSE) {
        let mut text = String::new();
        for value in [u32::from(button), column, row] {
            text.push(char::from_u32(value.checked_add(32)?).filter(|_| value <= UTF8_PLACE_MAX)?);
        }
        bytes.extend_from_slice(text.as_bytes());
    } else {
        for value in [u32::from(button), column, row] {
            let value = Some(value).filter(|value| *value <= OLD_PLACE_MAX)?;
            bytes.push(u8::try_from(value + 32).ok()?);
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use MouseKind::{Down, Move, Up, Wheel};
    use PointerButton::{Extra1, Middle, Primary, Secondary};

    const CLICKS: TermMode = TermMode::MOUSE_REPORT_CLICK;
    const NONE: Modifiers = Modifiers::NONE;

    fn at(column: u16, row: u16) -> At {
        At { row, column }
    }

    fn sent(kind: MouseKind, at: At, modifiers: Modifiers, modes: TermMode) -> Option<Vec<u8>> {
        MouseAct {
            kind,
            at,
            modifiers,
        }
        .bytes(Modes(modes))
    }

    #[test]
    fn sgr_names_the_button_the_cell_and_the_release() {
        let modes = CLICKS | TermMode::SGR_MOUSE;
        let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
        let rows = [
            (Down(Primary), NONE, "\x1b[<0;3;5M"),
            (Up(Primary), NONE, "\x1b[<0;3;5m"),
            (Down(Middle), NONE, "\x1b[<1;3;5M"),
            (Down(Secondary), NONE, "\x1b[<2;3;5M"),
            (Down(Extra1), NONE, "\x1b[<128;3;5M"),
            (Down(Primary), Modifiers::ALT, "\x1b[<8;3;5M"),
            (Down(Primary), ctrl_alt, "\x1b[<24;3;5M"),
            (Wheel(1), NONE, "\x1b[<64;3;5M"),
            (Wheel(-2), NONE, "\x1b[<65;3;5M\x1b[<65;3;5M"),
        ];
        for (kind, modifiers, expected) in rows {
            let bytes = sent(kind, at(2, 4), modifiers, modes);
            assert_eq!(bytes, Some(expected.into()), "{kind:?} {modifiers:?}");
        }
        let far = sent(Down(Primary), at(998, 0), NONE, modes);
        assert_eq!(far, Some(b"\x1b[<0;999;1M".to_vec()));
    }

    #[test]
    fn the_old_encoding_ends_at_column_223() {
        let rows = [
            (Down(Primary), at(0, 0), Some(b"\x1b[M !!".to_vec())),
            (Up(Secondary), at(0, 0), Some(b"\x1b[M#!!".to_vec())),
            (Wheel(1), at(0, 0), Some(b"\x1b[M`!!".to_vec())),
            (Down(Primary), at(222, 0), Some(b"\x1b[M \xff!".to_vec())),
            (Down(Primary), at(223, 0), None),
        ];
        for (kind, cell, expected) in rows {
            assert_eq!(sent(kind, cell, NONE, CLICKS), expected, "{kind:?}");
        }
        let up = sent(Up(Primary), at(0, 0), Modifiers::CTRL, CLICKS);
        assert_eq!(up, Some(b"\x1b[M3!!".to_vec()), "Ctrl stays");
    }

    #[test]
    fn utf8_reaches_further() {
        let modes = CLICKS | TermMode::UTF8_MOUSE;
        let near = sent(Down(Primary), at(94, 0), NONE, modes);
        assert_eq!(near, Some(b"\x1b[M \x7f!".to_vec()));
        let far = sent(Down(Primary), at(95, 300), NONE, modes);
        assert_eq!(far, Some("\x1b[M \u{80}\u{14d}".into()));
        assert_eq!(sent(Down(Primary), at(2015, 0), NONE, modes), None);
    }

    #[test]
    fn moves_go_only_as_the_modes_say() {
        let sgr = TermMode::SGR_MOUSE;
        let drag = Some(b"\x1b[<32;1;1M".to_vec());
        let hover = Some(b"\x1b[<35;1;1M".to_vec());
        let rows = [
            (CLICKS, None, None),
            (TermMode::MOUSE_DRAG, drag.clone(), None),
            (TermMode::MOUSE_MOTION, drag, hover),
        ];
        for (mode, with_button, without) in rows {
            let moved = |held| sent(Move(held), at(0, 0), NONE, mode | sgr);
            assert_eq!(moved(Some(Primary)), with_button, "{mode:?}");
            assert_eq!(moved(None), without, "{mode:?}");
        }
    }

    #[test]
    fn the_view_keeps_the_mouse_without_a_mode_and_with_shift() {
        let modes = CLICKS | TermMode::SGR_MOUSE;
        for kind in [Down(Primary), Up(Primary), Wheel(1)] {
            assert_eq!(sent(kind, at(0, 0), NONE, TermMode::NONE), None);
            assert_eq!(sent(kind, at(0, 0), Modifiers::SHIFT, modes), None);
        }
    }

    #[test]
    fn the_wheel_is_arrow_keys_on_the_alternate_screen() {
        let screen = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
        let wheel = |rows, modes| sent(Wheel(rows), at(0, 0), NONE, modes);
        assert_eq!(wheel(2, screen), Some(b"\x1b[A\x1b[A".to_vec()));
        assert_eq!(wheel(-1, screen), Some(b"\x1b[B".to_vec()));
        let application = screen | TermMode::APP_CURSOR;
        assert_eq!(wheel(1, application), Some(b"\x1bOA".to_vec()));
        assert_eq!(wheel(-1, application), Some(b"\x1bOB".to_vec()));
        assert_eq!(wheel(1, TermMode::ALTERNATE_SCROLL), None, "it scrolls");
        assert_eq!(wheel(1, TermMode::ALT_SCREEN), None, "turned off");
        assert_eq!(wheel(i32::MIN, screen).map(|bytes| bytes.len()), Some(300));
    }
}
