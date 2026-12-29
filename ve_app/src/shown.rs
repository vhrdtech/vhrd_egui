//! The order in which the tabs of a desk were shown (WID-29): when the open tab of a group leaves it, the one shown
//! before comes to the front. egui_tiles knows the open tab only, and takes the first one then.
//!
//! One list for all windows of a desk is enough: a widget is in one group, so the list cut to a group is its order. A
//! tab that is moved to another group takes its place in time along.

use std::collections::BTreeSet;

use egui_tiles::{Container, Tabs, Tile, TileId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ve_frame::SlotId;

use crate::state::{Tree, Widgets};

/// The key of the order in a saved desk.
pub(crate) const KEY: &str = "shown";

/// Widgets in the order their tabs were shown, the last one last, each once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Shown(Vec<SlotId>);

impl Shown {
    /// The order in `saved`, a desk's, as far as it names `widgets`; none in a layout of an older build.
    pub(crate) fn read(saved: &Value, widgets: &Widgets) -> Self {
        let mut shown = Self::default();
        let ids = saved[KEY].as_array().into_iter().flatten();
        for id in ids.filter_map(Value::as_u64).map(SlotId) {
            // Named twice, the later place counts, as when it is shown again.
            if widgets.get(id).is_some() {
                shown.put_last(id);
            }
        }
        shown
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn put_last(&mut self, id: SlotId) {
        self.0.retain(|other| *other != id);
        self.0.push(id);
    }

    /// Takes the open tab of each group of `tree` as the one shown last in it.
    pub(crate) fn note(&mut self, tree: &Tree) {
        for tabs in groups(tree) {
            let slot = |tab: &TileId| tree.tiles.get_pane(tab).copied();
            let Some(open) = tabs.active.as_ref().and_then(slot) else {
                continue;
            };
            let here: BTreeSet<SlotId> = tabs.children.iter().filter_map(slot).collect();
            let last = self.0.iter().rev().find(|id| here.contains(id));
            if last != Some(&open) {
                self.put_last(open);
            }
        }
    }

    /// Forgets the widgets `keep` does not keep.
    pub(crate) fn retain(&mut self, keep: impl Fn(SlotId) -> bool) {
        self.0.retain(|id| keep(*id));
    }

    /// Adds `other`, its widgets under the numbers `renamed` gives them, as shown after those here.
    pub(crate) fn extend(&mut self, other: &Self, renamed: impl Fn(SlotId) -> Option<SlotId>) {
        for id in other.0.iter().filter_map(|id| renamed(*id)) {
            self.put_last(id);
        }
    }

    /// Adds this order, another window's, to that of the saved form `desk`. Which window comes first does not matter:
    /// they share no group.
    pub(crate) fn add_to(&self, desk: &mut Value) -> Result<(), serde_json::Error> {
        if self.is_empty() {
            return Ok(());
        }
        let mut all = match desk.get(KEY) {
            Some(saved) => Self::deserialize(saved)?,
            None => Self::default(),
        };
        all.extend(self, Some);
        desk[KEY] = serde_json::to_value(all)?;
        Ok(())
    }
}

/// The tab groups of `tree`.
fn groups(tree: &Tree) -> impl Iterator<Item = &Tabs> {
    tree.tiles.tiles().filter_map(|tile| match tile {
        Tile::Container(Container::Tabs(tabs)) => Some(tabs),
        _ => None,
    })
}

/// The open tab of each group of a tree and the tabs beside it, before some leave.
pub(crate) struct Fronts(Vec<Front>);

struct Front {
    open: TileId,
    tabs: Vec<TileId>,
}

impl Fronts {
    /// Those of `tree` where an open widget has others beside it.
    pub(crate) fn of(tree: &Tree) -> Self {
        let fronts = groups(tree).filter_map(|tabs| {
            let open = tabs.active.filter(|_| tabs.children.len() > 1)?;
            tree.tiles.get_pane(&open)?;
            Some(Front {
                open,
                tabs: tabs.children.clone(),
            })
        });
        Self(fronts.collect())
    }

    /// Opens another tab in each group of `tree` that its open one left: the last one of `shown` still there, without
    /// one the neighbour, which is the next tab to the right, else to the left. Call it before new tabs are opened.
    pub(crate) fn mend(self, tree: &mut Tree, shown: &Shown) {
        for Front { open, tabs } in self.0 {
            let home = tree.tiles.parent_of(open);
            let is_left = |tab: &TileId| {
                *tab != open
                    && tree.tiles.get_pane(tab).is_some()
                    && tree.tiles.parent_of(*tab) != home
            };
            let at = tabs.iter().position(|tab| *tab == open).unwrap_or_default();
            let (before, after) = tabs.split_at(at);
            // The nearest first.
            let left: Vec<TileId> = after
                .iter()
                .chain(before.iter().rev())
                .copied()
                .filter(is_left)
                .collect();
            let of = |id: &SlotId| {
                let mut left = left.iter().copied();
                left.find(|tab| tree.tiles.get_pane(tab) == Some(id))
            };
            let last = shown.0.iter().rev().find_map(of);
            let Some(next) = last.or(left.first().copied()) else {
                continue;
            };
            let Some(group) = tree.tiles.parent_of(next) else {
                continue;
            };
            if let Some(Tile::Container(Container::Tabs(group))) = tree.tiles.get_mut(group)
                && group.active.is_none_or(|open| left.contains(&open))
            {
                group.set_active(next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use egui_tiles::{Container, Tile, TileId, Tiles};
    use serde_json::json;
    use ve_frame::SlotId;

    use super::{Fronts, KEY, Shown};
    use crate::state::Tree;

    /// Tabs of the slots `left` beside tabs of the slots `right`; the first of each is open.
    fn split(left: &[u64], right: &[u64]) -> Tree {
        let mut tiles = Tiles::default();
        let sides = [left, right].map(|slots| {
            let panes = slots.iter().map(|n| tiles.insert_pane(SlotId(*n)));
            let panes = panes.collect();
            tiles.insert_tab_tile(panes)
        });
        let root = tiles.insert_horizontal_tile(sides.to_vec());
        Tree::new(egui::Id::unique("shown"), root, tiles)
    }

    fn pane(tree: &Tree, slot: u64) -> TileId {
        tree.tiles.find_pane(&SlotId(slot)).expect("open")
    }

    /// Opens the tab of `slot`, as a click on it does, and notes it.
    fn show(tree: &mut Tree, shown: &mut Shown, slot: u64) {
        let pane = pane(tree, slot);
        assert!(tree.make_active(|id, _| id == pane));
        shown.note(tree);
    }

    fn close(tree: &mut Tree, shown: &Shown, slots: &[u64]) {
        let fronts = Fronts::of(tree);
        for slot in slots {
            let pane = pane(tree, *slot);
            tree.remove_recursively(pane);
        }
        fronts.mend(tree, shown);
    }

    /// The slots of the open tabs, sorted.
    fn open(tree: &Tree) -> Vec<u64> {
        let tabs = tree.tiles.tiles().filter_map(|tile| match tile {
            Tile::Container(Container::Tabs(tabs)) => tabs.active,
            _ => None,
        });
        let mut open: Vec<u64> = tabs
            .map(|tab| tree.tiles.get_pane(&tab).expect("a widget").0)
            .collect();
        open.sort_unstable();
        open
    }

    #[test]
    fn each_group_goes_back_in_its_own_order() {
        let mut tree = split(&[1, 2, 3], &[4, 5, 6]);
        let mut shown = Shown::default();
        shown.note(&tree);
        for slot in [2, 5, 3, 6] {
            show(&mut tree, &mut shown, slot);
        }
        close(&mut tree, &shown, &[3]);
        assert_eq!(open(&tree), [2, 6]);
        close(&mut tree, &shown, &[6]);
        assert_eq!(open(&tree), [2, 5]);
    }

    #[test]
    fn several_that_leave_at_once_are_passed_over() {
        let mut tree = split(&[1, 2, 3, 7], &[4]);
        let mut shown = Shown::default();
        for slot in [7, 2, 3] {
            show(&mut tree, &mut shown, slot);
        }
        close(&mut tree, &shown, &[3, 2]);
        assert_eq!(open(&tree), [4, 7]);
    }

    #[test]
    fn without_an_order_the_neighbour_opens() {
        let shown = Shown::default();
        let mut tree = split(&[1, 2, 3], &[4]);
        let second = pane(&tree, 2);
        tree.make_active(|id, _| id == second);
        close(&mut tree, &shown, &[2]);
        assert_eq!(open(&tree), [3, 4], "the one at the right");
        close(&mut tree, &shown, &[3]);
        assert_eq!(open(&tree), [1, 4], "at the end the one at the left");
    }

    #[test]
    fn a_tab_behind_that_leaves_changes_nothing() {
        let mut tree = split(&[1, 2, 3], &[4]);
        let mut shown = Shown::default();
        show(&mut tree, &mut shown, 3);
        show(&mut tree, &mut shown, 1);
        close(&mut tree, &shown, &[3]);
        assert_eq!(open(&tree), [1, 4]);
    }

    #[test]
    fn a_steady_tree_leaves_the_order_as_it_is() {
        let tree = split(&[1, 2], &[4, 5]);
        let mut shown = Shown::default();
        shown.note(&tree);
        let before = shown.clone();
        shown.note(&tree);
        assert_eq!(shown, before);
    }

    #[test]
    fn the_orders_of_two_windows_are_saved_as_one() {
        let order = |slots: &[u64]| Shown(slots.iter().map(|n| SlotId(*n)).collect());
        let mut desk = json!({});
        order(&[]).add_to(&mut desk).expect("written");
        assert_eq!(desk, json!({}), "no order, no key");
        order(&[1, 2, 3]).add_to(&mut desk).expect("written");
        order(&[2, 4]).add_to(&mut desk).expect("written");
        assert_eq!(desk[KEY], json!([1, 3, 2, 4]));
    }
}
