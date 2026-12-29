//! The device panel page (DEV-2): its first column can be tried.

use egui::accesskit::{Role, Toggled};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ve_demo::pages::{Page as _, device};

/// Whether the first switch on the page is on, as a screen reader hears it.
fn first_switch(h: &Harness<'_>) -> Option<Toggled> {
    let mut switches = h.get_all_by_role(Role::Switch);
    switches
        .next()
        .and_then(|switch| switch.accesskit_node().toggled())
}

#[test]
fn a_click_on_the_first_switch_turns_it() {
    let mut page = device::Page;
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(1300.0, 560.0))
        .build_ui(move |ui| page.ui(ui));
    h.run_steps(3);
    let before = first_switch(&h);
    h.get_all_by_role(Role::Switch)
        .next()
        .expect("the page has switches")
        .click();
    h.run_steps(3);
    let after = first_switch(&h);
    assert!(before.is_some() && after.is_some());
    assert_ne!(before, after);
}
