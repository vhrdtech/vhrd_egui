//! One owner's part of the arrangement (CHR-66): the tabs of a desk, a desk cut to the widgets kept, and a desk's
//! tabs and OS windows added beside those of another.
//!
//! A tab is a child of the root tabs container of a grid, the main window's or an extra OS window's; a root that is
//! no tabs container is one tab. A widget outside the grids (floating, alone in its OS window) is a tab of its own.

use std::collections::{BTreeMap, BTreeSet};

use egui_tiles::{Container, Grid, Linear, SimplificationOptions, Tabs, Tile, TileId, Tiles};
use ve_frame::{SlotId, ViewportSlot};
use ve_widget::Widget;

use crate::shown::{Fronts, Shown};
use crate::state::{Desk, Tree, reseat_tree};

/// Decides per widget whether it stays, given the widgets of its tab (itself among them).
pub(crate) type Keep<'k> = &'k dyn Fn(&dyn Widget, &[&dyn Widget]) -> bool;

/// The tabs of the root of `tree`: the children of a tabs container, else the root alone.
fn tab_roots(tree: &Tree) -> Vec<TileId> {
    let Some(root) = tree.root() else {
        return Vec::new();
    };
    match tree.tiles.get(root) {
        Some(Tile::Container(Container::Tabs(tabs))) => tabs.children.clone(),
        _ => vec![root],
    }
}

/// The active tab of the root of `tree`: the active child of a tabs container, else the root alone.
fn active_tab(tree: &Tree) -> Option<TileId> {
    let root = tree.root()?;
    match tree.tiles.get(root) {
        Some(Tile::Container(Container::Tabs(tabs))) => tabs.active,
        _ => Some(root),
    }
}

/// The widgets of the panes under `id`, in the order of the tiles.
fn panes_under(tiles: &Tiles<SlotId>, id: TileId, out: &mut Vec<SlotId>) {
    match tiles.get(id) {
        Some(Tile::Pane(slot)) => out.push(*slot),
        Some(Tile::Container(container)) => {
            for child in container.children() {
                panes_under(tiles, *child, out);
            }
        }
        None => {}
    }
}

/// The widgets of each tab of `desk`: the tabs of the main window's grid, of each extra OS window's grid, then each
/// widget outside them as a tab of its own. Every widget is in one tab.
fn tabs(desk: &Desk) -> Vec<Vec<SlotId>> {
    let in_grid = |id: SlotId, viewport: ViewportSlot| {
        desk.widgets.get(id).is_some_and(|s| {
            let p = s.frame.placement;
            p.viewport == viewport && !p.floating && !p.alone
        })
    };
    let grids = std::iter::once((ViewportSlot::MAIN, &desk.tree))
        .chain(desk.extra.iter().map(|(n, tree)| (ViewportSlot(*n), tree)));
    let mut seen = BTreeSet::new();
    let mut tabs = Vec::new();
    for (viewport, tree) in grids {
        for tab in tab_roots(tree) {
            let mut panes = Vec::new();
            panes_under(&tree.tiles, tab, &mut panes);
            panes.retain(|id| in_grid(*id, viewport) && seen.insert(*id));
            if !panes.is_empty() {
                tabs.push(panes);
            }
        }
    }
    for slot in desk.widgets.iter() {
        if seen.insert(slot.id) {
            tabs.push(vec![slot.id]);
        }
    }
    tabs
}

/// The widgets of `desk` that `keep` keeps.
pub(crate) fn kept(desk: &Desk, keep: Keep<'_>) -> BTreeSet<SlotId> {
    let mut kept = BTreeSet::new();
    for tab in tabs(desk) {
        let slots: Vec<(SlotId, &dyn Widget)> = tab
            .iter()
            .filter_map(|id| desk.widgets.get(*id))
            .map(|s| (s.id, s.widget.as_ref()))
            .collect();
        let widgets: Vec<&dyn Widget> = slots.iter().map(|(_, w)| *w).collect();
        for (id, widget) in &slots {
            if keep(*widget, &widgets) {
                kept.insert(*id);
            }
        }
    }
    kept
}

/// `desk` with only the widgets of `kept`: the others closed, their panes taken out of the trees, emptied
/// containers and tabs gone, the splits left with their shares; where the open tab went, the last one shown opens. An
/// extra OS window stays while a widget is in it.
pub(crate) fn cut(desk: &mut Desk, kept: &BTreeSet<SlotId>) {
    let gone: Vec<SlotId> = desk
        .widgets
        .iter()
        .map(|s| s.id)
        .filter(|id| !kept.contains(id))
        .collect();
    for id in gone {
        desk.widgets.remove(id);
    }
    cut_tree(&mut desk.tree, &mut desk.shown, kept);
    for tree in desk.extra.values_mut() {
        cut_tree(tree, &mut desk.shown, kept);
    }
    desk.shown.retain(|id| kept.contains(&id));
    let open = desk.widgets.viewports();
    desk.extra.retain(|n, _| open.contains(&ViewportSlot(*n)));
}

/// `tree` with only the panes of `kept`, its emptied containers pruned.
fn cut_tree(tree: &mut Tree, shown: &mut Shown, kept: &BTreeSet<SlotId>) {
    shown.note(tree);
    let fronts = Fronts::of(tree);
    let gone: Vec<TileId> = tree
        .tiles
        .iter()
        .filter_map(|(tile, t)| match t {
            Tile::Pane(id) if !kept.contains(id) => Some(*tile),
            _ => None,
        })
        .collect();
    for tile in gone {
        tree.remove_recursively(tile);
    }
    fronts.mend(tree, shown);
    if tree.root.is_some_and(|root| tree.tiles.get(root).is_none()) {
        tree.root = None;
    }
    tree.simplify(&SimplificationOptions {
        prune_empty_tabs: true,
        prune_empty_containers: true,
        ..SimplificationOptions::OFF
    });
}

/// Adds the widgets, tabs and extra OS windows of `from` to `desk`, named `name`, in the shell scoped `scope`,
/// leaving those open as they are. The widgets get fresh slots, the OS windows fresh numbers; an app view open on
/// `desk` already is not added again. Each added widget goes through `init` first. The main window's root becomes a
/// tabs container when it is none, and the added tab active in `from` is the active one, else the first added.
pub(crate) fn add_beside(
    desk: &mut Desk,
    mut from: Desk,
    scope: Option<&str>,
    name: &str,
    mut init: impl FnMut(&mut dyn Widget),
) {
    let open_views: BTreeSet<String> = desk
        .widgets
        .iter()
        .filter_map(|s| s.widget.app_view().map(str::to_owned))
        .collect();
    let new: BTreeSet<SlotId> = from
        .widgets
        .iter()
        .filter(|s| s.widget.app_view().is_none_or(|k| !open_views.contains(k)))
        .map(|s| s.id)
        .collect();
    // Before the cut, which opens another tab where the active one goes.
    let front = active_tab(&from.tree);
    // Also drops panes that name no widget of `from`, so every pane left has a new slot below.
    cut(&mut from, &new);

    let mut next = desk
        .widgets
        .viewports()
        .iter()
        .map(|v| v.0)
        .chain(desk.extra.keys().copied())
        .max()
        .unwrap_or(0);
    let mut viewports = BTreeMap::new();
    for viewport in from.widgets.viewports() {
        if !viewport.is_main() {
            next += 1;
            viewports.insert(viewport.0, next);
        }
    }

    let mut slots = BTreeMap::new();
    let ids: Vec<SlotId> = from.widgets.iter().map(|s| s.id).collect();
    for id in ids {
        let Some(mut slot) = from.widgets.remove(id) else {
            continue;
        };
        if let Some(n) = viewports.get(&slot.frame.placement.viewport.0) {
            slot.frame.placement.viewport = ViewportSlot(*n);
        }
        init(slot.widget.as_mut());
        slots.insert(id, desk.widgets.add_slot(slot));
    }

    desk.shown.extend(&from.shown, |id| slots.get(&id).copied());

    let mut added = Vec::new();
    let mut active = None;
    for tab in tab_roots(&from.tree) {
        let Some(copy) = copy_tile(&from.tree.tiles, tab, &mut desk.tree.tiles, &slots) else {
            continue;
        };
        if front == Some(tab) {
            active = Some(copy);
        }
        added.push(copy);
    }
    add_tabs(&mut desk.tree, &added, active);

    for (n, mut tree) in from.extra {
        let Some(m) = viewports.get(&n) else {
            continue;
        };
        for tile in tree.tiles.tiles_mut() {
            if let Tile::Pane(id) = tile {
                debug_assert!(slots.contains_key(id), "the cut left only added widgets");
                if let Some(new) = slots.get(id) {
                    *id = *new;
                }
            }
        }
        reseat_tree(&mut tree, Desk::tree_id(scope, name, Some(*m)));
        desk.extra.insert(*m, tree);
    }
}

/// Copies the tile `id` of `from` with all under it into `to`, its panes naming the widgets' new slots; the id of
/// the copy. `None` when nothing of it is left.
fn copy_tile(
    from: &Tiles<SlotId>,
    id: TileId,
    to: &mut Tiles<SlotId>,
    slots: &BTreeMap<SlotId, SlotId>,
) -> Option<TileId> {
    match from.get(id)? {
        Tile::Pane(slot) => Some(to.insert_pane(*slots.get(slot)?)),
        Tile::Container(container) => {
            let children: Vec<(TileId, TileId)> = container
                .children()
                .filter_map(|child| Some((*child, copy_tile(from, *child, to, slots)?)))
                .collect();
            if children.is_empty() {
                return None;
            }
            let new_ids = children.iter().map(|(_, new)| *new).collect();
            let new_of = |old: TileId| children.iter().find(|(o, _)| *o == old).map(|(_, n)| *n);
            let copy = match container {
                Container::Tabs(tabs) => {
                    let mut copy = Tabs::new(new_ids);
                    if let Some(active) = tabs.active.and_then(new_of) {
                        copy.set_active(active);
                    }
                    Container::Tabs(copy)
                }
                Container::Linear(linear) => {
                    let mut copy = Linear::new(linear.dir, new_ids);
                    for (old, new) in &children {
                        copy.shares.set_share(*new, linear.shares[*old]);
                    }
                    Container::Linear(copy)
                }
                Container::Grid(grid) => {
                    let mut copy = Grid::new(new_ids);
                    copy.layout = grid.layout;
                    copy.col_shares.clone_from(&grid.col_shares);
                    copy.row_shares.clone_from(&grid.row_shares);
                    Container::Grid(copy)
                }
            };
            Some(to.insert_container(copy))
        }
    }
}

/// Adds the tiles `added` (already in `tree`'s tiles) as tabs of `tree`'s root, `active` the active one, else the
/// first of them; a root that is no tabs container becomes the first tab of a new one.
fn add_tabs(tree: &mut Tree, added: &[TileId], active: Option<TileId>) {
    let Some(active) = active.or_else(|| added.first().copied()) else {
        return;
    };
    let root = match tree.root() {
        Some(root)
            if matches!(
                tree.tiles.get(root),
                Some(Tile::Container(Container::Tabs(_)))
            ) =>
        {
            root
        }
        Some(root) => tree.tiles.insert_tab_tile(vec![root]),
        None => tree.tiles.insert_tab_tile(Vec::new()),
    };
    tree.root = Some(root);
    if let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get_mut(root) {
        tabs.children.extend_from_slice(added);
        tabs.set_active(active);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use egui_tiles::{Container, Tile, TileId};
    use ve_frame::{Placement, SlotId, ViewportSlot};
    use ve_widget::Widget;

    use super::{add_beside, cut, kept, tab_roots, tabs};
    use crate::layout::Layout;
    use crate::state::{Desk, Tree};

    /// A desk of `layout` on page `p`, unscoped.
    fn desk(layout: Layout) -> Desk {
        let (widgets, tree) = layout.build(None, "p");
        Desk {
            widgets,
            tree,
            ..Desk::empty()
        }
    }

    fn view(key: &'static str) -> (f32, Layout) {
        (1.0, Layout::View(key))
    }

    /// The slot of the view `key`.
    fn slot(desk: &Desk, key: &str) -> SlotId {
        desk.widgets
            .iter()
            .find(|s| s.widget.app_view() == Some(key))
            .map(|s| s.id)
            .expect("open")
    }

    /// The view keys of `ids`.
    fn keys(desk: &Desk, ids: &[SlotId]) -> Vec<String> {
        ids.iter()
            .filter_map(|id| desk.widgets.get(*id))
            .filter_map(|s| s.widget.app_view().map(str::to_owned))
            .collect()
    }

    /// The view keys of the panes under `tile` of `tree`.
    fn panes(desk: &Desk, tree: &Tree, tile: TileId) -> Vec<String> {
        let mut ids = Vec::new();
        super::panes_under(&tree.tiles, tile, &mut ids);
        keys(desk, &ids)
    }

    /// Moves the view `key` into the grid of the extra OS window `n`, its tree holding it alone.
    fn to_window(desk: &mut Desk, key: &str, n: u32) {
        let id = slot(desk, key);
        desk.widgets.get_mut(id).expect("open").frame.placement = Placement::grid(ViewportSlot(n));
        let pane = desk.tree.tiles.find_pane(&id).expect("in the main grid");
        desk.tree.remove_recursively(pane);
        desk.extra
            .insert(n, Tree::new_tabs(egui::Id::unique(n), vec![id]));
    }

    #[test]
    fn tabs_are_the_root_tabs_and_each_widget_outside_the_grid() {
        let mut d = desk(Layout::Tabs(vec![
            Layout::View("a"),
            Layout::Horizontal(vec![view("b"), view("c")]),
            Layout::View("d"),
        ]));
        let floating = slot(&d, "d");
        d.widgets
            .get_mut(floating)
            .expect("open")
            .frame
            .placement
            .floating = true;
        let groups: Vec<Vec<String>> = tabs(&d).iter().map(|t| keys(&d, t)).collect();
        assert_eq!(groups, [vec!["a"], vec!["b", "c"], vec!["d"]]);

        let split = desk(Layout::Vertical(vec![view("a"), view("b")]));
        let groups: Vec<Vec<String>> = tabs(&split).iter().map(|t| keys(&split, t)).collect();
        assert_eq!(groups, [vec!["a", "b"]], "a root split is one tab");
    }

    #[test]
    fn keep_sees_the_whole_tab() {
        let d = desk(Layout::Tabs(vec![
            Layout::View("a"),
            Layout::Horizontal(vec![view("b"), view("c")]),
        ]));
        let keep = |_: &dyn Widget, tab: &[&dyn Widget]| tab.len() == 2;
        let kept: Vec<SlotId> = kept(&d, &keep).into_iter().collect();
        assert_eq!(keys(&d, &kept), ["b", "c"]);
    }

    #[test]
    fn a_cut_keeps_the_shares_and_drops_emptied_tabs() {
        let mut d = desk(Layout::Tabs(vec![
            Layout::Horizontal(vec![
                (1.0, Layout::Tabs(vec![Layout::View("a")])),
                (2.0, Layout::Tabs(vec![Layout::View("b")])),
                (3.0, Layout::Tabs(vec![Layout::View("c")])),
            ]),
            Layout::View("d"),
        ]));
        let kept = BTreeSet::from([slot(&d, "a"), slot(&d, "c")]);
        cut(&mut d, &kept);
        assert_eq!(d.widgets.len(), 2, "b and d closed");
        let roots = tab_roots(&d.tree);
        assert_eq!(roots.len(), 1, "d's tab gone");
        let Some(Tile::Container(Container::Linear(split))) = d.tree.tiles.get(roots[0]) else {
            panic!("the split stays");
        };
        assert_eq!(split.children.len(), 2, "b's emptied tabs gone");
        let shares: Vec<f32> = split.children.iter().map(|c| split.shares[*c]).collect();
        assert_eq!(shares, [1.0, 3.0], "the shares kept");
    }

    #[test]
    fn added_widgets_and_windows_get_fresh_numbers() {
        let mut open = desk(Layout::Vertical(vec![view("a"), view("b")]));
        to_window(&mut open, "b", 1);
        let mut from = desk(Layout::Tabs(vec![
            Layout::View("c"),
            Layout::Horizontal(vec![view("d"), view("e")]),
        ]));
        to_window(&mut from, "e", 1);
        let before: Vec<SlotId> = open.widgets.iter().map(|s| s.id).collect();
        let mut inits = 0;
        add_beside(&mut open, from, None, "p", |_| inits += 1);

        assert_eq!(inits, 3, "only the added widgets are initialised");
        let ids: BTreeSet<SlotId> = open.widgets.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), 5, "no slot taken twice");
        let after: Vec<SlotId> = open.widgets.iter().map(|s| s.id).take(2).collect();
        assert_eq!(after, before, "the open widgets stay as they were");
        assert_eq!(
            open.widgets
                .get(slot(&open, "e"))
                .map(|s| s.frame.placement.viewport),
            Some(ViewportSlot(2)),
            "the added OS window gets a number of its own"
        );
        assert_eq!(
            panes(&open, &open.extra[&1], open.extra[&1].root().expect("root")),
            ["b"]
        );
        assert_eq!(
            panes(&open, &open.extra[&2], open.extra[&2].root().expect("root")),
            ["e"]
        );
        assert_eq!(open.extra[&2].id(), Desk::tree_id(None, "p", Some(2)));

        let roots = tab_roots(&open.tree);
        let groups: Vec<Vec<String>> = roots.iter().map(|t| panes(&open, &open.tree, *t)).collect();
        assert_eq!(
            groups,
            [vec!["a"], vec!["c"], vec!["d"]],
            "the split wrapped in tabs, then the added tabs"
        );
        let Some(Tile::Container(Container::Tabs(root))) =
            open.tree.tiles.get(open.tree.root().expect("root"))
        else {
            panic!("the root is tabs");
        };
        assert_eq!(root.active, Some(roots[1]), "the first added tab is active");
    }

    /// Makes the root tab holding the view `key` the active one.
    fn bring_to_front(desk: &mut Desk, key: &str) {
        let tab = tab_roots(&desk.tree)
            .into_iter()
            .find(|t| panes(desk, &desk.tree, *t) == [key])
            .expect("a tab of its own");
        let root = desk.tree.root().expect("root");
        let Some(Tile::Container(Container::Tabs(tabs))) = desk.tree.tiles.get_mut(root) else {
            panic!("the root is tabs");
        };
        tabs.set_active(tab);
    }

    /// The view keys of the active root tab of `desk`.
    fn front(desk: &Desk) -> Vec<String> {
        let tab = super::active_tab(&desk.tree).expect("an active tab");
        panes(desk, &desk.tree, tab)
    }

    #[test]
    fn the_tab_active_in_the_arrangement_stays_active() {
        let mut open = desk(Layout::Tabs(vec![Layout::View("a")]));
        let mut from = desk(Layout::Tabs(vec![Layout::View("b"), Layout::View("c")]));
        bring_to_front(&mut from, "c");
        add_beside(&mut open, from, None, "p", |_| {});
        assert_eq!(front(&open), ["c"]);
    }

    #[test]
    fn the_first_added_tab_is_active_when_the_active_one_is_gone() {
        let mut open = desk(Layout::Tabs(vec![Layout::View("a")]));
        let mut from = desk(Layout::Tabs(vec![
            Layout::View("b"),
            Layout::View("c"),
            Layout::View("a"),
        ]));
        bring_to_front(&mut from, "a");
        add_beside(&mut open, from, None, "p", |_| {});
        assert_eq!(front(&open), ["b"], "a is open already, so not added");
    }

    #[test]
    fn an_open_view_is_not_added_again() {
        let mut open = desk(Layout::Tabs(vec![Layout::View("a")]));
        let from = desk(Layout::Tabs(vec![Layout::View("a"), Layout::View("b")]));
        add_beside(&mut open, from, None, "p", |_| {});
        let keys: Vec<String> = open
            .widgets
            .iter()
            .filter_map(|s| s.widget.app_view().map(str::to_owned))
            .collect();
        assert_eq!(keys, ["a", "b"]);
        assert_eq!(tab_roots(&open.tree).len(), 2, "a's tab not added again");
    }
}
