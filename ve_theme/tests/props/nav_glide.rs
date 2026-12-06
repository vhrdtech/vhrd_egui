//! The selection marker of a panel list glides to the picked row, far moves jump (CHR-20): a click on the next
//! row keeps repainting for the panel time, one far away settles at once, reduced motion never glides.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use ve_theme::Density;
use ve_theme::gallery::PanelGallery;

use super::panel::{HEIGHT, WIDTH, WINDOW, settle};

/// Frames of 1/60 s, so the step count measures how long the marker repaints.
fn harness(animation_time: f32) -> Harness<'static, PanelGallery> {
    let theme = Theme::Dark;
    let mut h = Harness::builder()
        .with_size(vec2(WIDTH, HEIGHT))
        .with_theme(theme)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_ui_state(
            move |ui, g: &mut PanelGallery| g.themed(ui, theme, WINDOW),
            PanelGallery {
                density: Density::Comfortable,
                ..PanelGallery::default()
            },
        );
    ve_theme::setup(&h.ctx);
    h.ctx.all_styles_mut(|s| s.animation_time = animation_time);
    settle(&mut h);
    h
}

/// Select `label` from outside (no click, so no reveal flash) and count the frames until nothing repaints.
fn pick(h: &mut Harness<'_, PanelGallery>, label: &'static str) -> u64 {
    h.state_mut().selected = label;
    h.run()
}

#[test]
fn the_marker_glides_to_a_near_row_and_jumps_to_a_far_one() {
    let mut h = harness(1.0 / 12.0);
    let near = pick(&mut h, "vbus");
    // 0.18 s at 60 frames a second, with slack either side.
    assert!(
        (9..=16).contains(&near),
        "a near move glides: {near} frames"
    );
    let far = pick(&mut h, "markers");
    assert!(far <= 6, "a far move jumps: {far} frames");
}

#[test]
fn reduced_motion_shows_the_marker_at_its_row_at_once() {
    let mut h = harness(0.0);
    let steps = pick(&mut h, "vbus");
    assert!(steps <= 6, "no glide under reduced motion: {steps} frames");
}
