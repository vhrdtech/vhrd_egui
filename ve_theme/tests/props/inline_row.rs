//! `PropertyRow::inline` (THM-40): the name left and the control right on one line at a wide width, the stacked
//! form at a narrow one, one learned name column per pane, the hint and the disabled reason under the row.

use egui::{Rect, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_theme::props::{PropertyRow, ScalarField, Switch};

fn harness(width: f32) -> Harness<'static, (i32, bool, bool)> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(width, 220.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            move |ui, s: &mut (i32, bool, bool)| {
                PropertyRow::new("Clip length").inline().show(ui, |ui| {
                    ui.add(
                        ScalarField::new(&mut s.0)
                            .stepper(1.0)
                            .unit("s")
                            .width(width.min(110.0)),
                    )
                });
                PropertyRow::new("Live")
                    .inline()
                    .hint("Redraws while you drag")
                    .show(ui, |ui| ui.add(Switch::new(&mut s.1, "On")));
                PropertyRow::new("Export")
                    .inline()
                    .disabled_because(Some("open a file first"))
                    .show(ui, |ui| ui.add(Switch::new(&mut s.2, "Off")));
            },
            (45, true, false),
        );
    h.run();
    h.run();
    h
}

fn rect(h: &Harness<'_, (i32, bool, bool)>, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

#[test]
fn wide_puts_the_name_and_the_control_on_one_line() {
    let h = harness(360.0);
    let name = rect(&h, "Export");
    let unit = rect(&h, "Off");
    assert!(
        (name.center().y - unit.center().y).abs() < 6.0,
        "{name:?} {unit:?}"
    );
    assert!(unit.left() > name.right(), "control right of the name");
    assert!(
        unit.right() > 300.0,
        "control against the right edge: {unit:?}"
    );
}

#[test]
fn narrow_stacks_the_control_under_the_name() {
    let h = harness(100.0);
    let name = rect(&h, "Export");
    let unit = rect(&h, "Off");
    assert!(unit.top() >= name.bottom(), "{name:?} {unit:?}");
}

#[test]
fn names_share_one_learned_column_and_the_note_shows_unhovered() {
    let h = harness(360.0);
    // The switches line up on the right edge, whatever the name's length
    let on = rect(&h, "On");
    assert!(on.right() > 300.0, "{on:?}");
    h.get_by_label("Redraws while you drag");
    h.get_by_label("open a file first");
}

#[test]
fn a_disabled_row_does_not_flip() {
    let mut h = harness(360.0);
    h.get_by_label("Off").click();
    h.run();
    assert!(!h.state().2);
    h.get_by_label("On").click();
    h.run();
    assert!(!h.state().1, "an enabled row's switch flips");
}

fn snapshot(width: f32, theme: Theme, name: &str) {
    let mut h = harness(width);
    h.ctx.set_theme(theme);
    h.run();
    h.snapshot(name);
}

#[test]
fn inline_wide_dark_snapshot() {
    snapshot(360.0, Theme::Dark, "inline_row_wide");
}

#[test]
fn inline_wide_light_snapshot() {
    snapshot(360.0, Theme::Light, "inline_row_wide_light");
}

#[test]
fn inline_narrow_snapshot() {
    snapshot(100.0, Theme::Dark, "inline_row_narrow");
}
