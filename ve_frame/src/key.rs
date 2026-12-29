//! What names a tile across every desk and OS window of the process, and which one is being drawn.

use egui::{Rect, Ui};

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
    egui::Id::unique(("ve_frame::drawn", ctx.viewport_id()))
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

fn root_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("ve_frame::root", ctx.viewport_id()))
}

/// Notes the `Ui` that holds the frame drawn now.
pub(crate) fn note_root(ctx: &egui::Context, root: egui::Id) {
    let id = root_id(ctx);
    ctx.data_mut(|data| data.insert_temp(id, root));
}

/// The [`ve_picture::Place::root`] of the frame whose body is being drawn in `ctx`, or was last: for a widget to ask first
/// in its `ui`, before it draws frames of its own. What the widget floats is told by it ([`ve_picture::Float::owner`]).
pub fn drawn_root(ctx: &egui::Context) -> Option<egui::Id> {
    let id = root_id(ctx);
    ctx.data(|data| data.get_temp(id))
}

/// The tile whose header was clicked last in a window, and the frame that saw the click.
#[derive(Clone, Copy)]
struct HeaderClick {
    tile: TileKey,
    frame: u64,
}

fn header_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("ve_frame::header_clicked", ctx.viewport_id()))
}

/// Notes a click on `header`, the header of `tile` as `ui` drew it this frame: a host calls it once the tile is drawn.
/// A click on something drawn over the header is none on it.
pub fn note_header(ui: &Ui, tile: TileKey, header: Rect) {
    let ctx = ui.ctx();
    let clicked = ctx.input(|i| {
        i.pointer
            .primary_clicked()
            .then(|| i.pointer.interact_pos())
    });
    let Some(pos) = clicked.flatten().filter(|pos| header.contains(*pos)) else {
        return;
    };
    if ctx
        .layer_id_at(pos)
        .is_some_and(|over| over != ui.layer_id())
    {
        return;
    }
    let click = HeaderClick {
        tile,
        frame: ctx.cumulative_frame_nr(),
    };
    let id = header_id(ctx);
    ctx.data_mut(|data| data.insert_temp(id, click));
    // a widget drawn before its header sees the click in the next frame
    ctx.request_repaint();
}

/// The tile whose header was clicked in this frame of `ctx` or the one before: for a widget to ask in its `ui`, with
/// [`drawn_tile`], whether it is the one the person turned to. The header is the frame's, or the tile's tab bar; a click
/// on a tab that brings its widget to the front counts for that widget.
pub fn clicked_header(ctx: &egui::Context) -> Option<TileKey> {
    let id = header_id(ctx);
    let click: HeaderClick = ctx.data(|data| data.get_temp(id))?;
    (ctx.cumulative_frame_nr().saturating_sub(click.frame) <= 1).then_some(click.tile)
}
