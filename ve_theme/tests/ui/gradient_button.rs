//! The gradient button (THM-28) through egui_kittest: a click, the disabled reason, the sweep repainting only
//! while it moves, and pictures of the hovered look in both themes. After an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui gradient_button`.

use egui::{Theme, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use ve_theme::GradientButton;

fn harness(theme: Theme) -> Harness<'static, u32> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(260.0, 48.0))
        .with_theme(theme)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_ui_state(
            |ui, clicks: &mut u32| {
                let bg = ve_theme::Tokens::of(ui.ctx(), ui.ctx().theme()).colors.bg;
                ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
                ui.horizontal(|ui| {
                    if ui
                        .add(GradientButton::new("Deploy", "Deploys the build"))
                        .clicked()
                    {
                        *clicks += 1;
                    }
                    ui.add(
                        GradientButton::new("Publish", "Publishes")
                            .disabled_because(Some("nothing to publish")),
                    );
                });
            },
            0,
        );
    // kittest starts with animations off (reduced motion); egui's default is 1/12 s.
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    h.run();
    h
}

#[test]
fn the_button_clicks_and_the_disabled_one_does_not() {
    let mut h = harness(Theme::Dark);
    h.get_by_label("Deploy").click();
    h.run();
    assert_eq!(*h.state(), 1);
    h.get_by_label("Publish").click();
    h.run();
    assert_eq!(*h.state(), 1);
}

#[test]
fn the_sweep_repaints_while_it_moves_longer_when_slowed_then_stops() {
    let sweep = |slow: f32| {
        let mut h = harness(Theme::Dark);
        ve_theme::motion::set_slow(&h.ctx, slow);
        h.get_by_label("Deploy").hover();
        h.run()
    };
    let (normal, slowed) = (sweep(1.0), sweep(4.0));
    assert!((9..=14).contains(&normal), "normal {normal}");
    assert!(slowed > normal + 8, "{normal} frames, slowed {slowed}");
    assert!(slowed < 80, "and it settles: {slowed}");
}

fn hovered_snapshot(theme: Theme, name: &str) -> SnapshotResults {
    let mut h = harness(theme);
    h.get_by_label("Deploy").hover();
    h.run();
    h.snapshot(name);
    h.take_snapshot_results()
}

#[test]
fn gradient_button_snapshots() {
    let mut results = SnapshotResults::new();
    results.extend(hovered_snapshot(Theme::Dark, "gradient_button_dark"));
    results.extend(hovered_snapshot(Theme::Light, "gradient_button_light"));
}
