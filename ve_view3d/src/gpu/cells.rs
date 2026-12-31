//! Many small pictures of one model, each in another pose, drawn in one pass into a page of cells (V3D-7).

use std::fmt;
use std::sync::{Arc, Weak};

use egui::mutex::RwLock;
use egui::{Rect, pos2, vec2};
use egui_wgpu::{RenderState, Renderer, wgpu};
use glam::{Quat, Vec3};

use super::pipelines::Pipelines;
use super::target::{Target, texture};
use super::{COLOR, DrawList, Stats, Uniforms};
use crate::camera::Camera;
use crate::model::Model;
use crate::part::{Part, Tint};
use crate::scene::Bounds;

/// A page's width and height in pixels.
const PAGE_SIDE: u32 = 1024;
/// The smallest cell: below, a model is a smudge.
const CELL_MIN: u32 = 8;
/// Pixels kept clear along a cell's border beside the edges' own width, so a smooth sampler takes nothing from the
/// next cell.
const BORDER: f32 = 1.0;

/// One pose of the model in one cell of a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// Which cell: from the left, then down, below [`CellPage::slots`].
    pub slot: u32,
    /// How the model is turned about [`Model::pivot`]. One of length 0 or with a value that is not finite leaves the
    /// cell empty.
    pub turn: Quat,
    /// A colour over the model's own.
    pub tint: Option<Tint>,
    /// 1 is solid, 0 leaves the cell empty.
    pub opacity: f32,
}

impl Cell {
    /// The model turned by `turn` in cell `slot`, solid, in its own colours.
    pub fn new(slot: u32, turn: Quat) -> Self {
        Self {
            slot,
            turn,
            tint: None,
            opacity: 1.0,
        }
    }
}

/// How every cell of a draw is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellLook {
    /// Its rotation, projection and field of view count. Where it looks at and from how far follows from the model:
    /// the sphere around it fills the cell, so no turn takes it out.
    pub camera: Camera,
    /// Pixels per point, for the width of edges.
    pub pixels_per_point: f32,
}

impl CellLook {
    /// The camera that looks at `model` in a cell of `side` pixels. A view of that size through it shows the same.
    pub fn camera_for(&self, model: &Model, side: u32) -> Camera {
        let mut camera = self.camera;
        let widest = model.scene().lines.iter().map(|l| l.width);
        let widest = widest.fold(0.0, f32::max) * self.pixels_per_point;
        let side = side as f32;
        // an edge reaches half its width past its ends, to the side as well
        let clear = (BORDER + widest).min(side * 0.25);
        let radius = model.reach().max(1e-4) * side / (side - 2.0 * clear);
        camera.fit_sphere(model.pivot(), radius, 1.0);
        camera
    }
}

/// Why cells were not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellError {
    /// The page has no such cell.
    NoSlot {
        /// The cell asked for.
        slot: u32,
        /// How many the page has.
        slots: u32,
    },
    /// The page is on another graphics device.
    OtherDevice,
}

impl fmt::Display for CellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSlot { slot, slots } => write!(f, "cell {slot} of a page of {slots}"),
            Self::OtherDevice => f.write_str("the page is on another graphics device"),
        }
    }
}

impl std::error::Error for CellError {}

/// A page of finished pictures, 1024 pixels a side, 4 MB. Its cells keep what was drawn into them until they are
/// drawn again.
pub struct CellPage {
    instance: wgpu::Instance,
    device: wgpu::Device,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    cell: u32,
    /// Every egui renderer that shows it, and by which id.
    shown: Vec<(Weak<RwLock<Renderer>>, egui::TextureId)>,
}

impl fmt::Debug for CellPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CellPage")
            .field("cell", &self.cell)
            .field("slots", &self.slots())
            .finish_non_exhaustive()
    }
}

impl CellPage {
    fn per_row(&self) -> u32 {
        PAGE_SIDE / self.cell
    }

    /// How many cells it has.
    pub fn slots(&self) -> u32 {
        self.per_row() * self.per_row()
    }

    /// A cell's width and height in pixels.
    pub fn cell_side(&self) -> u32 {
        self.cell
    }

    /// The left upper pixel of cell `slot`.
    fn origin(&self, slot: u32) -> [u32; 2] {
        [slot % self.per_row(), slot / self.per_row()].map(|i| i * self.cell)
    }

    /// Where cell `slot` is in the texture, from 0 to 1.
    pub fn uv(&self, slot: u32) -> Rect {
        let [x, y] = self.origin(slot).map(|p| p as f32);
        let side = self.cell as f32;
        let min = pos2(x, y) / PAGE_SIDE as f32;
        Rect::from_min_size(min, vec2(side, side) / PAGE_SIDE as f32)
    }

    /// The texture, for an app's own pass: gamma-encoded RGBA, premultiplied, transparent where there is nothing.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// The page's texture in the egui renderer of `render_state`, freed with the page. Each window with a renderer of
    /// its own has another. `None`: the window is on another graphics device.
    pub fn texture_in(&mut self, render_state: &RenderState) -> Option<egui::TextureId> {
        if self.instance != render_state.instance || self.device != render_state.device {
            return None;
        }
        self.shown
            .retain(|(renderer, _)| renderer.strong_count() > 0);
        let here = Arc::as_ptr(&render_state.renderer);
        if let Some((_, id)) = self.shown.iter().find(|(r, _)| r.as_ptr() == here) {
            return Some(*id);
        }
        let id = render_state.renderer.write().register_native_texture(
            &self.device,
            &self.view,
            wgpu::FilterMode::Linear,
        );
        self.shown
            .push((Arc::downgrade(&render_state.renderer), id));
        Some(id)
    }
}

impl Drop for CellPage {
    fn drop(&mut self) {
        for (renderer, id) in self.shown.drain(..) {
            if let Some(renderer) = renderer.upgrade() {
                renderer.write().free_texture(&id);
            }
        }
    }
}

/// Draws models into pages of small cells: as many poses as a page has cells in one pass.
///
/// One serves every page and every window on its graphics device. The antialiased page it draws in, its depth and
/// the picture they give take 38 MB, made at the first draw.
pub struct Cells {
    instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Pipelines,
    scratch: Option<Target>,
    stats: Stats,
}

impl fmt::Debug for Cells {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cells")
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl Cells {
    /// On the graphics device of `render_state`.
    pub fn new(render_state: &RenderState) -> Self {
        Self {
            instance: render_state.instance.clone(),
            pipelines: Pipelines::new(&render_state.device),
            device: render_state.device.clone(),
            queue: render_state.queue.clone(),
            scratch: None,
            stats: Stats::default(),
        }
    }

    /// An empty page of cells `side` pixels wide and high, 8 to 1024: 64 of 128 pixels.
    pub fn page(&self, side: u32) -> CellPage {
        let texture = texture(
            &self.device,
            "ve_view3d cells",
            [PAGE_SIDE; 2],
            COLOR,
            1,
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
        );
        CellPage {
            instance: self.instance.clone(),
            device: self.device.clone(),
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            texture,
            cell: side.clamp(CELL_MIN, PAGE_SIDE),
            shown: Vec::new(),
        }
    }

    /// Draw `model` once for each of `cells`, all in one pass, over what those cells of `page` held. The others keep
    /// their pictures. Without cells it does nothing.
    ///
    /// # Errors
    ///
    /// With nothing drawn: [`CellError::NoSlot`] for a cell the page does not have, [`CellError::OtherDevice`] for a
    /// page of another device's `Cells`.
    pub fn draw(
        &mut self,
        page: &CellPage,
        model: &Model,
        look: &CellLook,
        cells: &[Cell],
    ) -> Result<(), CellError> {
        if self.instance != page.instance || self.device != page.device {
            return Err(CellError::OtherDevice);
        }
        let slots = page.slots();
        if let Some(cell) = cells.iter().find(|c| c.slot >= slots) {
            let slot = cell.slot;
            return Err(CellError::NoSlot { slot, slots });
        }
        if cells.is_empty() {
            return Ok(());
        }
        let (scene, bytes) = model.on(&self.instance, &self.device);
        self.stats.uploaded(bytes);
        let list = DrawList::poses(cells.iter().filter_map(|cell| {
            let part = Part {
                tint: cell.tint,
                opacity: cell.opacity,
                ..Part::default()
            };
            let at = part.turned_about(cell.turn, model.pivot()).placement()?;
            Some((at, clip_cell(page, cell.slot), cell.tint, cell.opacity))
        }));
        self.pipelines
            .write_parts(&self.device, &self.queue, &list, &mut self.stats);
        self.pipelines
            .write_uniforms(&self.queue, &uniforms(model, look, page.cell));
        let scratch = self
            .scratch
            .get_or_insert_with(|| Target::new(&self.device, [PAGE_SIDE; 2]));
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ve_view3d cells"),
            });
        let to = scratch.attachments();
        self.pipelines
            .draw(&mut encoder, to, &scene, &list, false, &mut self.stats);
        // The pass resolves a whole page, so it goes into one of its own first and the cells drawn are copied.
        for cell in cells {
            copy(&mut encoder, scratch.resolve.texture(), page, cell.slot);
        }
        self.queue.submit([encoder.finish()]);
        Ok(())
    }

    /// Let the 38 MB go that drawing takes; the next draw makes them again. The pages stay.
    pub fn trim(&mut self) {
        self.scratch = None;
    }

    /// What it gave to the GPU so far.
    pub fn stats(&self) -> Stats {
        self.stats
    }
}

/// Scale and offset that put the whole of clip space into cell `slot`.
fn clip_cell(page: &CellPage, slot: u32) -> [f32; 4] {
    let uv = page.uv(slot);
    let middle = uv.center();
    [
        uv.width(),
        uv.height(),
        middle.x * 2.0 - 1.0,
        1.0 - middle.y * 2.0,
    ]
}

fn uniforms(model: &Model, look: &CellLook, side: u32) -> Uniforms {
    let camera = look.camera_for(model, side);
    let cube = Vec3::splat(model.reach().max(1e-4));
    let around = Bounds {
        min: model.pivot() - cube,
        max: model.pivot() + cube,
    };
    let square = Rect::from_min_size(egui::Pos2::ZERO, vec2(side as f32, side as f32));
    let page = [PAGE_SIDE as f32; 2];
    Uniforms::of(
        &camera.projector(square, &around),
        page,
        look.pixels_per_point,
    )
}

fn copy(encoder: &mut wgpu::CommandEncoder, from: &wgpu::Texture, page: &CellPage, slot: u32) {
    let [x, y] = page.origin(slot);
    let at = |texture| wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d { x, y, z: 0 },
        aspect: wgpu::TextureAspect::All,
    };
    encoder.copy_texture_to_texture(
        at(from),
        at(&page.texture),
        wgpu::Extent3d {
            width: page.cell,
            height: page.cell,
            depth_or_array_layers: 1,
        },
    );
}
