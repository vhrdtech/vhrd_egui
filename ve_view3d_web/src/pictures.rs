//! The pictures both sides draw: the browser through WebGL2, the runner natively.

use egui::{Color32, Context, vec2};
use egui_wgpu::{RenderState, wgpu};
use ve_view3d::glam::{EulerRot, Quat, Vec3};
use ve_view3d::{
    Camera, Cell, CellLook, CellPage, Cells, HiddenEdges, Model, Part, Scene, View3d, ViewPreset,
    shapes,
};

/// How many parts move, and how many cells a page has.
pub const COUNT: u32 = 64;

/// A cell's side in pixels.
const CELL: u32 = 128;
/// A view's size in pixels.
const VIEW: [u32; 2] = [480, 360];

const CUBE: usize = 0;
const BALL: usize = 1;
const SHAFT: usize = 2;
const HEAD: usize = 3;
const TURN: usize = 4;
const AXES: usize = 5;
const EDGES: usize = 0;
const GRID: usize = 1;

/// Turns all over the sphere, the same every run.
fn turn(i: u32, time: f32) -> Quat {
    let t = i as f32 + time;
    Quat::from_euler(EulerRot::ZYX, t * 2.4, t * 1.7, t * 0.9)
}

/// Cubes, balls, a grid, axes and both kinds of arrows.
fn scene() -> Scene {
    let half = Vec3::splat(0.35);
    let mut edges = shapes::cuboid_edges(-half, half);
    edges.width = 1.0;
    Scene {
        meshes: vec![
            shapes::cuboid(-half, half, shapes::PALETTE[0]),
            shapes::uv_sphere(Vec3::ZERO, 0.4, 24, 12, shapes::PALETTE[1]),
            shapes::arrow_shaft(shapes::PALETTE[5]),
            shapes::arrow_head(shapes::PALETTE[5]),
            shapes::curved_arrow(1.0, 0.12, shapes::THREE_QUARTERS, shapes::PALETTE[3]),
            shapes::axes(Vec3::splat(2.0), 0.1),
        ],
        lines: vec![edges, shapes::grid(6.0, 1.0, Color32::from_gray(120))],
    }
}

/// [`COUNT`] parts in the air over a grid at `time` seconds, every fourth see-through, with axes and arrows.
pub fn parts(time: f32) -> Vec<Part> {
    let place = |i: u32| Vec3::new((i % 8) as f32 - 3.5, (i / 8) as f32 - 3.5, 1.0);
    let one = |i: u32| {
        let part = match i % 2 {
            0 => Part::mesh(CUBE).with_lines(EDGES),
            _ => Part::mesh(BALL).scaled(Vec3::new(1.0, 0.6, 0.6)),
        };
        let part = part.at(place(i)).turned(turn(i, time));
        match i % 4 {
            3 => part.see_through(0.4),
            2 => part.tinted(Color32::from_rgb(40, 200, 90), 0.6),
            _ => part,
        }
    };
    let up = Vec3::new(-3.0, 3.0, 1.0);
    let mut all: Vec<_> = (0..COUNT).map(one).collect();
    all.extend(Part::arrow(SHAFT, HEAD, up, up + Vec3::Z * 2.0, 0.15));
    all.push(Part::mesh(TURN).at(Vec3::new(2.5, -2.5, 2.0)));
    all.push(Part::mesh(AXES));
    all.push(Part::lines(GRID).as_guide());
    all
}

/// A view of [`parts`].
pub fn view(render_state: &RenderState) -> View3d {
    let mut view = View3d::new(render_state);
    view.set_scene(scene());
    view.parts = Some(parts(0.0));
    view.camera.rotation = ViewPreset::Iso.rotation();
    view.camera.fit_sphere(Vec3::Z, 6.0, 4.0 / 3.0);
    view
}

/// A page with the default model in [`COUNT`] poses, drawn in one pass.
pub fn cells(render_state: &RenderState, pixels_per_point: f32) -> CellPage {
    let mut cells = Cells::new(render_state);
    let page = cells.page(CELL);
    let look = CellLook {
        camera: Camera::default(),
        pixels_per_point,
    };
    let poses: Vec<_> = (0..COUNT).map(|i| Cell::new(i, turn(i, 0.0))).collect();
    let model = Model::new(shapes::orientation());
    cells
        .draw(&page, &model, &look, &poses)
        .expect("a page of this device with as many cells");
    page
}

/// What is compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// The 64 parts, some see-through, with grid, axes and arrows.
    Parts,
    /// The same in X-ray with dashed hidden edges.
    Xray,
    /// The scene at rest, orthographic.
    Rest,
    /// The page of 64 cells.
    Cells,
}

impl Picture {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Parts, Self::Xray, Self::Rest, Self::Cells];

    /// Its name in an address and of its file.
    pub fn name(self) -> &'static str {
        match self {
            Self::Parts => "parts",
            Self::Xray => "xray",
            Self::Rest => "rest",
            Self::Cells => "cells",
        }
    }

    /// Draw it at one pixel per point, whatever the scale of the page: the width of an edge follows it.
    pub fn draw(self, render_state: &RenderState) -> wgpu::Texture {
        let ctx = Context::default();
        if self == Self::Cells {
            return cells(render_state, 1.0).view().texture().clone();
        }
        let mut view = view(render_state);
        match self {
            Self::Xray => {
                view.xray = true;
                view.style.hidden_edges = HiddenEdges::Dashed;
            }
            Self::Rest => {
                let lo = Vec3::new(-2.0, -1.0, 0.0);
                let hi = Vec3::new(1.0, 1.0, 1.5);
                view.set_scene(Scene {
                    meshes: vec![shapes::cuboid(lo, hi, shapes::PALETTE[4])],
                    lines: vec![shapes::cuboid_edges(lo, hi)],
                });
                view.camera.projection = ve_view3d::Projection::Orthographic;
                let bounds = view.bounds();
                view.camera.fit(&bounds, 4.0 / 3.0);
            }
            Self::Parts | Self::Cells => {}
        }
        let size = vec2(VIEW[0] as f32, VIEW[1] as f32);
        let (_, picture) = view
            .render_offscreen(&ctx, size)
            .expect("the view has a graphics device");
        picture.texture().clone()
    }
}
