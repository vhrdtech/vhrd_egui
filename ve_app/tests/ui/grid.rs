//! The tiles of a desk read and set whole (WID-27): every widget stays the one it was, and keeps the keyboard focus. Other
//! OS windows that run by themselves are in `windows.rs`.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::prelude::*;
use ve_app::{At, Grid, Layout, Node, Side};
use ve_frame::{SlotId, ViewportSlot};

/// A line of text to type in; its text field has no id of its own.
#[derive(Serialize, Deserialize)]
struct Note {
    name: String,
    text: String,
}

#[typetag::serde(name = "GridNote")]
impl Widget for Note {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Note"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: Id) {
        let field = ui.text_edit_singleline(&mut self.text);
        let label = format!("{} field", self.name);
        field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, &label));
    }
}

fn note(name: &str) -> Layout {
    Layout::Widget(Box::new(Note {
        name: name.to_owned(),
        text: String::new(),
    }))
}

/// The notes `a`, slot 0, and `b`, slot 1, side by side.
fn harness() -> Harness<'static, Shell> {
    let options = crate::fixed(ShellOptions::new("Grid", ve_basics::build_info!()));
    crate::harness(
        options.default_layout(|| Layout::Horizontal(vec![(1.0, note("a")), (1.0, note("b"))])),
    )
}

fn tile(slots: &[u64]) -> Node {
    Node::Tabs {
        tabs: slots.iter().map(|n| SlotId(*n)).collect(),
        active: slots.first().map(|n| SlotId(*n)),
    }
}

fn set(h: &mut Harness<'_, Shell>, grids: Vec<Grid>) {
    assert_eq!(h.state_mut().set_grids("", "", grids), Ok(()));
    h.run();
}

fn main_window(root: Node) -> Grid {
    Grid {
        root: Some(root),
        ..Grid::default()
    }
}

fn field(h: &Harness<'_, Shell>, name: &str) -> egui::Rect {
    h.get_by_label(&format!("{name} field")).rect()
}

fn text_of(h: &Harness<'_, Shell>, name: &str) -> String {
    let texts = h.state().widgets().filter_map(|w| {
        let json = serde_json::to_value(w).ok()?;
        (json["name"] == name).then(|| json["text"].as_str().unwrap_or_default().to_owned())
    });
    texts.last().expect("open")
}

#[test]
fn one_change_moves_and_resizes_and_the_sizes_are_told() {
    let mut h = harness();
    assert!(field(&h, "a").right() < field(&h, "b").left());
    let root = Node::Vertical(vec![(1.0, tile(&[1])), (3.0, tile(&[0]))]);
    set(&mut h, vec![main_window(root.clone())]);
    assert!(field(&h, "b").bottom() < field(&h, "a").top());
    let grids = h.state().grids("", "");
    assert_eq!(grids.len(), 1);
    assert_eq!(grids[0].root, Some(root));
    let [a, b] = [0, 1].map(|n| grids[0].sizes[&SlotId(n)]);
    assert_eq!(a.x, b.x);
    assert!((a.y / b.y - 3.0).abs() < 0.05, "a {a}, b {b}");
}

#[test]
fn the_focus_stays_in_a_tile_that_moves() {
    let mut h = harness();
    let at = field(&h, "b").center();
    crate::pclick(&mut h, at);
    h.event(egui::Event::Text("one".to_owned()));
    h.step();
    assert_eq!(h.state().hands("", "").typing, Some(SlotId(1)));
    // another tile moves away first, then its own does
    set(
        &mut h,
        vec![main_window(Node::Vertical(vec![
            (1.0, tile(&[1])),
            (1.0, tile(&[0])),
        ]))],
    );
    set(&mut h, vec![main_window(tile(&[1, 0]))]);
    h.event(egui::Event::Text(" two".to_owned()));
    h.run();
    assert_eq!(text_of(&h, "b"), "one two");
    assert_eq!(text_of(&h, "a"), "");
}

#[test]
fn the_hands_tell_of_a_pressed_pointer() {
    let mut h = harness();
    assert_eq!(h.state().hands("", ""), ve_app::Hands::default());
    h.drag_at(field(&h, "a").center());
    h.step();
    assert!(h.state().hands("", "").is_holding);
    h.drop_at(field(&h, "a").center());
    h.run();
    assert!(!h.state().hands("", "").is_holding);
}

/// Here all windows are drawn in the main one's frame.
#[test]
fn a_widget_gets_a_window_of_its_own_and_comes_back() {
    let mut h = harness();
    let before = h.state().grids("", "");
    let out = Grid {
        window: ViewportSlot(1),
        alone: Some(SlotId(1)),
        ..Grid::default()
    };
    set(&mut h, vec![main_window(tile(&[0])), out]);
    let grids = h.state().grids("", "");
    assert_eq!(grids.len(), 2);
    assert_eq!(grids[1].alone, Some(SlotId(1)));
    set(&mut h, before.clone());
    let after = h.state().grids("", "");
    assert_eq!(after.len(), 1, "its window closed");
    assert_eq!(after[0].root, before[0].root);
}

#[test]
fn a_widget_opens_by_the_tile_of_a_key_behind_another_desk() {
    let mut h = harness();
    let named = |name: &str| {
        let Layout::Widget(widget) = note(name) else {
            unreachable!("a note is a widget")
        };
        widget
    };
    let key = h.state().tile("", "", SlotId(1)).expect("shown");
    h.state_mut().show_owner("other");
    h.run();
    let at = At::Side(Side::Bottom, 0.25);
    assert!(h.state_mut().open_widget_by(named("c"), key, at).is_ok());
    h.run();
    let root = h.state().grids("", "")[0].root.clone();
    let below = Node::Vertical(vec![(0.75, tile(&[1])), (0.25, tile(&[2]))]);
    assert_eq!(
        root,
        Some(Node::Horizontal(vec![(1.0, tile(&[0])), (1.0, below)]))
    );

    h.state_mut().close_owner("");
    let refused = h.state_mut().open_widget_by(named("d"), key, At::Tab);
    assert!(refused.is_err(), "its desk is gone");
}
