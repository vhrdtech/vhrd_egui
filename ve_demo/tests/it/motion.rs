//! The navigation list's selection plate in the whole app (CHR-20, THM-23): a pick starts its glide from the row
//! it was drawn on, on the very frame of the click, and it arrives on the new row.

use egui::{Rect, Shape, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_demo::pages::Key;

/// A socket nobody listens on: the SpaceMouse pages say so and go on.
fn no_socket() -> std::path::PathBuf {
    std::env::temp_dir().join("ve_demo_test_no_spacenavd.sock")
}

/// The navigation list's plate: the rectangle in the selection colour on the left edge.
fn nav_plate(h: &Harness<'_, ve_demo::App>, list: Rect) -> Rect {
    fn walk(s: &Shape, fill: egui::Color32, out: &mut Vec<Rect>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, fill, out)),
            Shape::Rect(r) if r.fill == fill => out.push(r.rect),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(
            &c.shape,
            ve_theme::Tokens::dark().colors.selection,
            &mut out,
        );
    }
    out.into_iter()
        .find(|r| r.x_range().contains(list.center().x) && r.height() >= list.height() * 0.5)
        .expect("the navigation list's plate")
}

#[test]
fn a_pick_in_the_list_glides_the_plate_from_its_row_on_the_same_frame() {
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 900.0))
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(240)
        .build_eframe(|cc| {
            ve_demo::App::with_options(cc, ve_demo::options(), Some(Key::Bits), no_socket())
        });
    // kittest starts with animations off (reduced motion); egui's default is 1/12 s.
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    h.run_steps(4);
    let row = h.get_by_label("SpaceMouse").rect();
    let from = nav_plate(&h, row).top();
    assert!(
        from > row.top(),
        "the plate starts on the bit layouts' row, below"
    );
    h.get_by_label("SpaceMouse").click();
    h.step();
    let first = nav_plate(&h, row).top();
    let moved = (from - first) / (from - row.top());
    assert!(
        moved > 0.0 && moved < 0.5,
        "one step on the click's frame: {from} → {first}, row at {}",
        row.top()
    );
    h.run();
    let end = nav_plate(&h, row).top();
    assert!((end - row.top()).abs() <= 1.0, "arrives on the row: {end}");
}
