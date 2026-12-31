//! A view that goes to another window (PLT-25): two egui renderers on one device, each with a context of its own.

#![expect(
    clippy::disallowed_methods,
    reason = "a native test: the list is for what runs in a browser"
)]

use egui::{Color32, ColorImage, Context, vec2};
use glam::Vec3;
use ve_gpu::headless::{Headless, HeadlessOptions};
use ve_view3d::{Item, Scene, SnapSettings, View3d, ViewPreset, shapes};

type Window = (Headless, Context);

const FACE: Item = Item::Face { mesh: 0, face: 2 };

fn window() -> Window {
    let headless = Headless::new(HeadlessOptions {
        size_px: [320, 240],
        ..HeadlessOptions::default()
    });
    let headless = headless.expect("a wgpu adapter: the software one at least");
    (headless, Context::default())
}

fn another((window, _): &Window) -> Window {
    (window.another_window(), Context::default())
}

/// A cube from an angle no preset has, one face selected.
fn view(window: &Window) -> View3d {
    let mut view = View3d::new(window.0.render_state());
    fill(&mut view);
    view
}

fn fill(view: &mut View3d) {
    let (lo, hi) = (Vec3::splat(-1.0), Vec3::splat(1.0));
    view.set_scene(Scene {
        meshes: vec![shapes::cuboid(lo, hi, Color32::from_rgb(200, 60, 40))],
        lines: vec![shapes::cuboid_edges(lo, hi)],
    });
    view.view(ViewPreset::Iso);
    view.camera.orbit(vec2(35.0, 12.0));
    view.selection = vec![FACE];
}

fn show((window, ctx): &mut Window, view: &mut View3d) -> ColorImage {
    window
        .frame(ctx, |ui| {
            view.show(ui);
        })
        .expect("a frame");
    window.read().expect("the pixels")
}

/// The view's texture in the window it is in.
fn texture((_, ctx): &Window, view: &mut View3d) -> egui::TextureId {
    let picture = view.render_offscreen(ctx, vec2(320.0, 240.0));
    picture.expect("the view has a GPU").0
}

fn has((window, _): &Window, id: egui::TextureId) -> bool {
    window.render_state().renderer.read().texture(&id).is_some()
}

#[test]
fn the_picture_is_the_same_in_the_window_the_view_moved_to() {
    let mut old = window();
    let mut new = another(&old);
    let mut view = view(&old);
    let before = show(&mut old, &mut view);
    assert!(
        before.pixels().iter().any(|p| *p != before.pixels()[0]),
        "the cube is in the picture"
    );
    let camera = view.camera;

    view.moved(Some(new.0.render_state()));
    let after = show(&mut new, &mut view);
    assert!(before == after, "the same picture in the new window");
    assert_eq!(view.camera, camera);
    assert_eq!(view.selection, [FACE]);

    view.moved(Some(old.0.render_state()));
    let back = show(&mut old, &mut view);
    assert!(before == back, "the same picture back in the first");
}

#[test]
fn the_texture_leaves_the_old_window() {
    let old = window();
    let new = another(&old);
    let mut view = view(&old);
    let in_old = texture(&old, &mut view);
    assert!(has(&old, in_old), "the first window shows it");

    view.moved(Some(new.0.render_state()));
    assert!(!has(&old, in_old), "freed in the old window");
    let in_new = texture(&new, &mut view);
    assert!(has(&new, in_new), "the new window shows it");

    drop(view);
    assert!(!has(&new, in_new), "a dropped view leaves nothing");
}

#[test]
fn moved_to_the_window_it_is_in_changes_nothing() {
    let old = window();
    let mut view = view(&old);
    let before = texture(&old, &mut view);
    view.moved(Some(old.0.render_state()));
    assert!(has(&old, before), "the texture stays");
    assert_eq!(texture(&old, &mut view), before);
}

#[test]
fn a_window_without_a_gpu_or_on_another_one_keeps_the_view() {
    let mut old = window();
    let mut view = view(&old);
    let before = show(&mut old, &mut view);

    view.moved(None);
    assert!(!view.has_gpu());
    let mut plain = another(&old);
    assert!(
        show(&mut plain, &mut view) != before,
        "it says why there is no picture"
    );

    // a device of its own: everything is uploaded again
    let mut other = window();
    view.moved(Some(other.0.render_state()));
    assert!(before == show(&mut other, &mut view), "from no GPU to one");
    view.moved(Some(old.0.render_state()));
    assert!(
        before == show(&mut old, &mut view),
        "from one GPU to another"
    );
    assert_eq!(view.selection, [FACE]);
}

#[test]
fn a_finishing_turn_ends_with_the_move() {
    let mut old = window();
    let mut new = another(&old);
    let mut view = view(&old);
    view.view(ViewPreset::Front);
    view.snap = SnapSettings::default();
    for _ in 0..10 {
        view.navigate(ve_spacemouse::Nav {
            rotate: [0.0, 0.0, 0.6],
            ..Default::default()
        });
        show(&mut old, &mut view);
    }
    view.navigate(ve_spacemouse::Nav::default());
    show(&mut old, &mut view);
    assert!(view.snapping(), "the turn let go off the side");

    view.moved(Some(new.0.render_state()));
    assert!(!view.snapping(), "it waits for no clock of the old window");
    let off = view
        .camera
        .rotation
        .angle_between(ViewPreset::Front.rotation());
    assert!(off < 1e-4, "on the side it was turning to: {off}");
    show(&mut new, &mut view);
    assert!(!view.snapping());
}

#[test]
fn a_moved_view_drops_without_the_old_windows_renderer() {
    let mut old = window();
    let new = another(&old);
    let mut view = view(&old);
    show(&mut old, &mut view);
    view.moved(Some(new.0.render_state()));
    // the old window draws as long as this is held: a drop that wanted it would never end
    let drawing = old.0.render_state().renderer.write();
    let gone = std::thread::spawn(move || drop(view));
    gone.join().expect("the drop does not panic");
    drop(drawing);
}
