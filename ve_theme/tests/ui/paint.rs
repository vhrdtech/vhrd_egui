//! The gradient painter (THM-24) through egui_kittest: the gallery's samples at 1x and 2x in both themes, and
//! each sample's caption and tooltip. After an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_theme --test ui paint`.
//!
//! The pictures are the review: no bands in the hue ramp, round corners, a crisp feathered edge, the arc's
//! tail fading to clear, the ring lit only near the top left, overlapping light growing brighter.

use egui::{Theme, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use ve_theme::paint;

fn paint_snapshot(theme: Theme, ppp: f32, name: &str) -> SnapshotResults {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(600.0, 80.0))
        .with_pixels_per_point(ppp)
        .with_theme(theme)
        .build_ui(move |ui| {
            let bg = ve_theme::Tokens::of(ui.ctx(), theme).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            paint::demo(ui);
        });
    h.fit_contents();
    h.run();
    h.snapshot(name);
    h.take_snapshot_results()
}

#[test]
fn paint_snapshots() {
    let mut results = SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for (ppp, s) in [(1.0, "1x"), (2.0, "2x")] {
            results.extend(paint_snapshot(theme, ppp, &format!("paint_{t}_{s}")));
        }
    }
}

#[test]
fn every_sample_has_a_caption_and_a_tooltip() {
    let cases = [
        ("Linear, 3 stops", "Linear gradient with n stops"),
        ("OKLCH hue ramp", "Every hue at the lightness"),
        ("Conic arc", "Arc strip coloured by angle"),
        ("Ring with falloff", "Ring along an outline"),
        ("Additive light", "Additive colour (alpha 0)"),
    ];
    for (caption, tip) in cases {
        let mut h = Harness::builder()
            .with_context_setup(ve_theme::setup)
            // Narrow enough that the row wraps: a wrapped sample must stay on screen.
            .with_size(vec2(360.0, 160.0))
            .build_ui(paint::demo);
        h.run();
        h.get_by_label(caption).hover();
        for _ in 0..8 {
            h.step(); // tooltips show after a short delay
        }
        assert!(
            h.query_by_label_contains(tip).is_some(),
            "hovering {caption:?} must show a tooltip starting {tip:?}"
        );
    }
}
