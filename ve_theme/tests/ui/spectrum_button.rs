//! The spectrum button (THM-29) through egui_kittest: a click, the disabled reason, the drift repainting only
//! while hovered, the label split into six copies that settle, and pictures at rest and mid-drift in both
//! themes. After an intended visual change: `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui spectrum`.

use egui::{Pos2, Shape, Theme, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use ve_theme::SpectrumButton;

fn harness(theme: Theme, ppp: f32) -> Harness<'static, u32> {
    let mut h = Harness::builder()
        .with_size(vec2(260.0, 48.0))
        .with_pixels_per_point(ppp)
        .with_theme(theme)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(120)
        .build_ui_state(
            |ui, clicks: &mut u32| {
                let bg = ve_theme::Tokens::of(ui.ctx(), ui.ctx().theme()).colors.bg;
                ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
                ui.horizontal(|ui| {
                    if ui
                        .add(SpectrumButton::new("Connect", "Connects to the device"))
                        .clicked()
                    {
                        *clicks += 1;
                    }
                    ui.add(
                        SpectrumButton::new("Flash", "Flashes")
                            .disabled_because(Some("no firmware built")),
                    );
                });
            },
            0,
        );
    ve_theme::setup(&h.ctx);
    // kittest starts with animations off (reduced motion); egui's default is 1/12 s.
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    h.run();
    h
}

/// How many copies of `text` the last frame painted.
fn copies(h: &Harness<'_, u32>, text: &str) -> usize {
    h.output()
        .shapes
        .iter()
        .filter(|c| matches!(&c.shape, Shape::Text(s) if s.galley.job.text == text))
        .count()
}

fn leave(h: &mut Harness<'_, u32>) {
    h.hover_at(Pos2::new(250.0, 44.0));
}

#[test]
fn the_button_clicks_and_the_disabled_one_does_not() {
    let mut h = harness(Theme::Dark, 1.0);
    // Hovered, the drift repaints every frame: a few steps instead of a run.
    h.get_by_label("Connect").click();
    h.run_steps(4);
    assert_eq!(*h.state(), 1);
    h.get_by_label("Flash").click();
    h.run_steps(4);
    assert_eq!(*h.state(), 1);
}

#[test]
fn the_disabled_button_says_why() {
    let mut h = harness(Theme::Dark, 1.0);
    h.get_by_label("Flash").hover();
    h.run_steps(60); // tooltips show after a delay
    assert!(h.query_by_label("no firmware built").is_some());
}

/// At rest nothing repaints; hovered, the face drifts and every frame repaints; left, it glides home and stops.
#[test]
fn it_repaints_only_while_hovered_or_settling() {
    let mut h = harness(Theme::Dark, 1.0);
    assert!(h.run() <= 2, "still at rest");
    h.get_by_label("Connect").hover();
    assert!(
        h.try_run().is_err(),
        "the drift keeps repainting while hovered"
    );
    leave(&mut h);
    let home = h.run();
    assert!(
        (2..=20).contains(&home),
        "glides home and stops: {home} frames"
    );
}

/// Reduced motion: no drift and no split, so hovering settles at once.
#[test]
fn reduced_motion_holds_still() {
    let mut h = harness(Theme::Dark, 1.0);
    h.ctx.all_styles_mut(|s| s.animation_time = 0.0);
    h.run();
    h.get_by_label("Connect").hover();
    let frames = h.run();
    assert!(frames <= 3, "{frames} frames");
    assert_eq!(copies(&h, "Connect"), 1);
}

/// Hover-in splits the label into six copies, one per colour group; they settle into one over the panel time
/// (longer when slowed).
#[test]
fn the_label_splits_on_hover_and_settles() {
    let settle = |slow: f32| {
        let mut h = harness(Theme::Dark, 1.0);
        ve_theme::motion::set_slow(&h.ctx, slow);
        assert_eq!(copies(&h, "Connect"), 1, "one label at rest");
        h.get_by_label("Connect").hover();
        h.step();
        h.step();
        assert_eq!(copies(&h, "Connect"), 6, "split on hover-in");
        let mut frames = 0;
        while copies(&h, "Connect") > 1 {
            h.step();
            frames += 1;
            assert!(frames < 100, "settles");
        }
        frames
    };
    let (normal, slowed) = (settle(1.0), settle(4.0));
    assert!((6..=14).contains(&normal), "normal {normal}");
    assert!(slowed > normal + 20, "{normal} frames, slowed {slowed}");
}

fn snapshot_after(theme: Theme, ppp: f32, frames: usize, name: &str) -> SnapshotResults {
    let mut h = harness(theme, ppp);
    if frames > 0 {
        h.get_by_label("Connect").hover();
        h.run_steps(frames);
    }
    h.snapshot(name);
    h.take_snapshot_results()
}

/// At rest in both themes and at 2x (the bands must not show as stripes), and hovered: the label settled, the
/// face a little way out, before the tooltip shows.
#[test]
fn spectrum_button_snapshots() {
    let mut results = SnapshotResults::new();
    results.extend(snapshot_after(Theme::Dark, 1.0, 0, "spectrum_button_dark"));
    results.extend(snapshot_after(
        Theme::Light,
        1.0,
        0,
        "spectrum_button_light",
    ));
    results.extend(snapshot_after(
        Theme::Dark,
        2.0,
        0,
        "spectrum_button_dark_2x",
    ));
    results.extend(snapshot_after(
        Theme::Dark,
        1.0,
        24,
        "spectrum_button_dark_hovered",
    ));
}
