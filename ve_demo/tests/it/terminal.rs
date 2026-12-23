//! The terminal driven as a person would, on its demo page: a click gives it the keyboard, keys come out as bytes;
//! and its look as snapshots in both themes.

use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_demo::pages::terminal::Page;

fn page_on(theme: egui::Theme) -> Harness<'static, Page> {
    let mut h = Harness::builder()
        .with_size(vec2(760.0, 260.0))
        .with_theme(theme)
        .build_ui_state(
            |ui, page: &mut Page| {
                ve_theme::setup(ui.ctx());
                page.ui(ui);
            },
            Page::default(),
        );
    h.run_steps(10);
    h
}

#[test]
fn snapshots_in_both_themes() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        let mut h = page_on(theme);
        h.snapshot_options(
            format!("terminal_{name}"),
            &SnapshotOptions::new().max_failed_pixels(40),
        );
        results.extend(h.take_snapshot_results());
    }
}

#[test]
fn the_screen_is_readable_and_takes_keys_after_a_click() {
    let mut h = page_on(egui::Theme::Dark);
    let screen = h.get_by_label("Terminal");
    let text = screen.accesskit_node().value().unwrap_or_default();
    assert!(text.contains("The rail falls at"), "{text}");
    screen.click();
    h.run_steps(3);
    h.event(Event::Text("ls".to_owned()));
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().typed, b"ls\r");
    h.key_press_modifiers(Modifiers::CTRL, Key::A);
    h.run_steps(2);
    assert_eq!(h.state().typed, b"ls\r\x01");
}

#[test]
fn a_swallowed_paste_reaches_the_program_as_ctrl_v() {
    let mut h = page_on(egui::Theme::Dark);
    h.get_by_label("Terminal").click();
    h.run_steps(3);
    // What egui-winit leaves of Ctrl+V over a picture.
    h.event_modifiers(
        Event::Key {
            key: Key::V,
            physical_key: Some(Key::V),
            pressed: false,
            repeat: false,
            modifiers: Modifiers::CTRL,
        },
        Modifiers::CTRL,
    );
    h.run_steps(2);
    assert_eq!(h.state().typed, [0x16]);
}
