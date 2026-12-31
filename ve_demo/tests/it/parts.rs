//! The Moving parts page on a renderer (V3D-6, V3D-7): the arm moves by its sliders and by itself, and no mesh is
//! uploaded again.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use ve_demo::pages::Key;

use crate::host::Host;

#[test]
fn the_arm_moves_without_an_upload_and_the_poses_show() {
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 900.0))
        .wgpu()
        .build_eframe(|cc| {
            Host::new(cc, |window| {
                let socket = "/nonexistent/spnav.sock".into();
                ve_demo::App::with_options(window, crate::shell::fixed(), Some(Key::Parts), socket)
            })
        });
    h.run_steps(4);
    assert!(
        h.query_by_label("The poses need the wgpu renderer.")
            .is_none()
    );
    let before = h.render().expect("a picture");
    h.get_by_label("Move by itself").click();
    h.run_steps(8);
    let after = h.render().expect("a picture");
    assert!(before != after, "the arm moved");
    h.get_by_label_contains("1 upload of the meshes");
}
