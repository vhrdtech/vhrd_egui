//! Keys in the kitty keyboard protocol, which a program turns on by itself (TERM-3).

use alacritty_terminal::term::TermMode;

use crate::keys::{self, Press, PressKind};
use crate::snapshot::Modes;

/// Whether the program asked for any part of the protocol.
pub(crate) fn is_on(modes: Modes) -> bool {
    modes.0.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
}

/// The bytes of `press` for the parts of the protocol the program asked for.
// TODO(TERM-3): `CSI code ; modifiers : kind u` with alternate keys and text, as the flags in `modes` say.
pub(crate) fn bytes(press: Press, modes: Modes) -> Option<Vec<u8>> {
    if press.kind == PressKind::Up {
        return None;
    }
    keys::legacy(press, modes)
}
