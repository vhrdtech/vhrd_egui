//! Parts that move (V3D-6): no triangle is uploaded for it, each is drawn and picked where it is, see-through ones
//! never show their inside, and one upload serves two windows.

use egui::{Color32, ColorImage, Context, Pos2, vec2};
use glam::{Quat, Vec3};
use ve_gpu::headless::{Headless, HeadlessOptions};
use ve_view3d::{Model, Part, Scene, View3d, ViewPreset, shapes};

const SIZE: [u32; 2] = [320, 240];
const RED: Color32 = Color32::from_rgb(200, 60, 40);
const BLUE: Color32 = Color32::from_rgb(40, 80, 200);

fn window() -> (Headless, Context) {
    // no more than WebGL2 has: a pipeline past it fails here
    let headless = Headless::new(HeadlessOptions {
        size_px: SIZE,
        webgl2_limits: true,
        ..HeadlessOptions::default()
    });
    let headless = headless.expect("a wgpu adapter: the software one at least");
    (headless, Context::default())
}

fn show((window, ctx): &mut (Headless, Context), view: &mut View3d) -> ColorImage {
    window
        .frame(ctx, |ui| {
            egui::Frame::NONE.show(ui, |ui| view.show(ui));
        })
        .expect("a frame");
    window.read().expect("the pixels")
}

fn cube(size: f32, color: Color32) -> ve_view3d::Mesh {
    shapes::cuboid(Vec3::splat(-size), Vec3::splat(size), color)
}

/// From the front, a red cube of 1 to each side in the scene.
fn cubes(window: &(Headless, Context), parts: Vec<Part>) -> View3d {
    let mut view = View3d::new(window.0.render_state());
    view.set_scene(Scene {
        meshes: vec![cube(1.0, RED), cube(1.0, BLUE)],
        lines: vec![shapes::cuboid_edges(Vec3::splat(-1.0), Vec3::splat(1.0))],
    });
    view.camera.rotation = ViewPreset::Front.rotation();
    view.camera.distance = 14.0;
    view.parts = Some(parts);
    view
}

fn at(image: &ColorImage, view: &View3d, p: Vec3) -> Color32 {
    let rect = view.rect().expect("shown");
    let Pos2 { x, y } = view.projector(rect).project(p).expect("in front").0;
    image[(x as usize, y as usize)]
}

fn close(a: Color32, b: Color32) -> bool {
    let d = |i: usize| (i32::from(a[i]) - i32::from(b[i])).abs();
    d(0) + d(1) + d(2) < 70
}

#[test]
fn sixty_four_parts_move_without_an_upload() {
    let mut window = window();
    let parts = |t: f32| -> Vec<Part> {
        let one = |i: i32| {
            let place = Vec3::new((i % 8) as f32 - 3.5, 0.0, (i / 8) as f32 - 3.5) * 0.8;
            Part::mesh((i % 2) as usize)
                .with_lines(0)
                .at(place)
                .turned(Quat::from_rotation_y(t + i as f32))
                .scaled(Vec3::splat(0.25))
        };
        (0..64).map(one).collect()
    };
    let mut view = cubes(&window, parts(0.0));
    let first = show(&mut window, &mut view);
    let before = view.stats();
    assert_eq!(before.uploads, 1);
    assert!(before.scene_bytes > 0);

    for i in 1..=10 {
        view.parts = Some(parts(i as f32 * 0.1));
        show(&mut window, &mut view);
    }
    let after = view.stats();
    assert_eq!(after.uploads, before.uploads, "no triangle went again");
    assert_eq!(after.scene_bytes, before.scene_bytes);
    // 64 meshes and 64 line sets, 72 bytes each
    assert_eq!(after.part_bytes - before.part_bytes, 10 * 128 * 72);
    assert_eq!(after.passes - before.passes, 10);
    assert_eq!(
        after.draws - before.draws,
        10 * 3,
        "a draw for each mesh and set"
    );
    assert!(show(&mut window, &mut view) != first, "they did move");
    let still = view.stats();
    assert_eq!(still, after, "parts at rest cost nothing");
}

#[test]
fn a_part_is_drawn_and_picked_where_it_is() {
    let mut window = window();
    let left = Vec3::new(-3.0, 0.0, 0.0);
    let right = Vec3::new(3.0, 0.0, 0.0);
    let mut view = cubes(
        &window,
        vec![
            Part::mesh(0).at(left),
            Part::mesh(0).at(right).tinted(BLUE, 1.0),
            Part::mesh(1).at(Vec3::new(f32::NAN, 0.0, 0.0)),
        ],
    );
    let image = show(&mut window, &mut view);
    let front = Vec3::new(0.0, -1.0, 0.0);
    assert!(close(at(&image, &view, left + front), RED));
    assert!(close(at(&image, &view, right + front), BLUE), "tinted");
    let nothing = at(&image, &view, front);
    assert!(!close(nothing, RED) && !close(nothing, BLUE), "{nothing:?}");

    let bounds = view.bounds();
    assert!((bounds.max.x - 4.0).abs() < 1e-5 && (bounds.min.x + 4.0).abs() < 1e-5);
}

/// A see-through box over a red one: it lets the red through, but not its own back or a box inside it.
#[test]
fn a_ghost_shows_what_is_behind_it_but_not_its_inside() {
    let mut window = window();
    let behind = Part::mesh(0).at(Vec3::new(1.0, 4.0, 0.0));
    let ghost = Part::mesh(1).see_through(0.4);
    let inside = ghost.scaled(Vec3::splat(0.5));
    // the ghost first: the order in the list does not matter
    let mut view = cubes(&window, vec![ghost, behind]);
    let one = show(&mut window, &mut view);
    let over_red = at(&one, &view, Vec3::new(0.8, -1.0, 0.2));
    let over_nothing = at(&one, &view, Vec3::new(-0.8, -1.0, 0.2));
    assert!(over_red.r() > over_nothing.r() + 60, "{over_red:?}");
    assert!(over_nothing.b() > 40, "{over_nothing:?}");

    view.parts = Some(vec![inside, ghost, behind]);
    let two = show(&mut window, &mut view);
    assert!(one == two, "a ghost inside the ghost changes nothing");
}

#[test]
fn a_pointed_part_lights_up_and_a_click_selects_it() {
    let mut window = window();
    let place = |x: f32| Part::mesh(0).at(Vec3::new(x, 0.0, 0.0));
    let mut view = cubes(&window, vec![place(-3.0), place(3.0)]);
    let plain = show(&mut window, &mut view);
    let spot = Vec3::new(3.0, -1.0, 0.0);
    let rect = view.rect().expect("shown");
    let pos = view.projector(rect).project(spot).expect("in front").0;
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut clicked = None;
    #[expect(
        clippy::disallowed_methods,
        reason = "a native test: the harness times its frames"
    )]
    let now = || std::time::Instant::now();
    for events in [
        vec![egui::Event::PointerMoved(pos)],
        vec![button(true)],
        vec![button(false)],
        vec![],
    ] {
        let mut input = window.0.raw_input();
        input.events = events;
        let start = now();
        let output = window.1.run_ui(input, |ui| {
            egui::Frame::NONE.show(ui, |ui| {
                clicked = view.show(ui).clicked.or(clicked);
            });
        });
        window.0.paint(&window.1, output, start).expect("a frame");
    }
    assert_eq!(clicked.and_then(|p| p.part()), Some(1));
    assert_eq!(view.hovered().and_then(|p| p.part()), Some(1));
    assert_eq!(view.selected_parts, [1]);
    assert!(
        view.selection.is_empty(),
        "a part, not a face of every part"
    );
    let lit = window.0.read().expect("the pixels");
    let far = Vec3::new(-3.0, -1.0, 0.0);
    assert_eq!(at(&lit, &view, far), at(&plain, &view, far));
    assert_ne!(at(&lit, &view, spot), at(&plain, &view, spot));
}

#[test]
fn a_fit_leaves_the_grid_out_and_shows_it_whole() {
    let mut window = window();
    let mut view = View3d::new(window.0.render_state());
    view.set_scene(Scene {
        meshes: vec![cube(1.0, RED)],
        lines: vec![shapes::grid(20.0, 1.0, Color32::WHITE)],
    });
    view.parts = Some(vec![Part::mesh(0), Part::lines(0).as_guide()]);
    view.view(ViewPreset::Iso);
    let image = show(&mut window, &mut view);
    assert!((view.bounds().radius() - 3f32.sqrt()).abs() < 1e-5);
    // far past the cube a line of the grid is still inside the clip planes
    let far = at(&image, &view, Vec3::new(-3.0, 3.5, 0.0));
    assert!(far.r() > 90, "{far:?}");
    let hit = view.picker().ray_parts(
        view.scene(),
        view.parts.as_deref().expect("parts"),
        &ve_view3d::Ray {
            origin: Vec3::new(5.0, 5.0, 5.0),
            dir: -Vec3::Z,
        },
    );
    assert_eq!(hit, None);
}

/// Two windows, each with an egui renderer of its own, show one model: its triangles go up once.
#[test]
fn two_windows_share_one_upload() {
    let mut one = window();
    let mut two = (one.0.another_window(), Context::default());
    let model = Model::new(shapes::orientation());
    let [mut a, mut b] = [&one, &two].map(|w| {
        let mut view = View3d::new(w.0.render_state());
        view.set_model(&model);
        view.camera.distance = 8.0;
        view
    });
    let turned = Part::mesh(0).turned(Quat::from_rotation_z(0.5));
    b.camera = a.camera;
    b.parts = Some(vec![turned]);
    let first = show(&mut one, &mut a);
    let second = show(&mut two, &mut b);
    assert!(first != second, "each has its own parts");
    assert_eq!((a.stats().uploads, b.stats().uploads), (1, 0));
    b.parts = None;
    assert!(
        show(&mut two, &mut b) == first,
        "and the same picture at rest"
    );
    drop(a);
    assert!(
        show(&mut two, &mut b) == first,
        "the other window's end is no loss"
    );
    b.render_offscreen(&two.1, vec2(64.0, 64.0)).expect("drawn");
}
