//! The bug report on its demo page: the picture the page draws, and the saved file read back.

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use ve_demo::pages::Page as _;
use ve_demo::pages::report::Page;

fn page() -> Harness<'static, Page> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(900.0, 1400.0))
        .build_ui_state(|ui, page: &mut Page| page.ui(ui), Page::default());
    h.run_steps(6);
    h
}

fn click(h: &mut Harness<'static, Page>, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(6);
}

#[test]
fn a_saved_report_opens_as_one_from_outside() {
    let _language = crate::LANGUAGE.lock();
    let mut h = page();
    h.get_by_label("Picture, 960 × 300 pixels");
    click(&mut h, Role::CheckBox, "Context");
    click(&mut h, Role::Button, "Save as a file…");
    h.get_by_label_contains("An app saves");
    click(&mut h, Role::RadioButton, "From outside");
    h.get_by_label_contains("everything here was written by the sender");
    h.get_by_label("Picture, 960 × 300 pixels");
    assert!(h.query_by_label("Context").is_none(), "it was switched off");
}
