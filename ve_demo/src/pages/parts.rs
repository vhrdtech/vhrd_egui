//! Moving parts of ve_view3d (V3D-6, V3D-7, V3D-8): an arm of three joints on a grid with arrows and a see-through
//! copy of where it goes, and the default model in 64 poses drawn in one pass.
//!
//! ```sh
//! cargo run -p ve_demo -- --page parts
//! ```

use eframe::egui_wgpu::RenderState;
use egui::{Color32, Rect, Sense, Slider, Ui, pos2, vec2};
use ve_theme::UiExt;
use ve_view3d::glam::{EulerRot, Quat, Vec3};
use ve_view3d::{
    Camera, Cell, CellLook, CellPage, Cells, Model, Part, Scene, View3d, ViewPreset, shapes,
};

const LINK: usize = 0;
const JOINT: usize = 1;
const TURN: usize = 2;
const SHAFT: usize = 3;
const HEAD: usize = 4;
const AXES: usize = 5;
const EDGES: usize = 0;
const GRID: usize = 1;

/// How long a link of the arm is.
const LENGTH: f32 = 3.0;
/// The side of a cell in pixels: a page has 64.
const CELL: u32 = 128;

/// The arm, its angles and the page of poses.
pub struct Page {
    view: View3d,
    /// The three joints in degrees.
    joints: [f32; 3],
    /// Where the see-through copy stands.
    goal: [f32; 3],
    play: bool,
    poses: Option<Poses>,
}

/// The model in 64 poses, on a graphics device.
struct Poses {
    render_state: RenderState,
    cells: Cells,
    page: CellPage,
    model: Model,
}

impl Page {
    /// The arm on `start`'s wgpu state, at rest.
    pub fn new(start: &super::Start) -> Self {
        let mut view = match &start.gpu {
            Some(rs) => View3d::new(rs),
            None => View3d::without_gpu(),
        };
        view.set_scene(scene());
        let mut page = Self {
            view,
            joints: [20.0, 35.0, 60.0],
            goal: [80.0, 60.0, 30.0],
            play: false,
            poses: start.gpu.as_ref().map(Poses::new),
        };
        page.view.parts = Some(page.parts());
        page.view.view(ViewPreset::Iso);
        page
    }

    fn parts(&self) -> Vec<Part> {
        let mut parts = arm(self.joints);
        let goal = arm(self.goal);
        parts.extend(goal.into_iter().map(|p| p.see_through(0.25)));
        let turn = Quat::from_rotation_z(self.joints[0].to_radians());
        parts.push(Part::mesh(TURN).turned(turn).at(Vec3::Z * 0.3));
        let tip = tip(self.joints);
        parts.extend(Part::arrow(SHAFT, HEAD, tip, tip + Vec3::Z * 1.5, 0.15));
        parts.push(Part::mesh(AXES).as_guide());
        parts.push(Part::lines(GRID).as_guide());
        parts
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.heading("Arm");
        ui.check(&mut self.play, "Move by itself")
            .on_hover_text("Every part gets a new place each frame; no triangle is uploaded");
        for (name, angle) in ["Base", "Shoulder", "Elbow"].iter().zip(&mut self.joints) {
            ui.add(Slider::new(angle, -180.0..=180.0).text(*name).suffix("°"));
        }
        ui.weak("The see-through arm is where it goes.");
        let stats = self.view.stats();
        ui.label(format!(
            "{} upload of the meshes, {} KB of places so far",
            stats.uploads,
            stats.part_bytes / 1024
        ));
        match self.view.hovered().and_then(|p| p.part()) {
            Some(part) => ui.label(format!("Part {part}")),
            None => ui.weak("Point at a part"),
        };

        ui.separator();
        ui.heading("64 poses in one pass");
        match &mut self.poses {
            Some(poses) => poses.ui(ui),
            None => {
                ui.weak("The poses need the wgpu renderer.");
            }
        }
    }
}

impl Poses {
    fn new(render_state: &RenderState) -> Self {
        let cells = Cells::new(render_state);
        let page = cells.page(CELL);
        let mut poses = Self {
            render_state: render_state.clone(),
            cells,
            page,
            model: Model::new(shapes::orientation()),
        };
        poses.draw(0.0);
        poses
    }

    fn draw(&mut self, time: f32) {
        let look = CellLook {
            camera: Camera::default(),
            pixels_per_point: 1.0,
        };
        let turn = |i: u32| {
            let t = i as f32 * 0.1 + time;
            Quat::from_euler(EulerRot::ZYX, t, (t * 0.7).sin() * 0.6, (t * 0.9).sin())
        };
        let all: Vec<_> = (0..self.page.slots())
            .map(|i| Cell::new(i, turn(i)))
            .collect();
        self.cells
            .draw(&self.page, &self.model, &look, &all)
            .expect("a page of these cells, with a slot for each");
    }

    fn ui(&mut self, ui: &mut Ui) {
        let side = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        if let Some(id) = self.page.texture_in(&self.render_state) {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(id, rect, whole, Color32::WHITE);
        }
    }
}

/// The meshes of the arm, each once, and the guides.
fn scene() -> Scene {
    let lo = Vec3::new(-0.3, -0.3, 0.0);
    let hi = Vec3::new(0.3, 0.3, LENGTH);
    let blue = shapes::PALETTE[5];
    Scene {
        meshes: vec![
            shapes::cuboid(lo, hi, shapes::PALETTE[1]),
            shapes::uv_sphere(Vec3::ZERO, 0.5, 32, 16, shapes::PALETTE[0]),
            shapes::curved_arrow(1.6, 0.15, shapes::THREE_QUARTERS, shapes::PALETTE[3]),
            shapes::arrow_shaft(blue),
            shapes::arrow_head(blue),
            shapes::axes(Vec3::splat(2.5), 0.1),
        ],
        lines: vec![
            shapes::cuboid_edges(lo, hi),
            shapes::grid(8.0, 1.0, Color32::from_gray(120)),
        ],
    }
}

/// Where each joint of the arm is and how the link after it is turned, for joint angles in degrees.
fn joints_at(degrees: [f32; 3]) -> [(Vec3, Quat); 3] {
    let [base, shoulder, elbow] = degrees.map(f32::to_radians);
    let first = Quat::from_rotation_z(base);
    let second = first * Quat::from_rotation_y(shoulder);
    let third = second * Quat::from_rotation_y(elbow);
    let up = Vec3::Z * LENGTH;
    let at = first * up;
    [(Vec3::ZERO, first), (at, second), (at + second * up, third)]
}

fn arm(degrees: [f32; 3]) -> Vec<Part> {
    let link = |(at, turn): (Vec3, Quat)| {
        [
            Part::mesh(JOINT).at(at),
            Part::mesh(LINK).with_lines(EDGES).turned(turn).at(at),
        ]
    };
    joints_at(degrees).into_iter().flat_map(link).collect()
}

fn tip(degrees: [f32; 3]) -> Vec3 {
    let (at, turn) = joints_at(degrees)[2];
    at + turn * (Vec3::Z * LENGTH)
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        if self.play {
            let time = ui.input(|i| i.time) as f32;
            self.joints = [
                (time * 0.5).sin() * 90.0,
                (time * 0.7).sin() * 60.0,
                45.0 + (time * 0.9).sin() * 45.0,
            ];
            if let Some(poses) = &mut self.poses {
                poses.draw(time);
            }
            ui.ctx().request_repaint();
        }
        self.view.parts = Some(self.parts());
        egui::Panel::right("controls")
            .min_size(300.0)
            .show(ui, |ui| self.controls(ui));
        egui::CentralPanel::default().show(ui, |ui| self.view.show(ui));
    }
}
