//! Many small pictures in one pass (V3D-7): 64 poses at once, each inside its cell, the same as the large view of its
//! pose, and the cells not drawn keep theirs.

use egui::{Color32, Context, vec2};
use egui_wgpu::wgpu;
use glam::{Quat, Vec3};
use ve_gpu::headless::{Headless, HeadlessOptions};
use ve_view3d::{
    Camera, Cell, CellError, CellLook, CellPage, Cells, Model, Part, Tint, View3d, shapes,
};

const SIDE: u32 = 128;
const LOOK: fn() -> CellLook = || CellLook {
    camera: Camera::default(),
    pixels_per_point: 2.0,
};

fn device() -> Headless {
    let headless = Headless::new(HeadlessOptions {
        webgl2_limits: true,
        ..HeadlessOptions::default()
    });
    headless.expect("a wgpu adapter: the software one at least")
}

/// The pixels of a texture, four bytes each.
struct Pixels {
    bytes: Vec<u8>,
    width: usize,
}

impl Pixels {
    fn read(headless: &Headless, texture: &wgpu::Texture) -> Self {
        let rs = headless.render_state();
        let size = texture.size();
        let stride = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = rs.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride * size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = rs.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            size,
        );
        rs.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| {
            r.expect("the buffer maps");
        });
        rs.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes");
        let mapped = buffer.slice(..).get_mapped_range().expect("mapped");
        let row = size.width as usize * 4;
        let rows = mapped.chunks(stride as usize).flat_map(|r| &r[..row]);
        Self {
            bytes: rows.copied().collect(),
            width: size.width as usize,
        }
    }

    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        std::array::from_fn(|k| self.bytes[i + k])
    }

    /// The pixels of cell `slot`, row by row.
    fn cell(&self, page: &CellPage, slot: u32) -> Vec<[u8; 4]> {
        let uv = page.uv(slot);
        let side = page.cell_side() as usize;
        let x0 = (uv.min.x * self.width as f32).round() as usize;
        let y0 = (uv.min.y * self.width as f32).round() as usize;
        (0..side * side)
            .map(|i| self.at(x0 + i % side, y0 + i / side))
            .collect()
    }
}

fn read(headless: &Headless, page: &CellPage) -> Pixels {
    Pixels::read(headless, page.view().texture())
}

/// Turns all over the sphere, the same every run.
fn turn(i: u32) -> Quat {
    let t = i as f32;
    Quat::from_euler(glam::EulerRot::ZYX, t * 2.4, t * 1.7, t * 0.9)
}

fn covered(cell: &[[u8; 4]]) -> usize {
    cell.iter().filter(|p| p[3] > 0).count()
}

#[test]
fn sixty_four_poses_draw_in_one_pass_and_none_leaves_its_cell() {
    let gpu = device();
    let mut cells = Cells::new(gpu.render_state());
    let page = cells.page(SIDE);
    assert_eq!(page.slots(), 64);
    let model = Model::new(shapes::orientation());
    let poses: Vec<_> = (0..64).map(|i| Cell::new(i, turn(i))).collect();
    cells.draw(&page, &model, &LOOK(), &poses).expect("drawn");
    let stats = cells.stats();
    assert_eq!((stats.passes, stats.draws, stats.uploads), (1, 2, 1));

    let pixels = read(&gpu, &page);
    let whole = image::RgbaImage::from_raw(1024, 1024, pixels.bytes.clone()).expect("a page");
    egui_kittest::image_snapshot_options(
        &whole,
        "cells",
        &egui_kittest::SnapshotOptions::new()
            .threshold(2.0)
            .max_failed_pixels(2000),
    );
    let side = SIDE as usize;
    for slot in 0..64 {
        let cell = pixels.cell(&page, slot);
        assert!(covered(&cell) > side * side / 20, "cell {slot} has a model");
        for i in 0..side {
            for border in [i, i * side, (side - 1) * side + i, i * side + side - 1] {
                assert_eq!(cell[border], [0; 4], "cell {slot} is clear at its border");
            }
        }
    }
}

/// One pose as an icon and as a view of the same size: the same picture.
#[test]
fn a_cell_shows_what_a_view_of_its_pose_shows() {
    let gpu = device();
    let ctx = Context::default();
    ctx.set_pixels_per_point(2.0);
    let mut started = ctx.run_ui(gpu.raw_input(), |_| {});
    started.textures_delta.clear();
    let mut cells = Cells::new(gpu.render_state());
    let page = cells.page(SIDE);
    let model = Model::new(shapes::orientation());
    let mut view = View3d::new(gpu.render_state());
    view.set_model(&model);
    let look = CellLook {
        pixels_per_point: ctx.pixels_per_point(),
        ..LOOK()
    };
    view.camera = look.camera_for(&model, SIDE);
    // not only at the middle of the page
    for (slot, i) in [(0, 3), (27, 11), (63, 40)] {
        let pose = turn(i);
        cells
            .draw(&page, &model, &look, &[Cell::new(slot, pose)])
            .expect("drawn");
        let icon = read(&gpu, &page).cell(&page, slot);
        let turned = |p: Part| p.turned_about(pose, model.pivot());
        view.parts = Some(
            Part::at_rest(model.scene())
                .into_iter()
                .map(turned)
                .collect(),
        );
        let size = vec2(SIDE as f32, SIDE as f32) / ctx.pixels_per_point();
        let (_, picture) = view.render_offscreen(&ctx, size).expect("a picture");
        let large = Pixels::read(&gpu, picture.texture());
        assert_eq!(large.width, SIDE as usize);
        let differ = icon
            .iter()
            .zip(large.bytes.chunks(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 24))
            .count();
        // each rounds the corners at its own place: single pixels along the outlines
        let all = covered(&icon);
        assert!(all > 500, "pose {i}: {all} pixels covered");
        assert!(
            differ * 50 < all,
            "pose {i}: {differ} of {all} pixels differ"
        );
    }
}

#[test]
fn cells_keep_their_picture_until_drawn_again() {
    let gpu = device();
    let mut cells = Cells::new(gpu.render_state());
    let page = cells.page(SIDE);
    let model = Model::new(shapes::orientation());
    let all: Vec<_> = (0..8).map(|i| Cell::new(i, turn(i))).collect();
    cells.draw(&page, &model, &LOOK(), &all).expect("drawn");
    let before = read(&gpu, &page);

    let grey = Tint {
        color: Color32::GRAY,
        amount: 1.0,
    };
    let again = [
        Cell::new(2, turn(20)),
        // no value: the cell is empty, not a model at rest
        Cell::new(3, Quat::from_xyzw(0.0, 0.0, 0.0, 0.0)),
        Cell {
            tint: Some(grey),
            ..Cell::new(4, turn(4))
        },
        Cell {
            opacity: 0.3,
            ..Cell::new(5, turn(5))
        },
    ];
    cells.trim();
    cells.draw(&page, &model, &LOOK(), &again).expect("drawn");
    assert_eq!(cells.stats().uploads, 1, "the model stays on the GPU");
    let after = read(&gpu, &page);
    for slot in [0, 1, 6, 7] {
        assert!(
            before.cell(&page, slot) == after.cell(&page, slot),
            "{slot}"
        );
    }
    assert!(before.cell(&page, 2) != after.cell(&page, 2));
    assert_eq!(covered(&after.cell(&page, 3)), 0);
    let grey = after.cell(&page, 4);
    assert!(
        grey.iter()
            .all(|p| p[0].abs_diff(p[1]) < 3 && p[1].abs_diff(p[2]) < 3)
    );
    let most = |c: &[[u8; 4]]| c.iter().map(|p| p[3]).max();
    assert_eq!(most(&before.cell(&page, 5)), Some(255));
    // edges lie over faces and over each other, each at 0.3
    assert!(most(&after.cell(&page, 5)) < Some(200));
}

#[test]
fn a_wrong_cell_or_page_is_an_error_and_draws_nothing() {
    let gpu = device();
    let mut cells = Cells::new(gpu.render_state());
    let page = cells.page(200);
    assert_eq!(page.slots(), 25);
    let model = Model::new(shapes::orientation());
    let past = [Cell::new(0, turn(0)), Cell::new(25, turn(1))];
    assert_eq!(
        cells.draw(&page, &model, &LOOK(), &past),
        Err(CellError::NoSlot {
            slot: 25,
            slots: 25
        })
    );
    assert_eq!(cells.draw(&page, &model, &LOOK(), &[]), Ok(()));
    let elsewhere = Cells::new(device().render_state()).page(SIDE);
    assert_eq!(
        cells.draw(&elsewhere, &model, &LOOK(), &past[..1]),
        Err(CellError::OtherDevice)
    );
    assert_eq!(cells.stats().passes, 0);
}

/// A page shows in each window by a texture of its own, and takes them along when it goes.
#[test]
fn a_page_shows_in_two_windows() {
    let one = device();
    let two = one.another_window();
    let mut page = Cells::new(one.render_state()).page(SIDE);
    let has = |w: &Headless, id| w.render_state().renderer.read().texture(&id).is_some();
    let a = page.texture_in(one.render_state()).expect("same device");
    let b = page.texture_in(two.render_state()).expect("same device");
    assert_eq!(page.texture_in(one.render_state()), Some(a));
    assert!(has(&one, a) && has(&two, b));
    assert_eq!(page.texture_in(device().render_state()), None);
    drop(page);
    assert!(!has(&one, a) && !has(&two, b));
}

/// A model far from its origin turns about its own middle.
#[test]
fn a_model_off_its_origin_stays_in_the_middle() {
    let gpu = device();
    let mut cells = Cells::new(gpu.render_state());
    let page = cells.page(SIDE);
    let far = Vec3::new(100.0, -50.0, 20.0);
    let model = Model::new(ve_view3d::Scene {
        meshes: vec![shapes::cuboid(far, far + Vec3::ONE, Color32::RED)],
        lines: vec![],
    });
    let poses: Vec<_> = (0..4).map(|i| Cell::new(i, turn(i))).collect();
    cells.draw(&page, &model, &LOOK(), &poses).expect("drawn");
    let pixels = read(&gpu, &page);
    let middle = (SIDE * SIDE / 2 + SIDE / 2) as usize;
    for slot in 0..4 {
        assert_eq!(pixels.cell(&page, slot)[middle][3], 255, "cell {slot}");
    }
}
