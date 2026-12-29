//! The selection marker of a panel list glides to the picked row, far moves jump (CHR-20): a click on the next
//! row keeps repainting for the glide time, one far away settles at once, reduced motion never glides; the plate
//! moves from where it was drawn on the first frame.

use egui::{Theme, vec2};
use egui_kittest::Harness;
use ve_theme::Density;
use ve_theme::gallery::PanelGallery;

use super::panel::{HEIGHT, WIDTH, WINDOW, settle};

/// Frames of 1/60 s, so the step count measures how long the marker repaints.
fn harness(animation_time: f32) -> Harness<'static, PanelGallery> {
    let theme = Theme::Dark;
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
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
    // The 0.12 s glide time at 60 frames a second, with slack either side.
    assert!(
        (6..=12).contains(&near),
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

/// The selection plates painted in the last frame, top to bottom: rectangles in the selection colour.
fn plates(h: &Harness<'_, PanelGallery>) -> Vec<egui::Rect> {
    fn walk(s: &egui::Shape, fill: egui::Color32, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, fill, out)),
            egui::Shape::Rect(r) if r.fill == fill => out.push(r.rect),
            _ => {}
        }
    }
    let fill = ve_theme::Tokens::dark().colors.selection;
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, fill, &mut out);
    }
    out.sort_by(|a, b| a.top().total_cmp(&b.top()));
    out
}

/// The plate of the list whose rows span `x`: the one painted at `x`.
fn plate_at(h: &Harness<'_, PanelGallery>, x: f32) -> egui::Rect {
    plates(h)
        .into_iter()
        .find(|r| r.x_range().contains(x))
        .expect("a selection plate")
}

/// The plate starts from the row it was drawn on and moves on the very frame the pick changes: one step, not to
/// the new row and not a frame late; then it arrives on the row.
#[test]
fn the_plate_moves_from_where_it_was_drawn_on_the_first_frame() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness(1.0 / 12.0);
    let row = h.get_by_label("vbus").rect();
    let x = row.center().x;
    let from = plate_at(&h, x).top();
    let to = row.top();
    h.state_mut().selected = "vbus";
    h.step();
    let first = plate_at(&h, x).top();
    let moved = (first - from) / (to - from);
    assert!(
        moved > 0.0 && moved < 0.5,
        "one step on the first frame: {from} → {first}, row at {to}"
    );
    h.run();
    let end = plate_at(&h, x).top();
    assert!((end - to).abs() <= 1.0, "arrives on the row: {end} vs {to}");
}
