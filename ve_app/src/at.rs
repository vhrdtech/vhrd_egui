//! Opening a widget at another one's tile (WID-23): what an agent opens lands beside the agent, not across the page.

use egui_tiles::{Linear, LinearDir, Tile, TileId};
use ve_frame::{FrameState, ViewportSlot};
use ve_widget::Widget;

use crate::body;
use crate::layout::Side;
use crate::state::{Desk, Tree};

/// Where a widget opens, seen from another one's tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// A tab beside it in its tile, in front.
    Tab,
    /// A tile of its own at that side of it, over that share of its room.
    Side(Side, f32),
}

/// The tile of the first widget of `desk` that `matches`, with the OS window it lies in; `None` when none does, or when it
/// floats or is alone in its window.
fn tile_of(
    desk: &mut Desk,
    matches: impl Fn(&dyn Widget) -> bool,
) -> Option<(ViewportSlot, TileId)> {
    let found = desk.widgets.iter().find(|s| matches(s.widget.as_ref()))?;
    let (by, placement) = (found.id, found.frame.placement);
    if placement.floating || placement.alone {
        return None;
    }
    let tree = body::tree_of(desk, placement.viewport)?;
    let pane = tree.tiles.find_pane(&by)?;
    Some((placement.viewport, tabs_of(tree, pane).unwrap_or(pane)))
}

/// Opens `widget`, which `init` readies, in `desk` at the tile of the first widget that `matches`; gives it back as it was
/// when there is no such tile.
pub(crate) fn open_at_in(
    desk: &mut Desk,
    (mut widget, init): (Box<dyn Widget>, impl FnOnce(&mut dyn Widget)),
    matches: impl Fn(&dyn Widget) -> bool,
    at: At,
) -> Result<(), Box<dyn Widget>> {
    let Some((viewport, tile)) = tile_of(desk, matches) else {
        return Err(widget);
    };
    init(widget.as_mut());
    let mut frame = FrameState::default();
    frame.placement.viewport = viewport;
    let id = desk.widgets.add_with(widget, frame);
    if let Some(tree) = body::tree_of(desk, viewport) {
        let pane = tree.tiles.insert_pane(id);
        match at {
            At::Tab => add_tab(tree, tile, pane),
            At::Side(side, share) => split(tree, tile, pane, (side, share)),
        }
    }
    Ok(())
}

/// The tabs container that `pane` lies in, if it lies in one.
fn tabs_of(tree: &Tree, pane: TileId) -> Option<TileId> {
    let parent = tree.tiles.parent_of(pane)?;
    let tile = tree.tiles.get(parent)?;
    matches!(tile, Tile::Container(egui_tiles::Container::Tabs(_))).then_some(parent)
}

/// Adds `pane` to the tabs of `tile`, in front; a lone pane becomes tabs of two.
fn add_tab(tree: &mut Tree, tile: TileId, pane: TileId) {
    if let Some(Tile::Container(egui_tiles::Container::Tabs(tabs))) = tree.tiles.get_mut(tile) {
        tabs.add_child(pane);
        tabs.set_active(pane);
        return;
    }
    in_place(tree, tile, |moved| {
        let mut tabs = egui_tiles::Tabs::new(vec![moved, pane]);
        tabs.set_active(pane);
        tabs.into()
    });
}

/// Splits the room of `tile` between it and a new tile with `pane`.
fn split(tree: &mut Tree, tile: TileId, pane: TileId, (side, share): (Side, f32)) {
    let new = tree.tiles.insert_tab_tile(vec![pane]);
    in_place(tree, tile, |moved| {
        let (dir, children) = match side {
            Side::Left => (LinearDir::Horizontal, vec![new, moved]),
            Side::Right => (LinearDir::Horizontal, vec![moved, new]),
            Side::Top => (LinearDir::Vertical, vec![new, moved]),
            Side::Bottom => (LinearDir::Vertical, vec![moved, new]),
        };
        let mut split = Linear::new(dir, children);
        split.shares.set_share(new, share);
        split.shares.set_share(moved, 1.0 - share);
        split.into()
    });
}

/// Puts the container `around` makes of `tile` where `tile` was: it takes the id, so the shares and the open tab of the
/// parent stay as they were.
fn in_place(tree: &mut Tree, tile: TileId, around: impl FnOnce(TileId) -> egui_tiles::Container) {
    let Some(content) = tree.tiles.remove(tile) else {
        return;
    };
    let moved = tree.tiles.insert_new(content);
    tree.tiles.insert(tile, Tile::Container(around(moved)));
}
