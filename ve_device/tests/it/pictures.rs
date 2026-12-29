//! The parts as pictures, in both themes.

use egui::{Theme, Ui, Vec2};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_device::gallery;
use ve_theme::Tokens;

fn picture(name: &str, size: Vec2, add: fn(&mut Ui)) {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = Harness::builder()
            .with_context_setup(ve_theme::setup)
            .with_size(size)
            .with_theme(theme)
            .build_ui(move |ui| {
                let ground = Tokens::of(ui.ctx(), theme).colors.surface;
                let rect = ui.ctx().viewport_rect();
                ui.painter().rect_filled(rect, 0.0, ground);
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add);
            });
        // No animation time is reduced motion: a light at work stands still, the same on every run.
        h.ctx.all_styles_mut(|style| style.animation_time = 0.0);
        h.run_steps(4);
        h.snapshot_options(
            format!("{name}_{suffix}"),
            &SnapshotOptions::new().max_failed_pixels(20),
        );
        results.extend(h.take_snapshot_results());
    }
}

#[test]
fn a_card_in_every_state_of_its_connection() {
    picture("cards", gallery::CARDS_SIZE, gallery::cards);
}

#[test]
fn a_whole_panel() {
    picture("power", gallery::POWER_SIZE, gallery::power);
}

#[test]
fn a_meter_whose_current_flows_back() {
    picture("meter", gallery::METER_SIZE, gallery::meter);
}

#[test]
fn a_device_in_lines() {
    picture("lines", gallery::LINES_SIZE, gallery::lines);
}

#[test]
fn a_device_as_a_strip() {
    picture("strips", gallery::STRIPS_SIZE, gallery::strips);
}

#[test]
fn every_control_in_every_state() {
    picture("states", gallery::STATES_SIZE, gallery::states);
}

#[test]
fn a_board_and_its_plug() {
    picture("board", gallery::BOARD_SIZE, gallery::board);
}
