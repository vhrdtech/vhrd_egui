//! The pictures of the style book (BOOK-1), drawn by the parts themselves in both themes into `style_book/pictures/`.
//!
//! A page of the book includes the code between `--8<-- [start:NAME]` and `[end:NAME]`: what a reader copies is what
//! drew the picture beside it. After an intended change: `just book-pictures`, look at the pictures, commit them.

use egui::{Theme, Ui, Vec2, vec2};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use ve_theme::{Tokens, typography};

mod chart;
mod design;
mod device;
mod diagram;
mod panel;
mod tooltip;

/// Where the pictures go, from this crate's folder.
const PICTURES: &str = "../style_book/pictures";
/// Pixels a point: sharp on a dense screen; the book's stylesheet shows them at half size.
const PIXELS_PER_POINT: f32 = 2.0;
/// Pixels that may differ between two graphics drivers.
const PIXELS_OFF_MAX: usize = 40;
/// Room around the parts, points.
const MARGIN: f32 = 12.0;
/// Room under the parts: a harness that fits its contents leaves out its own margin.
const BELOW: f32 = 28.0;
/// Frames until fonts, sizes and a click have settled.
const SETTLE_STEPS: usize = 4;
/// Frames the pointer rests before the picture, longer than egui's delay of a tooltip.
const REST_STEPS: usize = 60;

/// What the pointer does before the picture is taken.
#[derive(Clone, Copy)]
enum Pointer {
    /// It rests on the part of this name, so its tooltip shows.
    Rests(&'static str),
    /// It has clicked the part of this name and left.
    Clicked(&'static str),
}

/// Draws `add` in a panel `width` points wide, dark and light, as `NAME_dark.png` and `NAME_light.png`.
fn picture(name: &str, width: f32, add: fn(&mut Ui)) {
    draw(name, vec2(width, 1200.0), None, add);
}

/// As [`picture`] in a window of `size`, after the pointer did something.
fn picture_with(name: &str, size: Vec2, pointer: Pointer, add: fn(&mut Ui)) {
    draw(name, size, Some(pointer), add);
}

fn draw(name: &str, size: Vec2, pointer: Option<Pointer>, add: fn(&mut Ui)) {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = Harness::builder()
            .with_context_setup(ve_theme::setup)
            .with_size(size)
            .with_pixels_per_point(PIXELS_PER_POINT)
            .with_theme(theme)
            .build_ui(move |ui| {
                // The first frame of a harness comes before the theme.
                if !ui.style().text_styles.contains_key(&typography::title()) {
                    return;
                }
                let ground = Tokens::of(ui.ctx(), theme).colors.surface;
                ui.painter()
                    .rect_filled(ui.ctx().viewport_rect(), 0.0, ground);
                egui::Frame::new().inner_margin(MARGIN).show(ui, |ui| {
                    ui.set_width(size.x - 2.0 * MARGIN);
                    add(ui);
                    ui.add_space(BELOW - MARGIN);
                });
            });
        // No animation time is reduced motion: a spinner stands still, the same on every run.
        h.ctx.all_styles_mut(|style| style.animation_time = 0.0);
        h.run_steps(SETTLE_STEPS);
        match pointer {
            Some(Pointer::Rests(on)) => {
                h.get_by_label(on).hover();
                h.run_steps(REST_STEPS);
            }
            Some(Pointer::Clicked(on)) => {
                h.get_by_label(on).click();
                h.run_steps(SETTLE_STEPS);
                h.remove_cursor();
                h.run_steps(SETTLE_STEPS);
            }
            None => {
                h.fit_contents();
                h.run_steps(SETTLE_STEPS);
            }
        }
        h.snapshot_options(
            format!("{name}_{suffix}"),
            &SnapshotOptions::new()
                .output_path(PICTURES)
                .max_failed_pixels(PIXELS_OFF_MAX),
        );
        results.extend(h.take_snapshot_results());
    }
}
