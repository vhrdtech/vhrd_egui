//! Opening a widget at another one's tile (WID-23): what an agent opens lands beside the agent, not across the page.

use egui_tiles::{Linear, LinearDir, Tile, TileId};
use ve_frame::{FrameState, Slot, SlotId, ViewportSlot};
use ve_widget::Widget;

use crate::body;
use crate::layout::Side;
use crate::state::{Desk, Tree};
use crate::tiles;

/// Where a widget opens, seen from another one's tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// A tab beside it in its tile, in front.
    Tab,
    /// A tile of its own at that side of it, over that share of its room.
    Side(Side, f32),
}

impl At {
    /// Refuses a share that hides a tile.
    pub(crate) fn check(self) {
        if let Self::Side(_, share) = self {
            assert!(
                share > 0.0 && share < 1.0,
                "a share of the tile, both visible: {share}"
            );
        }
    }
}

/// A widget left for another OS window, and where that one puts it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ask {
    pub(crate) beside: SlotId,
    pub(crate) at: At,
}

/// Opens `widget`, which `init` readies, in `desk` at the tile of the widget that `is_beside`; gives it back as it was when
/// there is no such tile. In a window that runs by itself, that window readies and opens it, on its next frame.
pub(crate) fn open_at_in(
    desk: &mut Desk,
    (mut widget, init): (Box<dyn Widget>, impl FnOnce(&mut dyn Widget)),
    is_beside: impl Fn(&Slot<Box<dyn Widget>>) -> bool,
    at: At,
) -> Result<(), Box<dyn Widget>> {
    let found = desk.slots().find(|s| is_beside(s));
    let Some((beside, placement)) = found.map(|s| (s.id, s.frame.placement)) else {
        return Err(widget);
    };
    if desk.widgets.get(beside).is_none() {
        return match &desk.share {
            Some(share) => share.open_at(widget, Ask { beside, at }),
            None => Err(widget),
        };
    }
    let viewport = placement.viewport;
    if placement.floating || placement.alone || body::tree_of(desk, viewport).is_none() {
        return Err(widget);
    }
    init(widget.as_mut());
    let mut frame = FrameState::default();
    frame.placement.viewport = viewport;
    let id = desk.widgets.add_with(widget, frame);
    place(desk, viewport, id, Ask { beside, at });
    Ok(())
}

/// Puts the widget `id` of the window `viewport` where `ask` says. When the widget it names left that grid since, `id`
/// becomes a tab like any that arrives.
pub(crate) fn place(desk: &mut Desk, viewport: ViewportSlot, id: SlotId, ask: Ask) {
    if !desk.widgets.ids(viewport, false).contains(&ask.beside) {
        return;
    }
    let Some(tree) = body::tree_of(desk, viewport) else {
        return;
    };
    // A widget that arrived too has no tile before the next frame.
    if tree.tiles.find_pane(&ask.beside).is_none() {
        tiles::open(tree, ask.beside, None);
    }
    let Some(beside) = tree.tiles.find_pane(&ask.beside) else {
        return;
    };
    let tile = tabs_of(tree, beside).unwrap_or(beside);
    let pane = tree.tiles.insert_pane(id);
    match ask.at {
        At::Tab => add_tab(tree, tile, pane),
        At::Side(side, share) => split(tree, tile, pane, (side, share)),
    }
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
