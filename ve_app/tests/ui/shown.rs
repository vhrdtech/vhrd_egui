//! The open tab leaves its group (WID-29): the one shown before it comes to the front, not the first one. Windows that
//! run by themselves are in `windows.rs`.

use std::cell::RefCell;
use std::rc::Rc;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::Value;
use ve_app::ve_shell::MemoryStorage;
use ve_app::{Layout, Shell};

use crate::views::{Board, Host, harness_with, lowest_menu, options};
use crate::windows::pad;

/// What each view draws, by its tab's title.
const BODIES: [(&str, &str); 3] = [
    ("Alpha", "Alpha body"),
    ("Beta", "Beta body"),
    ("Gamma", "Gamma count 0"),
];

/// Alpha, Beta and Gamma as tabs of one tile, or what `store` holds.
fn tabs(store: Option<MemoryStorage>) -> Harness<'static, Host> {
    let keys = ["alpha", "beta", "gamma"];
    let layout = move || Layout::Tabs(keys.map(Layout::View).into());
    harness_with(options().default_layout(layout), Board::default(), store)
}

/// Clicks the tab `title`.
fn show<S>(h: &mut Harness<'_, S>, title: &str) {
    h.get_by_label(title).click();
    h.run();
}

/// The titles of the views drawn.
fn drawn(h: &Harness<'_, Host>) -> Vec<&'static str> {
    let bodies = BODIES.iter();
    let drawn = bodies.filter(|(_, body)| h.query_by_label(body).is_some());
    drawn.map(|(title, _)| *title).collect()
}

fn save(h: &mut Harness<'_, Host>) -> MemoryStorage {
    let mut store = MemoryStorage::new();
    let shell = h.state_mut().shell.as_mut().expect("built");
    shell.save(&mut store);
    store
}

fn arrangement(h: &Harness<'_, Host>) -> Value {
    h.state().shell().arrangement().expect("serializes")
}

#[test]
fn a_closed_tab_shows_the_one_before_it() {
    let mut h = tabs(None);
    show(&mut h, "Beta");
    show(&mut h, "Gamma");
    lowest_menu(&mut h, "Close");
    assert_eq!(drawn(&h), ["Beta"]);
    lowest_menu(&mut h, "Close");
    assert_eq!(drawn(&h), ["Alpha"]);
}

#[test]
fn a_tab_in_a_split_does_the_same() {
    let layout = || {
        let tabs = ["alpha", "beta", "gamma"].map(|name| Layout::Widget(pad(name)));
        Layout::Horizontal(vec![
            (1.0, Layout::Widget(pad("beside"))),
            (1.0, Layout::Tabs(tabs.into())),
        ])
    };
    let mut h = crate::harness(crate::options().default_layout(layout));
    show(&mut h, "beta");
    show(&mut h, "gamma");
    h.state_mut()
        .retain(|w, _| w.widget_text().text() != "gamma");
    h.run();
    assert_shown(&h, "beta", "alpha");
    h.get_by_label("beside body");
}

/// The pad `front` is drawn, `behind` is not.
fn assert_shown(h: &Harness<'_, Shell>, front: &str, behind: &str) {
    h.get_by_label(&format!("{front} body"));
    assert!(h.query_by_label(&format!("{behind} body")).is_none());
}

#[test]
fn a_tab_that_pops_out_shows_the_one_before_it() {
    let mut h = tabs(None);
    show(&mut h, "Beta");
    show(&mut h, "Gamma");
    lowest_menu(&mut h, "Pop out as a window");
    assert_eq!(drawn(&h), ["Beta", "Gamma"], "Gamma floats");
}

#[test]
fn a_tab_sent_away_shows_the_one_before_it() {
    let sent = Rc::new(RefCell::new(Vec::new()));
    // Long names: in the middle of a tab with one letter is its close button.
    let names = ["first", "second", "third"];
    let layout = move || Layout::Tabs(names.map(|n| Layout::Widget(pad(n))).into());
    let options = crate::options()
        .remote(crate::Wire(Rc::clone(&sent)))
        .default_layout(layout);
    let mut h = crate::harness(options);
    show(&mut h, "second");
    show(&mut h, "third");
    crate::pick(&mut h, &["Send to another machine ⏵", "bench PC"]);
    h.run();
    assert_eq!(sent.borrow().len(), 1);
    assert_shown(&h, "second", "first");
}

#[test]
fn a_tab_dragged_to_a_tile_of_its_own_shows_the_one_before_it() {
    let mut h = tabs(None);
    show(&mut h, "Beta");
    show(&mut h, "Gamma");
    let from = h.get_by_label("Gamma").rect().center();
    let to = egui::pos2(550.0, 520.0);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    for at in [from + vec2(20.0, 20.0), to] {
        h.hover_at(at);
        h.run();
    }
    h.drop_at(to);
    h.run();
    assert_eq!(drawn(&h), ["Beta", "Gamma"]);
}

#[test]
fn the_order_lasts_through_a_restart() {
    let mut h = tabs(None);
    show(&mut h, "Beta");
    show(&mut h, "Gamma");
    let store = save(&mut h);
    let mut h = tabs(Some(store));
    assert_eq!(drawn(&h), ["Gamma"]);
    lowest_menu(&mut h, "Close");
    assert_eq!(drawn(&h), ["Beta"]);
}

/// A layout saved before there was an order opens as it was; one with nonsense in it too.
#[test]
fn a_layout_without_a_readable_order_opens_and_shows_the_neighbour() {
    let mut made = tabs(None);
    show(&mut made, "Alpha");
    show(&mut made, "Gamma");
    show(&mut made, "Beta");
    let whole = arrangement(&made);
    assert!(whole["desks"][""][""]["shown"].is_array(), "it is saved");
    for order in [None, Some(serde_json::json!([99, "x", null]))] {
        let mut old = whole.clone();
        let desk = old["desks"][""][""].as_object_mut().expect("a desk");
        desk.remove("shown");
        desk.extend(order.map(|order| ("shown".to_owned(), order)));
        let mut h = tabs(None);
        let shell = h.state_mut().shell.as_mut().expect("built");
        shell.arrange(old).expect("taken");
        h.run();
        assert_eq!(drawn(&h), ["Beta"], "as it was");
        show(&mut h, "Beta");
        lowest_menu(&mut h, "Close");
        assert_eq!(drawn(&h), ["Gamma"], "the one at the right");
    }
}
