//! Box, block and braille characters as shapes, so that lines join between cells whatever the font (TERM-2).

use egui::{Color32, Painter, Rect};

/// Draws `symbol` into `cell` when it is one of the characters drawn as shapes, and says whether it did.
// TODO(TERM-2): U+2500 to U+259F (lines, corners, blocks, shades), U+2800 to U+28FF (braille).
pub(crate) fn draw(painter: &Painter, cell: Rect, symbol: char, ink: Color32) -> bool {
    let _ = (painter, cell, symbol, ink);
    false
}
