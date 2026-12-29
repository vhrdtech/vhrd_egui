//! A desk's tiles as plain values, to read and to set back whole (WID-27): what an app moves, resizes, tabs, pops out or
//! puts back is one change of these values, and the screen changes once.
//!
//! The widgets themselves stay: the same instances with their state, slots and the keyboard focus inside them.

use std::collections::{BTreeMap, BTreeSet};

use egui::Vec2;
use egui_tiles::{Container, Linear, LinearDir, Tabs, Tile, TileId, Tiles};
use ve_frame::{Applied, Placement, SlotId, ViewportSlot};

use crate::shown::Shown;
use crate::state::{Desk, Tree, Widgets};
use crate::{body, nest, tiles};

/// How many passes of its window a wanted grid waits for widgets that come from another one.
const PASSES_MAX: u8 = 60;

/// How long after a key the person counts as typing, in seconds.
const TYPING_SECS: f64 = 1.0;

/// One OS window of a desk: its tiles, or the one widget it is for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// Which window. [`crate::Shell::set_grids`] opens one for a number no window has.
    pub window: ViewportSlot,
    /// The tiles; `None` without any.
    pub root: Option<Node>,
    /// The widget alone in the window: it has no tiles then, and takes none.
    pub alone: Option<SlotId>,
    /// The widgets floating over the window.
    pub floating: Vec<SlotId>,
    /// How large each widget's tile was drawn last, in points with its tab bar; one behind another tab has the size of
    /// their tile. Not read when the grid is set.
    pub sizes: BTreeMap<SlotId, Vec2>,
}

/// A tile, or a split of tiles.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// Side by side, left to right, each with its share of the width.
    Horizontal(Vec<(f32, Node)>),
    /// One above the other, top to bottom, each with its share of the height.
    Vertical(Vec<(f32, Node)>),
    /// One tile: the widgets on its tabs, left to right, and the one in front.
    Tabs {
        /// The widgets.
        tabs: Vec<SlotId>,
        /// The one shown.
        active: Option<SlotId>,
    },
}

impl Node {
    /// The widgets in it, in the order of the tiles.
    pub fn slots(&self) -> Vec<SlotId> {
        match self {
            Self::Horizontal(parts) | Self::Vertical(parts) => {
                parts.iter().flat_map(|(_, part)| part.slots()).collect()
            }
            Self::Tabs { tabs, .. } => tabs.clone(),
        }
    }

    /// It without the widgets `keep` does not keep; `None` when nothing is left.
    fn kept(self, keep: &impl Fn(SlotId) -> bool) -> Option<Self> {
        let cut = |parts: Vec<(f32, Self)>| -> Vec<(f32, Self)> {
            let parts = parts.into_iter();
            parts
                .filter_map(|(share, part)| Some((share, part.kept(keep)?)))
                .collect()
        };
        let left = match self {
            Self::Horizontal(parts) => Self::Horizontal(cut(parts)),
            Self::Vertical(parts) => Self::Vertical(cut(parts)),
            Self::Tabs { mut tabs, active } => {
                tabs.retain(|slot| keep(*slot));
                let active = active.filter(|slot| tabs.contains(slot));
                Self::Tabs { tabs, active }
            }
        };
        match &left {
            Self::Horizontal(parts) | Self::Vertical(parts) if parts.is_empty() => None,
            Self::Tabs { tabs, .. } if tabs.is_empty() => None,
            _ => Some(left),
        }
    }
}

/// What the person's hands do on a desk ([`crate::Shell::hands`]): what an app does not change under them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hands {
    /// The pointer is pressed in one of its windows: a tile may be dragged, or the edge between two.
    pub is_holding: bool,
    /// The widget the person typed in within the last second.
    pub typing: Option<SlotId>,
}

impl Hands {
    /// The hands in the window `ctx` draws, over `widgets`.
    pub(crate) fn of(ctx: &egui::Context, widgets: &Widgets) -> Self {
        let (is_holding, is_typed, now) = ctx.input(|i| {
            let is_key = |event: &egui::Event| {
                matches!(
                    event,
                    egui::Event::Key { pressed: true, .. }
                        | egui::Event::Text(_)
                        | egui::Event::Paste(_)
                        | egui::Event::Ime(_)
                )
            };
            (i.pointer.any_down(), i.events.iter().any(is_key), i.time)
        });
        let key = egui::Id::unique(("ve_app::typed", widgets.scope(), ctx.viewport_id()));
        if is_typed {
            ctx.data_mut(|data| data.insert_temp(key, now));
            // to tell that it is over
            ctx.request_repaint_after_secs(TYPING_SECS as f32);
        }
        let is_typing = ctx
            .data(|data| data.get_temp::<f64>(key))
            .is_some_and(|at| now - at < TYPING_SECS);
        let typing = is_typing.then(|| focused(ctx, widgets)).flatten();
        Self { is_holding, typing }
    }

    /// Both windows' hands as one.
    pub(crate) fn or(self, other: Self) -> Self {
        Self {
            is_holding: self.is_holding || other.is_holding,
            typing: self.typing.or(other.typing),
        }
    }
}

/// The widget of `widgets` that has the keyboard focus in the window `ctx` draws.
fn focused(ctx: &egui::Context, widgets: &Widgets) -> Option<SlotId> {
    let id = ctx.memory(|memory| memory.focused())?;
    let at = ctx.read_response(id)?.rect.center();
    let is_there = |frame: &ve_frame::FrameState| {
        frame.place(ctx).is_some() && frame.drawn_rect().is_some_and(|rect| rect.contains(at))
    };
    let mut over: Vec<_> = widgets.iter().filter(|s| is_there(&s.frame)).collect();
    // one that floats lies over the tiles
    over.sort_by_key(|s| !s.frame.placement.floating);
    over.first().map(|s| s.id)
}

/// The windows of `desk`, the main one first.
pub(crate) fn read(desk: &Desk) -> Vec<Grid> {
    let mut grids = vec![read_window(
        &desk.widgets,
        Some(&desk.tree),
        &desk.shown,
        ViewportSlot::MAIN,
    )];
    if desk.share.is_some() {
        for (n, copy) in &desk.copies {
            let window = ViewportSlot(*n);
            let mut grid = read_window(
                &copy.desk.widgets,
                copy.desk.extra.get(n),
                &copy.desk.shown,
                window,
            );
            grid.sizes.clone_from(&copy.sizes);
            grids.push(grid);
        }
    } else {
        let others = desk
            .widgets
            .viewports()
            .into_iter()
            .filter(|v| !v.is_main());
        grids.extend(
            others.map(|v| read_window(&desk.widgets, desk.extra.get(&v.0), &desk.shown, v)),
        );
    }
    // One that moves is in the last word of two windows for a moment.
    let mut seen = BTreeSet::new();
    for grid in &mut grids {
        let old = std::mem::take(&mut seen);
        let is_new = |slot: SlotId| !old.contains(&slot);
        grid.root = grid.root.take().and_then(|root| root.kept(&is_new));
        grid.alone = grid.alone.filter(|slot| is_new(*slot));
        grid.floating.retain(|slot| is_new(*slot));
        let here = grid.root.iter().flat_map(Node::slots);
        seen = here
            .chain(grid.alone)
            .chain(grid.floating.iter().copied())
            .collect();
        seen.extend(old);
    }
    grids
}

fn read_window(
    widgets: &Widgets,
    tree: Option<&Tree>,
    shown: &Shown,
    window: ViewportSlot,
) -> Grid {
    let alone = widgets.alone_in(window);
    let root = match alone {
        Some(_) => None,
        None => {
            let tree = whole(widgets, tree, shown, window);
            tree.root().and_then(|root| node(&tree.tiles, root))
        }
    };
    Grid {
        window,
        root,
        alone,
        floating: widgets.ids(window, true),
        sizes: sizes(widgets, tree, window),
    }
}

/// `tree` as its window draws it next: with a tile for each widget there, its splits out of its tabs.
fn whole(widgets: &Widgets, tree: Option<&Tree>, shown: &Shown, window: ViewportSlot) -> Tree {
    let mut tree = tree
        .cloned()
        .unwrap_or_else(|| Tree::empty(egui::Id::unique("ve_app::grid::none")));
    tiles::sync(&mut tree, &mut shown.clone(), widgets, window);
    nest::flatten(&mut tree, None);
    tree
}

/// How large the tile of each widget of `window` was drawn last.
pub(crate) fn sizes(
    widgets: &Widgets,
    tree: Option<&Tree>,
    window: ViewportSlot,
) -> BTreeMap<SlotId, Vec2> {
    let outside = widgets.iter().filter(|s| {
        let place = s.frame.placement;
        place.viewport == window && (place.floating || place.alone)
    });
    let mut sizes: BTreeMap<_, _> = outside
        .filter_map(|s| Some((s.id, s.frame.drawn_rect()?.size())))
        .collect();
    let Some(tree) = tree else {
        return sizes;
    };
    for (id, tile) in tree.tiles.iter() {
        let Tile::Container(Container::Tabs(tabs)) = tile else {
            continue;
        };
        let Some(rect) = tree.tiles.rect(*id) else {
            continue;
        };
        for pane in &tabs.children {
            if let Some(slot) = tree.tiles.get_pane(pane) {
                sizes.insert(*slot, rect.size());
            }
        }
    }
    sizes
}

/// The tile `id` with all under it; `None` for an empty one.
fn node(tiles: &Tiles<SlotId>, id: TileId) -> Option<Node> {
    match tiles.get(id)? {
        Tile::Pane(slot) => Some(Node::Tabs {
            tabs: vec![*slot],
            active: Some(*slot),
        }),
        Tile::Container(Container::Tabs(tabs)) => {
            let slots = tabs.children.iter().filter_map(|tab| tiles.get_pane(tab));
            let slots: Vec<_> = slots.copied().collect();
            let active = tabs.active.and_then(|tab| tiles.get_pane(&tab)).copied();
            (!slots.is_empty()).then_some(Node::Tabs {
                tabs: slots,
                active,
            })
        }
        Tile::Container(Container::Linear(linear)) => {
            let parts = linear.children.iter();
            let parts = parts.filter_map(|part| Some((linear.shares[*part], node(tiles, *part)?)));
            let parts: Vec<_> = parts.collect();
            (!parts.is_empty()).then_some(match linear.dir {
                LinearDir::Horizontal => Node::Horizontal(parts),
                LinearDir::Vertical => Node::Vertical(parts),
            })
        }
        // The shell makes none; a saved layout may hold one.
        Tile::Container(Container::Grid(grid)) => {
            let parts = grid.children().filter_map(|part| node(tiles, *part));
            let parts: Vec<_> = parts.map(|part| (1.0, part)).collect();
            (!parts.is_empty()).then_some(Node::Horizontal(parts))
        }
    }
}

/// Where each widget of `grids` goes; of one named twice the first place counts.
pub(crate) fn places(grids: &[Grid]) -> BTreeMap<SlotId, Placement> {
    let mut places = BTreeMap::new();
    for grid in grids {
        let docked = Placement::grid(grid.window);
        let alone = Placement {
            alone: true,
            ..docked
        };
        let floating = Placement {
            floating: true,
            ..docked
        };
        let tiles = grid.root.iter().flat_map(Node::slots);
        let all = tiles
            .map(|slot| (slot, docked))
            .chain(grid.alone.map(|slot| (slot, alone)))
            .chain(grid.floating.iter().map(|slot| (*slot, floating)));
        for (slot, place) in all {
            places.entry(slot).or_insert(place);
        }
    }
    places
}

/// The tiles a window is to have, until the widgets in them are there.
#[derive(Debug)]
pub(crate) struct Wanted {
    root: Node,
    passes: u8,
}

impl Wanted {
    /// The grids of `grids` that have tiles, by window.
    pub(crate) fn of(grids: Vec<Grid>) -> BTreeMap<u32, Self> {
        let wanted = grids.into_iter().filter_map(|grid| {
            let root = grid.root?;
            Some((
                grid.window.0,
                Self {
                    root,
                    passes: PASSES_MAX,
                },
            ))
        });
        wanted.collect()
    }

    /// Gives the window `here` of `desk` these tiles, as far as their widgets are there; it back while some are not.
    pub(crate) fn settle(mut self, desk: &mut Desk, here: ViewportSlot) -> Option<Self> {
        let docked: BTreeSet<SlotId> = desk.widgets.ids(here, false).into_iter().collect();
        let slots = self.root.slots();
        let is_whole = slots.iter().all(|slot| docked.contains(slot));
        if slots.iter().any(|slot| docked.contains(slot))
            && let Some(tree) = body::tree_of(desk, here)
        {
            build(tree, &self.root, &docked);
        }
        self.passes = self.passes.saturating_sub(1);
        (!is_whole && self.passes > 0).then_some(self)
    }
}

/// Makes `tree` the tiles of `root`, of the widgets `docked` alone. Each keeps the id of its pane.
fn build(tree: &mut Tree, root: &Node, docked: &BTreeSet<SlotId>) {
    let Some(root) = root.clone().kept(&|slot| docked.contains(&slot)) else {
        return;
    };
    let old: BTreeMap<SlotId, TileId> = tree
        .tiles
        .iter()
        .filter_map(|(id, tile)| match tile {
            Tile::Pane(slot) => Some((*slot, *id)),
            Tile::Container(_) => None,
        })
        .collect();
    let mut tiles = Tiles::default();
    let mut panes = BTreeMap::new();
    let slots: BTreeSet<SlotId> = root.slots().into_iter().collect();
    // The kept ids first: a new one is a free one then.
    for (slot, id) in old.iter().filter(|(slot, _)| slots.contains(slot)) {
        tiles.insert(*id, Tile::Pane(*slot));
        panes.insert(*slot, *id);
    }
    for slot in slots.iter().filter(|slot| !old.contains_key(slot)) {
        panes.insert(*slot, tiles.insert_pane(*slot));
    }
    let root = add(&mut tiles, &root, &mut panes);
    *tree = match root {
        Some(root) => Tree::new(tree.id(), root, tiles),
        None => Tree::empty(tree.id()),
    };
}

/// Adds `node` over `panes`, each of which is used once.
fn add(
    tiles: &mut Tiles<SlotId>,
    node: &Node,
    panes: &mut BTreeMap<SlotId, TileId>,
) -> Option<TileId> {
    let (dir, parts) = match node {
        Node::Tabs { tabs, active } => {
            let tabs: Vec<(SlotId, TileId)> = tabs
                .iter()
                .filter_map(|slot| Some((*slot, panes.remove(slot)?)))
                .collect();
            let front = tabs.iter().find(|(slot, _)| Some(*slot) == *active);
            let front = front.or(tabs.first()).map(|(_, id)| *id)?;
            let mut made = Tabs::new(tabs.into_iter().map(|(_, id)| id).collect());
            made.set_active(front);
            return Some(tiles.insert_container(made));
        }
        Node::Horizontal(parts) => (LinearDir::Horizontal, parts),
        Node::Vertical(parts) => (LinearDir::Vertical, parts),
    };
    let parts: Vec<(f32, TileId)> = parts
        .iter()
        .filter_map(|(share, part)| Some((*share, add(tiles, part, panes)?)))
        .collect();
    let mut split = Linear::new(dir, parts.iter().map(|(_, id)| *id).collect());
    for (share, id) in parts {
        split.shares.set_share(id, share);
    }
    (!split.children.is_empty()).then(|| tiles.insert_container(split))
}

/// Puts each widget that is here where `places` says; the windows to open for those that went.
pub(crate) fn follow(
    widgets: &mut Widgets,
    places: &mut BTreeMap<SlotId, Placement>,
) -> Vec<ViewportSlot> {
    let here: Vec<SlotId> = widgets.iter().map(|s| s.id).collect();
    let mut opened = Vec::new();
    for id in here {
        let Some(place) = places.remove(&id) else {
            continue;
        };
        if let Applied::Opened(window) = widgets.place(id, place) {
            opened.push(window);
        }
    }
    opened
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Layout;
    use crate::state::Layouts;

    /// A desk of `layout`; its widgets are the slots 0, 1, 2 in the order of the layout.
    fn desk(layout: fn() -> Layout) -> Desk {
        let layouts = Layouts {
            default: Box::new(layout),
            pages: BTreeMap::new(),
            scope: None,
        };
        Desk::new(&crate::state::Page::default(), &layouts)
    }

    fn three() -> Layout {
        Layout::Horizontal(vec![
            (1.0, Layout::View("a")),
            (
                3.0,
                Layout::Tabs(vec![Layout::View("b"), Layout::View("c")]),
            ),
        ])
    }

    fn tabs(slots: &[u64], active: u64) -> Node {
        Node::Tabs {
            tabs: slots.iter().map(|n| SlotId(*n)).collect(),
            active: Some(SlotId(active)),
        }
    }

    fn set(desk: &mut Desk, root: Node) -> Option<Wanted> {
        let grids = vec![Grid {
            root: Some(root),
            ..Grid::default()
        }];
        let wanted = Wanted::of(grids).remove(&0).expect("the main window's");
        wanted.settle(desk, ViewportSlot::MAIN)
    }

    #[test]
    fn a_desk_reads_as_its_layout_says() {
        let desk = desk(three);
        let grids = read(&desk);
        assert_eq!(grids.len(), 1);
        let root = Node::Horizontal(vec![(1.0, tabs(&[0], 0)), (3.0, tabs(&[1, 2], 1))]);
        assert_eq!(grids[0].root, Some(root));
    }

    #[test]
    fn what_is_set_reads_back_and_each_pane_keeps_its_id() {
        let mut desk = desk(three);
        let ids = |desk: &Desk| [0, 1, 2].map(|n| desk.tree.tiles.find_pane(&SlotId(n)));
        let before = ids(&desk);
        let root = Node::Vertical(vec![(0.25, tabs(&[2], 2)), (0.75, tabs(&[1, 0], 0))]);
        assert!(set(&mut desk, root.clone()).is_none(), "all are there");
        assert_eq!(read(&desk)[0].root, Some(root));
        assert_eq!(ids(&desk), before);
    }

    #[test]
    fn a_widget_left_out_becomes_a_tab_and_one_unknown_is_waited_for() {
        let mut desk = desk(three);
        let root = Node::Horizontal(vec![(1.0, tabs(&[0, 0], 0)), (1.0, tabs(&[1, 9], 9))]);
        let waits = set(&mut desk, root);
        assert!(waits.is_some(), "9 may still come");
        let mut found = read(&desk)[0]
            .root
            .as_ref()
            .map(Node::slots)
            .expect("tiles");
        found.sort();
        assert_eq!(found, [0, 1, 2].map(SlotId), "each once");
    }

    #[test]
    fn a_wait_ends() {
        let mut desk = desk(three);
        let mut wanted = Some(Wanted {
            root: tabs(&[9], 9),
            passes: PASSES_MAX,
        });
        let before = read(&desk);
        for _ in 0..PASSES_MAX {
            wanted = wanted.and_then(|wanted| wanted.settle(&mut desk, ViewportSlot::MAIN));
        }
        assert!(wanted.is_none());
        assert_eq!(read(&desk), before, "none of it came: the tiles stay");
    }

    #[test]
    fn the_first_place_of_a_widget_counts() {
        let grids = [
            Grid {
                root: Some(tabs(&[1, 2], 1)),
                ..Grid::default()
            },
            Grid {
                window: ViewportSlot(1),
                alone: Some(SlotId(2)),
                ..Grid::default()
            },
        ];
        let places = places(&grids);
        assert_eq!(places.len(), 2);
        assert_eq!(places[&SlotId(2)], Placement::default());
    }
}
