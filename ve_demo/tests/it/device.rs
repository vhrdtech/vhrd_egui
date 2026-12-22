//! The device panel page (DEV-1): the made-up card's switch from asked to answered.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use ve_demo::pages::{Page as _, device};

/// Seconds a frame of the harness lasts.
const STEP_S: f32 = 0.1;

#[test]
fn the_card_answers_and_refuses_the_third_request() {
    let mut page = device::Page::default();
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 800.0))
        .with_step_dt(STEP_S)
        .build_ui(move |ui| page.ui(ui));
    ve_theme::setup(&h.ctx);
    h.run_steps(2);
    h.get_by_label("On").click();
    h.run_steps(3);
    h.get_by_label("switching on");
    h.run_steps(15);
    assert!(h.query_by_label("switching on").is_none());

    for refused in [false, true] {
        h.get_by_label("Phantom power").click();
        h.run_steps(20);
        let said = h.query_by_label("Refused: the card is busy, ask again");
        assert_eq!(said.is_some(), refused);
    }
}
