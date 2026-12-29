//! A view's empty state (THM-47): an action on comes back when clicked; one off stays visible, disabled, with
//! its reason under it.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::{EmptyAction, EmptyState};

fn empty(ui: &mut egui::Ui, clicked: &mut Option<String>) {
    let out = EmptyState::new("Nothing here yet")
        .text("Rows show here once a source is added.")
        .action(EmptyAction::new(
            "add",
            "Add a source",
            "Pick a source to add",
        ))
        .action(
            EmptyAction::new("demo", "Try the demo", "Open a recorded example")
                .disabled_because("No demo in this build"),
        )
        .show(ui);
    if out.clicked.is_some() {
        *clicked = out.clicked;
    }
}

fn harness() -> Harness<'static, Option<String>> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(600.0, 400.0))
        .build_ui_state(empty, None);
    h.run_steps(2);
    h
}

#[test]
fn an_action_on_comes_back_when_clicked() {
    let mut h = harness();
    h.get_by_label("Nothing here yet");
    h.get_by_label("Rows show here once a source is added.");
    h.get_by_label("Add a source").click();
    h.run();
    assert_eq!(h.state().as_deref(), Some("add"));
}

#[test]
fn an_action_off_is_disabled_and_says_why() {
    let mut h = harness();
    let demo = h.get_by_label("Try the demo");
    assert!(demo.accesskit_node().is_disabled(), "the demo is off");
    h.get_by_label("No demo in this build");
    h.get_by_label("Try the demo").click();
    h.run();
    assert_eq!(*h.state(), None, "a click on an action off does nothing");
}
