//! The mouse as the bytes a program that takes it expects (TERM-3).

use egui::{Modifiers, PointerButton};

use crate::snapshot::{At, Modes};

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
    // TODO(TERM-3): the SGR, UTF-8 and old encodings, motion only as the modes say, and the wheel as arrow keys on
    // the alternate screen.
    #[must_use]
    pub fn bytes(self, modes: Modes) -> Option<Vec<u8>> {
        let _ = modes;
        None
    }
}
