//! The layout of a fresh start (WID-13): splits, tabs, widgets and the app's views, built into the dock and its
//! tile tree.

use egui_tiles::{Container, Tile, TileId, Tiles};
use ve_frame::{Dock, SlotId};
use ve_widget::Widget;

use crate::state::{Tree, Widgets};
use crate::views::View;

/// The layout of a fresh start and of *View → Reset layout*, set with [`crate::ShellOptions::default_layout`].
///
/// ```ignore
/// // the maze and the controls side by side, the timeline across the whole width under them
/// Layout::Vertical(vec![
///     (3.0, Layout::Horizontal(vec![(1.0, Layout::View("controls")), (3.0, Layout::View("maze"))])),
///     (1.0, Layout::View("timeline")),
/// ])
/// ```
pub enum Layout {
    /// One widget.
    Widget(Box<dyn Widget>),
    /// One of the app's views, by its key ([`crate::ViewInfo::key`]).
    View(&'static str),
    /// Tabs of widgets and views, the first one active. A split among them takes the place of the tabs when it is
    /// shown, the others becoming tabs of its first tile.
    Tabs(Vec<Layout>),
    /// Side by side, left to right, each with its share of the width.
    Horizontal(Vec<(f32, Layout)>),
    /// One above the other, top to bottom, each with its share of the height.
    Vertical(Vec<(f32, Layout)>),
}

/// The side of the open tiles a widget opens at ([`crate::Shell::open_widget_beside`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Left of them.
    Left,
    /// Right of them.
    Right,
    /// Above them.
    Top,
    /// Below them.
    Bottom,
}

impl Layout {
    /// Tabs of `widgets`, the first one active.
    pub fn tabs_of(widgets: Vec<Box<dyn Widget>>) -> Self {
        Self::Tabs(widgets.into_iter().map(Self::Widget).collect())
    }

    /// The dock and tile tree of this layout for the desk `name` of the shell scoped `scope`.
    pub(crate) fn build(self, scope: Option<&str>, name: &str) -> (Widgets, Tree) {
        let mut widgets = Dock::scoped(crate::state::Desk::dock_scope(scope, name));
        let mut tiles = Tiles::default();
        let root = self.insert(&mut widgets, &mut tiles);
        let id = crate::state::Desk::tree_id(scope, name, None);
        (widgets, Tree::new(id, root, tiles))
    }

    fn insert(self, widgets: &mut Widgets, tiles: &mut Tiles<SlotId>) -> TileId {
        match self {
            Self::Widget(w) => tiles.insert_pane(widgets.add(w)),
            Self::View(key) => tiles.insert_pane(widgets.add(View::boxed(key))),
            Self::Tabs(children) => {
                let ids = children
                    .into_iter()
                    .map(|c| c.insert(widgets, tiles))
                    .collect();
                tiles.insert_tab_tile(ids)
            }
            Self::Horizontal(children) => {
                let (ids, shares) = Self::insert_shared(children, widgets, tiles);
                let id = tiles.insert_horizontal_tile(ids.clone());
                set_shares(tiles, id, &ids, &shares);
                id
            }
            Self::Vertical(children) => {
                let (ids, shares) = Self::insert_shared(children, widgets, tiles);
                let id = tiles.insert_vertical_tile(ids.clone());
                set_shares(tiles, id, &ids, &shares);
                id
            }
        }
    }

    fn insert_shared(
        children: Vec<(f32, Self)>,
        widgets: &mut Widgets,
        tiles: &mut Tiles<SlotId>,
    ) -> (Vec<TileId>, Vec<f32>) {
        children
            .into_iter()
            .map(|(share, c)| (c.insert(widgets, tiles), share))
            .unzip()
    }
}

fn set_shares(tiles: &mut Tiles<SlotId>, id: TileId, children: &[TileId], shares: &[f32]) {
    if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(id) {
        for (child, share) in children.iter().zip(shares) {
            linear.shares.set_share(*child, *share);
        }
    }
}

#[cfg(test)]
mod tests {
    use egui_tiles::{Container, LinearDir, Tile};

    use super::Layout;

    #[test]
    fn splits_keep_their_order_and_shares() {
        let (widgets, tree) = Layout::Vertical(vec![
            (
                3.0,
                Layout::Horizontal(vec![(1.0, Layout::View("a")), (2.0, Layout::View("b"))]),
            ),
            (
                1.0,
                Layout::Tabs(vec![Layout::View("c"), Layout::View("d")]),
            ),
        ])
        .build(None, "");
        assert_eq!(widgets.len(), 4, "one slot per view");
        let root = tree.root().expect("a root");
        let Some(Tile::Container(Container::Linear(v))) = tree.tiles.get(root) else {
            panic!("the root is a split");
        };
        assert_eq!(v.dir, LinearDir::Vertical, "the root splits top and bottom");
        assert_eq!(v.children.len(), 2, "top and bottom");
        assert_eq!(v.shares[v.children[0]], 3.0, "the top's share");
        let Some(Tile::Container(Container::Linear(h))) = tree.tiles.get(v.children[0]) else {
            panic!("the top is a split");
        };
        assert_eq!(
            h.dir,
            LinearDir::Horizontal,
            "the top splits left and right"
        );
        assert_eq!(h.shares[h.children[1]], 2.0, "the right's share");
    }
}
