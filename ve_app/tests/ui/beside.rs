//! A widget opened beside the open tiles (WID-22): a tile of its own at the side asked for, over the share asked for,
//! while the tabs there stay as they were; no second tile for one that is open. One opened at another one's tile
//! (WID-23) shares that tile's room alone. One that asks before it closes stays until the app closes it (WID-25).

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::prelude::*;
use ve_app::{At, Layout, Side};

/// Fills its tile.
#[derive(Serialize, Deserialize)]
struct Plot;

#[typetag::serde]
impl Widget for Plot {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Plot"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: Id) {
        fill(ui, "plot body");
    }
}

/// Fills its tile, two of them in the layout of the tests.
#[derive(Serialize, Deserialize)]
struct Lanes(String);

#[typetag::serde]
impl Widget for Lanes {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Lanes"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: Id) {
        fill(ui, &self.0);
    }
}

/// Takes all the room of `ui`, found by `label`.
fn fill(ui: &mut Ui, label: &str) {
    let body = ui.allocate_response(ui.available_size(), egui::Sense::hover());
    body.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, label));
}

fn lanes(name: &str) -> Layout {
    Layout::Widget(Box::new(Lanes(name.to_owned())))
}

fn harness(layout: fn() -> Layout) -> Harness<'static, Shell> {
    crate::harness(
        crate::fixed(ShellOptions::new("Beside", ve_basics::build_info!())).default_layout(layout),
    )
}

/// Two tabs, the first one open.
pub(crate) fn tabbed() -> Harness<'static, Shell> {
    harness(|| Layout::Tabs(vec![lanes("first body"), lanes("second body")]))
}

fn open(h: &mut Harness<'_, Shell>, side: Side) {
    h.state_mut().open_widget_beside(Box::new(Plot), side, 0.25);
    h.run();
}

fn shown(h: &Harness<'_, Shell>, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

#[test]
fn the_open_tab_stays_open_beside_the_new_tile() {
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        let mut h = tabbed();
        let before = h.get_by_label("first body").rect();
        open(&mut h, side);
        let (lanes, plot) = (
            h.get_by_label("first body").rect(),
            h.get_by_label("plot body").rect(),
        );
        assert!(!shown(&h, "second body"), "{side:?}: still behind its tab");
        let across = matches!(side, Side::Left | Side::Right);
        let apart = match side {
            Side::Left => lanes.left() - plot.right(),
            Side::Right => plot.left() - lanes.right(),
            Side::Top => lanes.top() - plot.bottom(),
            Side::Bottom => plot.top() - lanes.bottom(),
        };
        assert!(apart >= 0.0, "{side:?}: lanes {lanes}, plot {plot}");
        let [plot, lanes, before] =
            [plot, lanes, before].map(|r| if across { r.width() } else { r.height() });
        // What the second tile adds besides its body: the gap, or a tab bar.
        let chrome = before - plot - lanes;
        let share = (plot + chrome) / (before + chrome);
        assert!((share - 0.25).abs() < 0.02, "{side:?}: {share}");
    }
}

#[test]
fn a_split_stays_beside_the_new_tile() {
    let mut h = harness(|| {
        Layout::Horizontal(vec![
            (1.0, lanes("first body")),
            (3.0, lanes("second body")),
        ])
    });
    open(&mut h, Side::Right);
    let [first, second, plot] =
        ["first body", "second body", "plot body"].map(|label| h.get_by_label(label).rect());
    assert!(first.right() < second.left() && second.right() < plot.left());
    let ratio = second.width() / first.width();
    // The gaps between the tiles are no part of the shares.
    assert!((ratio - 3.0).abs() < 0.3, "its own shares: {ratio}");
}

#[test]
fn the_open_tiles_get_the_room_back_when_it_closes() {
    let mut h = tabbed();
    let before = h.get_by_label("first body").rect();
    open(&mut h, Side::Right);
    assert!(h.get_by_label("first body").rect().width() < before.width());
    h.state_mut().retain(|w, _| w.base_title() != "Plot");
    h.run();
    assert!(!shown(&h, "plot body"), "closed");
    assert_eq!(h.get_by_label("first body").rect(), before);
}

#[test]
fn an_open_widget_comes_forward_without_a_second_tile() {
    let mut h = harness(|| Layout::Tabs(vec![lanes("first body"), Layout::Widget(Box::new(Plot))]));
    assert!(!shown(&h, "plot body"), "behind its tab");
    open(&mut h, Side::Right);
    assert!(
        shown(&h, "plot body") && !shown(&h, "first body"),
        "its tab"
    );
    assert_eq!(h.state().widgets().count(), 2, "no second one");
}

#[test]
fn it_opens_alone_on_an_empty_page() {
    let mut h = harness(|| Layout::Tabs(Vec::new()));
    open(&mut h, Side::Right);
    assert!(shown(&h, "plot body"));
}

/// Opens a plot at the tile that shows `name`.
fn open_at(h: &mut Harness<'_, Shell>, name: &str, at: At) -> bool {
    let has = |w: &dyn Widget| serde_json::to_string(w).is_ok_and(|text| text.contains(name));
    let opened = h
        .state_mut()
        .open_widget_at(Box::new(Plot), has, at)
        .is_ok();
    h.run();
    opened
}

fn split_in_two() -> Harness<'static, Shell> {
    harness(|| {
        Layout::Horizontal(vec![
            (1.0, lanes("first body")),
            (1.0, lanes("second body")),
        ])
    })
}

#[test]
fn at_a_tile_only_that_tile_gives_room() {
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        let mut h = split_in_two();
        let before = ["first body", "second body"].map(|label| h.get_by_label(label).rect());
        assert!(open_at(&mut h, "second body", At::Side(side, 0.5)));
        let [first, second, plot] =
            ["first body", "second body", "plot body"].map(|label| h.get_by_label(label).rect());
        assert_eq!(first, before[0], "{side:?}: the other tile stays");
        let is_there = match side {
            Side::Left => plot.right() <= second.left(),
            Side::Right => second.right() <= plot.left(),
            Side::Top => plot.bottom() <= second.top(),
            Side::Bottom => second.bottom() <= plot.top(),
        };
        assert!(is_there, "{side:?}: {second}, plot {plot}");
        assert!(before[1].contains_rect(plot), "{side:?}: in its room");
    }
}

#[test]
fn at_a_tile_a_tab_covers_that_tile_alone() {
    let mut h = split_in_two();
    assert!(open_at(&mut h, "second body", At::Tab));
    assert!(shown(&h, "plot body") && shown(&h, "first body"));
    assert!(!shown(&h, "second body"), "behind the new tab");
    assert!(open_at(&mut h, "first body", At::Side(Side::Bottom, 0.5)));
    assert_eq!(
        h.query_all_by_label("plot body").count(),
        2,
        "a second one of its type"
    );
}

#[test]
fn without_the_tile_the_widget_comes_back() {
    let mut h = split_in_two();
    assert!(!open_at(&mut h, "third body", At::Tab));
    assert_eq!(h.state().widgets().count(), 2, "nothing opened");
}

/// Takes its closing over, to ask first.
#[derive(Serialize, Deserialize)]
struct Asker;

#[typetag::serde]
impl Widget for Asker {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Asker"
    }

    fn close_asked(&mut self, _ctx: &egui::Context) -> bool {
        true
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: Id) {
        fill(ui, "asker body");
    }
}

/// Presses the close button in the tab titled `title`.
fn close_tab(h: &mut Harness<'_, Shell>, title: &str) {
    let tab = h.get_by_label(title).rect();
    h.hover_at(tab.center());
    h.run();
    let mut buttons = h.query_all_by_label("Close").map(|n| n.rect().center());
    let close = buttons.find(|p| tab.contains(*p));
    drop(buttons);
    let close = close.expect("the tab's close button");
    // one frame: a longer press is no click
    h.drag_at(close);
    h.step();
    h.drop_at(close);
    h.run();
}

#[test]
fn a_tab_that_asks_first_stays_in_front_until_the_app_closes_it() {
    let mut h = harness(|| {
        Layout::Tabs(vec![
            Layout::Widget(Box::new(Plot)),
            Layout::Widget(Box::new(Asker)),
        ])
    });
    assert!(shown(&h, "plot body"));
    close_tab(&mut h, "Asker");
    assert!(shown(&h, "asker body"), "in front, to ask");
    close_tab(&mut h, "Plot");
    assert_eq!(h.state().widgets().count(), 1, "one that does not ask goes");
    h.state_mut().retain(|w, _| w.base_title() != "Asker");
    h.run();
    assert_eq!(h.state().widgets().count(), 0);
}
