//! What names a tile across every desk and OS window of the process, and which one is being drawn.

use crate::SlotId;

/// Which tile is meant, among those of every desk of the process: it stays the same while the widget is open, also when it
/// moves to another OS window of its desk (WID-27).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileKey {
    /// The desk, as its host counts them. One laid out anew, whose slots count from the start again, is another.
    pub desk: u64,
    /// The widget's number there.
    pub slot: SlotId,
}

fn drawn_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::new(("ve_frame::drawn", ctx.viewport_id()))
}

/// Notes whose tile is drawn now: a host calls it before it draws the widget.
pub fn note_drawn(ctx: &egui::Context, tile: TileKey) {
    let id = drawn_id(ctx);
    ctx.data_mut(|data| data.insert_temp(id, tile));
}

/// The tile whose widget is being drawn in `ctx`, or was last: for a widget to ask in its `ui`.
pub fn drawn_tile(ctx: &egui::Context) -> Option<TileKey> {
    let id = drawn_id(ctx);
    ctx.data(|data| data.get_temp(id))
}
