//! The calls page (BAS-17) on a runtime the test steps: the reading arrives, a refused command and a refused read
//! show why, Retry reads again, a command's answer reads the new temperature at once.

use std::time::Duration;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_basics::calls::im_promise::{Manual, Runtime, Settings, Wake};
use ve_demo::pages::Page as _;
use ve_demo::pages::calls::Page;

fn page() -> (Harness<'static, Page>, Manual) {
    let (runtime, manual) = Runtime::manual(Wake::None, Settings::default());
    let h = Harness::builder()
        .with_size(vec2(900.0, 600.0))
        .build_ui_state(
            |ui, page: &mut Page| page.ui(ui),
            Page::new(runtime, Duration::ZERO),
        );
    (h, manual)
}

/// A frame at `seconds` of egui time, the clock of the reading's timer.
fn frame_at(h: &mut Harness<'_, Page>, seconds: f64) {
    h.input_mut().time = Some(seconds);
    h.step();
}

/// Runs the calls started so far, then the frames that take their answers.
fn answer(h: &mut Harness<'_, Page>, manual: &Manual) {
    manual.settle();
    h.run_steps(2);
}

#[test]
fn a_refused_read_shows_why_and_retry_reads_again() {
    let _language = crate::LANGUAGE.lock();
    let (mut h, manual) = page();
    frame_at(&mut h, 0.0);
    answer(&mut h, &manual);
    h.get_by_label("23.4 °C");
    h.get_by_label("Refuse every call").click();
    frame_at(&mut h, 0.1);
    h.get_by_label("Warm by 0.5 °C").click();
    frame_at(&mut h, 0.2);
    answer(&mut h, &manual);
    h.get_by_label("Warming failed: the device refused the call. Send it again with the button.");
    // the command's answer started a read at once, refused too
    answer(&mut h, &manual);
    h.get_by_label("Reading the temperature failed: the device refused the call");
    h.get_by_label("Refuse every call").click();
    frame_at(&mut h, 0.3);
    h.get_by_label("Retry").click();
    frame_at(&mut h, 0.4);
    answer(&mut h, &manual);
    h.get_by_label("23.4 °C");
    assert!(h.query_by_label("Retry").is_none(), "the read answered");
}

#[test]
fn a_command_answer_reads_the_new_temperature_at_once() {
    let _language = crate::LANGUAGE.lock();
    let (mut h, manual) = page();
    h.step();
    answer(&mut h, &manual);
    h.get_by_label("23.4 °C");
    h.get_by_label("Warm by 0.5 °C").click();
    h.step();
    answer(&mut h, &manual);
    answer(&mut h, &manual);
    h.get_by_label("23.9 °C");
}
