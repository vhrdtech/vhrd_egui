//! Where a click puts a field's text cursor: on the text, at the char clicked with nothing selected; in the
//! field's free space, the field's own default (the whole value selected, or the end).

use egui::text::{CCursor, CCursorRange};
use egui::{Galley, Id, Pos2, Rect, TextEdit, Ui};

/// The char of `galley` drawn at `origin` before which a press at `pos` puts the cursor; `None` when the press
/// is not on the text.
pub(super) fn char_at(galley: &Galley, origin: Pos2, pos: Pos2) -> Option<usize> {
    let rect = Rect::from_min_size(origin, galley.size());
    rect.contains(pos)
        .then(|| galley.cursor_from_pos(pos - origin).index.into())
}

/// Start the cursor of the text box `id` holding `chars` chars: at `at`, or the whole text selected.
pub(super) fn start_cursor(ui: &Ui, id: Id, chars: usize, at: Option<usize>) {
    let Some(mut state) = TextEdit::load_state(ui.ctx(), id) else {
        return;
    };
    let range = match at {
        Some(c) => CCursorRange::one(CCursor::new(c.min(chars))),
        None => CCursorRange::two(CCursor::new(0), CCursor::new(chars)),
    };
    state.cursor.set_char_range(Some(range));
    state.store(ui.ctx(), id);
}
