//! Splits sit directly in splits, tab bars hold widgets only (WID-18): after a drop, for a saved layout that has a
//! split in a tab bar, and for two arrangements beside each other.

use egui::{Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::Value;
use ve_app::Layout;
use ve_app::ve_shell::MemoryStorage;

use crate::views::{Board, Host, harness_with, options};

/// The arrangement of `h`'s shell.
fn arrangement(h: &Harness<'_, Host>) -> Value {
    h.state().shell().arrangement().expect("serializes")
}

/// The tile tree of the one page of `arrangement`.
fn tree(arrangement: &mut Value) -> &mut Value {
    &mut arrangement["desks"][""][""]["tree"]
}

/// How many containers of `arrangement` sit in a tab bar.
fn nested(mut arrangement: Value) -> usize {
    let tiles = tree(&mut arrangement)["tiles"]["tiles"].take();
    let tiles = tiles.as_object().expect("tiles");
    tiles
        .values()
        .filter_map(|tile| tile["Container"]["Tabs"]["children"].as_array())
        .flatten()
        .filter(|child| !tiles[&child.to_string()]["Container"].is_null())
        .count()
}

/// The default layout with its root split wrapped in a tab bar, as older versions saved it.
fn wrapped() -> Value {
    let mut all = arrangement(&harness_with(options(), Board::default(), None));
    let tree = tree(&mut all);
    let root = tree["root"].clone();
    let tab = tree["tiles"]["next_tile_id"].as_u64().expect("an id");
    tree["tiles"]["next_tile_id"] = (tab + 1).into();
    tree["tiles"]["tiles"][tab.to_string()] =
        serde_json::json!({ "Container": { "Tabs": { "children": [root], "active": root } } });
    tree["root"] = tab.into();
    assert_eq!(nested(all.clone()), 1, "a split in a tab bar");
    all
}

fn centre(h: &Harness<'_, Host>, label: &str) -> Pos2 {
    h.get_by_label(label).rect().center()
}

/// Alpha and Beta side by side over Gamma, no bar titled after a split.
fn assert_default_layout(h: &Harness<'_, Host>) {
    let (alpha, beta, gamma) = (
        centre(h, "Alpha body"),
        centre(h, "Beta body"),
        centre(h, "Gamma count 0"),
    );
    assert!(beta.x > alpha.x, "Beta right of Alpha");
    assert!(gamma.y > alpha.y, "Gamma under both");
    assert!(h.query_by_label("Vertical").is_none(), "no bar for a split");
    assert_eq!(nested(arrangement(h)), 0, "tab bars hold widgets only");
}

#[test]
fn a_tab_dropped_on_a_half_splits_the_tile_not_its_tab() {
    let tabs = || {
        Layout::Tabs(vec![
            Layout::View("alpha"),
            Layout::View("beta"),
            Layout::View("gamma"),
        ])
    };
    let mut h = harness_with(options().default_layout(tabs), Board::default(), None);
    let from = centre(&h, "Beta");
    let body = centre(&h, "Alpha body");
    let to = egui::pos2(550.0, 520.0);
    assert!(to.y > body.y, "the lower half of the tile");
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    for at in [from + vec2(20.0, 20.0), to] {
        h.hover_at(at);
        h.run();
    }
    h.drop_at(to);
    h.step();
    assert_eq!(nested(arrangement(&h)), 0, "in the frame of the drop");
    h.run();
    let (alpha, beta) = (centre(&h, "Alpha body"), centre(&h, "Beta body"));
    assert!(beta.y > alpha.y + 100.0, "Beta in a tile under Alpha");
    assert!(centre(&h, "Gamma").y < alpha.y, "Gamma a tab beside Alpha");
    assert!(h.query_by_label("Vertical").is_none(), "no bar for a split");
}

#[test]
fn a_saved_split_in_a_tab_bar_is_repaired_on_load() {
    let mut old = harness_with(options(), Board::default(), None);
    let shell = old.state_mut().shell.as_mut().expect("built");
    shell.arrange(wrapped()).expect("taken");
    let mut store = MemoryStorage::new();
    shell.save(&mut store);
    assert_eq!(nested(arrangement(&old)), 1, "saved with the shape");

    let h = harness_with(options(), Board::default(), Some(store));
    assert_default_layout(&h);
}

#[test]
fn an_arrangement_beside_an_open_tab_puts_no_split_in_a_tab_bar() {
    let split = arrangement(&harness_with(options(), Board::default(), None));
    let one = options().default_layout(|| Layout::Tabs(vec![Layout::View("alpha")]));
    let mut h = harness_with(one, Board::default(), None);
    let shell = h.state_mut().shell.as_mut().expect("built");
    shell.arrange_beside("", split).expect("taken");
    h.run();
    assert_eq!(nested(arrangement(&h)), 0, "tab bars hold widgets only");
    assert_eq!(h.state().shell().widgets().count(), 3, "none closed");
    let (beta, gamma) = (centre(&h, "Beta body"), centre(&h, "Gamma count 0"));
    assert!(gamma.y > beta.y, "the added split as it was");
}
