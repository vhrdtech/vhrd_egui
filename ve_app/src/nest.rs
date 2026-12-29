//! A tabs tile holds panes only (WID-18): a split inside one would show a second tab bar, titled after the split,
//! over the bars of its own tiles. [`flatten`] lifts such a split out, so splits sit directly in splits.
//!
//! egui_tiles makes the shape when a tab is dropped on a half of a pane (it splits the pane inside its tabs);
//! arrangements added beside others ([`crate::Shell::arrange_beside`]) and layouts saved before hold it too.

use egui::Pos2;
use egui_tiles::{Container, Tabs, Tile, TileId, Tiles};
use ve_frame::SlotId;

use crate::state::Tree;

/// A tile the pointer let go of this frame, and where.
#[derive(Clone, Copy)]
pub(crate) struct Drop {
    pub(crate) tile: TileId,
    pub(crate) at: Pos2,
}

/// Lifts every split out of the tabs tiles of `tree`. No widget closes.
///
/// The split takes the place of the tabs that held it. The other tabs move into one tab group of the split: the one
/// nearest to where `drop` ended, the dropped tile aside, else the first. Of several splits in one tabs tile the
/// active one stays (else the first); the panes of the others become tabs too. Tabs in tabs are joined.
pub(crate) fn flatten(tree: &mut Tree, drop: Option<Drop>) {
    let nested = |tile: &Tile<SlotId>| match tile {
        Tile::Container(Container::Tabs(tabs)) => holds_container(&tree.tiles, tabs),
        _ => false,
    };
    if !tree.tiles.tiles().any(nested) {
        return;
    }
    if let Some(root) = tree.root() {
        flatten_tile(&mut tree.tiles, root, drop);
    }
}

fn holds_container(tiles: &Tiles<SlotId>, tabs: &Tabs) -> bool {
    tabs.children
        .iter()
        .any(|child| matches!(tiles.get(*child), Some(Tile::Container(_))))
}

/// Flattens the tile `id` and all under it; what it becomes keeps the id, so its parent and its share stay.
fn flatten_tile(tiles: &mut Tiles<SlotId>, id: TileId, drop: Option<Drop>) {
    // Out of the map while its children are visited: a saved tree with a loop ends here.
    let Some(mut tile) = tiles.remove(id) else {
        return;
    };
    if let Tile::Container(container) = &mut tile {
        for child in container.children_vec() {
            flatten_tile(tiles, child, drop);
        }
        if let Container::Tabs(tabs) = container
            && holds_container(tiles, tabs)
        {
            *container = lifted(tiles, tabs, drop);
        }
    }
    tiles.insert(id, tile);
}

/// What takes the place of `tabs`, whose children are flat already: its split, else the tabs with panes only.
fn lifted(tiles: &mut Tiles<SlotId>, tabs: &Tabs, drop: Option<Drop>) -> Container {
    let is_split = |id: &TileId| match tiles.get(*id) {
        Some(Tile::Container(container)) => !matches!(container, Container::Tabs(_)),
        _ => false,
    };
    let split = tabs
        .active
        .filter(is_split)
        .or_else(|| tabs.children.iter().copied().find(is_split));

    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut active = None;
    let mut passed = false;
    for child in &tabs.children {
        if Some(*child) == split {
            passed = true;
            continue;
        }
        let side = if passed { &mut after } else { &mut before };
        let shown = take_panes(tiles, *child, side);
        if tabs.active == Some(*child) {
            active = shown;
        }
    }

    let Some(Tile::Container(mut split)) = split.and_then(|id| tiles.remove(id)) else {
        return group(before, active);
    };
    if before.is_empty() && after.is_empty() {
        return split;
    }
    let mut leaves = Vec::new();
    leaves_of(tiles, None, &split, &mut leaves);
    let Some((parent, leaf)) = host(tiles, &leaves, drop) else {
        before.append(&mut after);
        return group(before, active);
    };
    if let Some(Tile::Container(Container::Tabs(host))) = tiles.get_mut(leaf) {
        before.append(&mut host.children);
        before.append(&mut after);
        host.children = before;
        host.active = active.or(host.active);
        return split;
    }
    before.push(leaf);
    before.append(&mut after);
    let host = tiles.insert_container(group(before, active.or(Some(leaf))));
    let holder = match parent {
        None => Some(&mut split),
        Some(id) => match tiles.get_mut(id) {
            Some(Tile::Container(container)) => Some(container),
            _ => None,
        },
    };
    let replaced = holder.and_then(|holder| holder.replace_child(leaf, host));
    debug_assert!(replaced.is_some(), "the leaf was found in its parent");
    split
}

/// Tabs of `panes`, `active` the open one, else the first.
fn group(panes: Vec<TileId>, active: Option<TileId>) -> Container {
    let mut tabs = Tabs::new(panes);
    tabs.active = active.or(tabs.active);
    Container::Tabs(tabs)
}

/// Adds the panes under `id` to `out` in their order and drops the containers around them; the pane to show of them,
/// the open tab of a tabs tile, else the first.
fn take_panes(tiles: &mut Tiles<SlotId>, id: TileId, out: &mut Vec<TileId>) -> Option<TileId> {
    if matches!(tiles.get(id), Some(Tile::Pane(_))) {
        out.push(id);
        return Some(id);
    }
    let Some(Tile::Container(container)) = tiles.remove(id) else {
        return None;
    };
    let open = match &container {
        Container::Tabs(tabs) => tabs.active,
        _ => None,
    };
    let mut shown = None;
    for child in container.children_vec() {
        let pane = take_panes(tiles, child, out);
        if shown.is_none() || open == Some(child) {
            shown = pane.or(shown);
        }
    }
    shown
}

/// The tab groups and bare panes under `container` in their order, each with the container it is in: `at`, `None`
/// for the outermost.
fn leaves_of(
    tiles: &Tiles<SlotId>,
    at: Option<TileId>,
    container: &Container,
    out: &mut Vec<(Option<TileId>, TileId)>,
) {
    for child in container.children() {
        match tiles.get(*child) {
            Some(Tile::Container(Container::Tabs(_)) | Tile::Pane(_)) => out.push((at, *child)),
            Some(Tile::Container(inner)) => leaves_of(tiles, Some(*child), inner, out),
            None => {}
        }
    }
}

/// The leaf that takes the other tabs in: the nearest to the drop, the dropped tile aside, else the first.
fn host(
    tiles: &Tiles<SlotId>,
    leaves: &[(Option<TileId>, TileId)],
    drop: Option<Drop>,
) -> Option<(Option<TileId>, TileId)> {
    let first = leaves.first().copied();
    let Some(drop) = drop else {
        return first;
    };
    let distance = |id: TileId| {
        tiles
            .rect(id)
            .map_or(f32::INFINITY, |rect| rect.distance_sq_to_pos(drop.at))
    };
    leaves
        .iter()
        .copied()
        .filter(|(_, id)| *id != drop.tile)
        .min_by(|(_, a), (_, b)| distance(*a).total_cmp(&distance(*b)))
        .or(first)
}

#[cfg(test)]
mod tests {
    use egui::{Id, pos2};
    use egui_tiles::{Container, Tile, TileId, Tiles};
    use ve_frame::SlotId;

    use super::{Drop, flatten};
    use crate::state::Tree;

    /// The pane of slot `n`.
    fn pane(tiles: &mut Tiles<SlotId>, n: u64) -> TileId {
        tiles.insert_pane(SlotId(n))
    }

    /// Tabs of the panes `slots`.
    fn tabs(tiles: &mut Tiles<SlotId>, slots: &[u64]) -> TileId {
        let panes = slots.iter().map(|n| pane(tiles, *n)).collect();
        tiles.insert_tab_tile(panes)
    }

    fn tree(root: TileId, tiles: Tiles<SlotId>) -> Tree {
        Tree::new(Id::unique("nest"), root, tiles)
    }

    fn activate(tiles: &mut Tiles<SlotId>, at: TileId, child: TileId) {
        let Some(Tile::Container(Container::Tabs(tabs))) = tiles.get_mut(at) else {
            panic!("tabs");
        };
        tabs.set_active(child);
    }

    /// The tree as text: `H[..]` and `V[..]` for splits, `(..)` for tabs with the active one starred.
    fn shape(tree: &Tree) -> String {
        fn walk(tiles: &Tiles<SlotId>, id: TileId) -> String {
            let list =
                |ids: &[TileId]| -> Vec<String> { ids.iter().map(|id| walk(tiles, *id)).collect() };
            match tiles.get(id).expect("no dangling child") {
                Tile::Pane(slot) => slot.0.to_string(),
                Tile::Container(Container::Tabs(tabs)) => {
                    let names: Vec<String> = tabs
                        .children
                        .iter()
                        .map(|c| {
                            let star = if tabs.active == Some(*c) { "*" } else { "" };
                            format!("{}{star}", walk(tiles, *c))
                        })
                        .collect();
                    format!("({})", names.join(" "))
                }
                Tile::Container(Container::Linear(split)) => {
                    let dir = match split.dir {
                        egui_tiles::LinearDir::Horizontal => "H",
                        egui_tiles::LinearDir::Vertical => "V",
                    };
                    format!("{dir}[{}]", list(&split.children).join(" "))
                }
                Tile::Container(Container::Grid(_)) => "grid".to_owned(),
            }
        }
        walk(&tree.tiles, tree.root().expect("a root"))
    }

    #[test]
    fn a_split_alone_in_tabs_takes_their_place_and_share() {
        let mut tiles = Tiles::default();
        let (a, b, c) = (
            tabs(&mut tiles, &[1]),
            tabs(&mut tiles, &[2]),
            tabs(&mut tiles, &[3]),
        );
        let inner = tiles.insert_vertical_tile(vec![a, b]);
        let wrap = tiles.insert_tab_tile(vec![inner]);
        let root = tiles.insert_horizontal_tile(vec![wrap, c]);
        if let Some(Tile::Container(Container::Linear(split))) = tiles.get_mut(root) {
            split.shares.set_share(wrap, 3.0);
        }
        let mut tree = tree(root, tiles);
        flatten(&mut tree, None);
        assert_eq!(shape(&tree), "H[V[(1*) (2*)] (3*)]");
        assert_eq!(tree.root(), Some(root), "the root keeps its id");
        let Some(Tile::Container(Container::Linear(split))) = tree.tiles.get(root) else {
            panic!("the root split stays");
        };
        assert!(
            (split.shares[split.children[0]] - 3.0).abs() < f32::EPSILON,
            "the share kept"
        );
    }

    #[test]
    fn the_other_tabs_join_the_first_group_in_their_order() {
        let mut tiles = Tiles::default();
        let (one, four) = (pane(&mut tiles, 1), pane(&mut tiles, 4));
        let (a, b) = (tabs(&mut tiles, &[2]), tabs(&mut tiles, &[3]));
        let split = tiles.insert_horizontal_tile(vec![a, b]);
        let root = tiles.insert_tab_tile(vec![one, split, four]);
        activate(&mut tiles, root, four);
        let mut tree = tree(root, tiles);
        flatten(&mut tree, None);
        assert_eq!(shape(&tree), "H[(1 2 4*) (3*)]", "the open tab stays open");
    }

    #[test]
    fn of_two_splits_the_open_one_stays_and_no_pane_is_lost() {
        let mut tiles = Tiles::default();
        let (a, b) = (tabs(&mut tiles, &[1]), tabs(&mut tiles, &[2]));
        let hidden = tiles.insert_vertical_tile(vec![a, b]);
        let (c, d) = (tabs(&mut tiles, &[3]), tabs(&mut tiles, &[4]));
        let open = tiles.insert_horizontal_tile(vec![c, d]);
        let root = tiles.insert_tab_tile(vec![hidden, open]);
        activate(&mut tiles, root, open);
        let mut tree = tree(root, tiles);
        flatten(&mut tree, None);
        assert_eq!(shape(&tree), "H[(1 2 3*) (4*)]");
    }

    #[test]
    fn tabs_in_tabs_are_joined() {
        let mut tiles = Tiles::default();
        let one = pane(&mut tiles, 1);
        let inner = tabs(&mut tiles, &[2, 3]);
        let root = tiles.insert_tab_tile(vec![one, inner]);
        activate(&mut tiles, root, inner);
        let mut tree = tree(root, tiles);
        flatten(&mut tree, None);
        assert_eq!(shape(&tree), "(1 2* 3)");
    }

    #[test]
    fn after_a_drop_the_other_tabs_stay_with_the_pane_split() {
        let mut tiles = Tiles::default();
        let one = pane(&mut tiles, 1);
        let (dropped, two) = (pane(&mut tiles, 3), pane(&mut tiles, 2));
        let split = tiles.insert_vertical_tile(vec![dropped, two]);
        let root = tiles.insert_tab_tile(vec![one, split]);
        activate(&mut tiles, root, split);
        let mut tree = tree(root, tiles);
        let drop = Drop {
            tile: dropped,
            at: pos2(10.0, 10.0),
        };
        flatten(&mut tree, Some(drop));
        assert_eq!(shape(&tree), "V[3 (1 2*)]", "not with the dropped tile");
    }

    #[test]
    fn a_tree_without_the_shape_stays() {
        let mut tiles = Tiles::default();
        let (a, b) = (tabs(&mut tiles, &[1, 2]), tabs(&mut tiles, &[3]));
        let root = tiles.insert_horizontal_tile(vec![a, b]);
        let mut tree = tree(root, tiles);
        let before = tree.clone();
        flatten(&mut tree, None);
        assert_eq!(tree, before);
    }
}
