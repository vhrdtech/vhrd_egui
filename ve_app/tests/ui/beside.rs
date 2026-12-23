//! A widget opened beside the open tiles (WID-22): a tile of its own at the side asked for, over the share asked for,
//! while the tabs there stay as they were; no second tile for one that is open.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::prelude::*;
use ve_app::{Layout, Side};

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
fn tabbed() -> Harness<'static, Shell> {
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
