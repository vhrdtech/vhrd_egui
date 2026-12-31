//! The GPU side: pipelines, a scene's buffers, the parts as instances, the offscreen target with depth and 4x MSAA,
//! and its egui texture (V3D-1, V3D-6).
//!
//! The view renders into a texture of its own instead of a paint callback because egui's render pass has no depth
//! buffer, which faces need. One render per changed frame, submitted from `ui()` before egui's own submit, so
//! egui samples the finished picture.

mod cells;
mod list;
mod pipelines;
mod target;
mod uploaded;

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use egui::Color32;
use egui_wgpu::wgpu;

use crate::camera::Projector;
use crate::model::Model;
use crate::scene::Scene;

pub use cells::{Cell, CellError, CellLook, CellPage, Cells};
pub(crate) use list::{DrawList, Lit};
use pipelines::Pipelines;
use target::Target;
pub(crate) use uploaded::Uploaded;

/// The colour format of the target: egui's own, gamma-encoded bytes sampled as is (egui 0.38 textures are not
/// sRGB-aware). The shader shades in linear light and encodes at the end; the MSAA resolve averages encoded values,
/// as egui's own blending does.
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Multisampling of the offscreen target.
pub const MSAA: u32 = 4;
/// Edge keys have this bit set, face keys not; 0 is "none".
pub const EDGE_BIT: u32 = 0x8000_0000;

/// What was given to the GPU so far, for tests and an app's own numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Times a scene's triangles and edges were uploaded: once per device, however its parts move.
    pub uploads: u64,
    /// Bytes of triangles and edges uploaded.
    pub scene_bytes: u64,
    /// Bytes of parts and cells written: 72 for each mesh or line set of a part, each time one of them changed.
    pub part_bytes: u64,
    /// Render passes.
    pub passes: u64,
    /// Draw calls.
    pub draws: u64,
}

impl Stats {
    fn uploaded(&mut self, bytes: Option<u64>) {
        if let Some(bytes) = bytes {
            self.uploads += 1;
            self.scene_bytes += bytes;
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Uniforms {
    pub view_proj: [[f32; 4]; 4],
    pub eye: [f32; 4],
    pub forward: [f32; 4],
    pub viewport: [f32; 4],
    pub hover: [u32; 4],
    pub selected: [[u32; 4]; 4],
    pub hover_color: [f32; 4],
    pub select_color: [f32; 4],
    /// X-ray (V3D-4): the faces' alpha (1: opaque, no X-ray), a hidden edge's width over a visible one's, the dash
    /// and the gap in pixels (dash 0: solid).
    pub xray: [f32; 4],
}

impl Uniforms {
    /// Seen through `projector` in a target of `size` pixels, nothing lit up and no X-ray.
    pub(crate) fn of(projector: &Projector, size: [f32; 2], pixels_per_point: f32) -> Self {
        let orthographic = if projector.orthographic { 1.0 } else { 0.0 };
        Self {
            view_proj: projector.view_proj.to_cols_array_2d(),
            eye: projector.eye.extend(orthographic).to_array(),
            forward: projector.forward.extend(0.0).to_array(),
            viewport: [size[0], size[1], pixels_per_point, 0.0],
            hover: [0; 4],
            selected: [[0; 4]; 4],
            hover_color: [0.0; 4],
            select_color: [0.0; 4],
            xray: [1.0, 1.0, 0.0, 0.0],
        }
    }
}

/// Up to this many selected items are highlighted.
pub const MAX_SELECTED: usize = 16;

/// The keys of a scene: face `f` of mesh `m` is `face_base[m] + f + 1`, edge `e` of set `s` is
/// `EDGE_BIT | (edge_base[s] + e + 1)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keys {
    face_base: Vec<u32>,
    edge_base: Vec<u32>,
}

impl Keys {
    pub fn new(scene: &Scene) -> Self {
        let mut acc = 0u32;
        let face_base = scene
            .meshes
            .iter()
            .map(|m| {
                let b = acc;
                acc = acc.saturating_add(m.face_count() as u32);
                b
            })
            .collect();
        let mut acc = 0u32;
        let edge_base = scene
            .lines
            .iter()
            .map(|l| {
                let b = acc;
                acc = acc.saturating_add(l.polylines.len() as u32);
                b
            })
            .collect();
        Self {
            face_base,
            edge_base,
        }
    }

    pub fn face(&self, mesh: usize, face: u32) -> u32 {
        self.face_base
            .get(mesh)
            .map_or(0, |b| (b + face + 1) & !EDGE_BIT)
    }

    pub fn edge(&self, set: usize, edge: usize) -> u32 {
        self.edge_base
            .get(set)
            .map_or(0, |b| EDGE_BIT | ((b + edge as u32 + 1) & !EDGE_BIT))
    }
}

/// The GPU state of one view.
pub struct Gpu {
    /// Whose device it is: wgpu tells devices apart only within one instance.
    instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Arc<egui::mutex::RwLock<egui_wgpu::Renderer>>,
    pipelines: Pipelines,
    scene: Option<Arc<Uploaded>>,
    /// The parts written last.
    list: DrawList,
    target: Option<Target>,
    texture: Option<egui::TextureId>,
    max_size: u32,
    pub(crate) stats: Stats,
}

impl Gpu {
    pub fn new(rs: &egui_wgpu::RenderState) -> Self {
        let device = rs.device.clone();
        Self {
            max_size: device.limits().max_texture_dimension_2d,
            instance: rs.instance.clone(),
            pipelines: Pipelines::new(&device),
            device,
            queue: rs.queue.clone(),
            renderer: rs.renderer.clone(),
            scene: None,
            list: DrawList::default(),
            target: None,
            texture: None,
            stats: Stats::default(),
        }
    }

    /// Whether egui's renderer in `rs` is the one that shows the picture.
    pub fn is_in(&self, rs: &egui_wgpu::RenderState) -> bool {
        Arc::ptr_eq(&self.renderer, &rs.renderer)
    }

    /// Shows the picture in another window's renderer: its texture goes from the old one to the new one. `false`,
    /// with nothing done: the window is on another device, where none of this exists.
    pub fn move_to(&mut self, rs: &egui_wgpu::RenderState) -> bool {
        if self.instance != rs.instance || self.device != rs.device {
            return false;
        }
        self.free_texture();
        self.renderer = Arc::clone(&rs.renderer);
        self.texture = self.target.as_ref().map(|target| {
            self.renderer.write().register_native_texture(
                &self.device,
                &target.resolve,
                wgpu::FilterMode::Linear,
            )
        });
        true
    }

    /// The texture egui shows the picture by, `None` before the first [`Self::render`].
    pub fn texture(&self) -> Option<egui::TextureId> {
        self.texture
    }

    fn free_texture(&mut self) {
        if let Some(id) = self.texture.take() {
            self.renderer.write().free_texture(&id);
        }
    }

    /// Draw `model` from now on, uploading it unless it is on this device already.
    pub fn set_model(&mut self, model: &Model) {
        let (scene, bytes) = model.on(&self.instance, &self.device);
        self.stats.uploaded(bytes);
        self.scene = Some(scene);
    }

    /// Place the parts; `false`, with nothing written, when they are where they were.
    pub fn set_parts(&mut self, list: DrawList) -> bool {
        if self.list == list {
            return false;
        }
        self.pipelines
            .write_parts(&self.device, &self.queue, &list, &mut self.stats);
        self.list = list;
        true
    }

    /// Render the scene into a target of `size` pixels and return the egui texture showing it.
    pub fn render(&mut self, size: [u32; 2], uniforms: &Uniforms) -> egui::TextureId {
        let size = size.map(|s| s.clamp(1, self.max_size));
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            self.resize(size);
        }
        let (Some(target), Some(scene)) = (&self.target, &self.scene) else {
            return egui::TextureId::default();
        };
        self.pipelines.write_uniforms(&self.queue, uniforms);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ve_view3d"),
            });
        self.pipelines.draw(
            &mut encoder,
            target.attachments(),
            scene,
            &self.list,
            uniforms.xray[0] < 1.0,
            &mut self.stats,
        );
        self.queue.submit([encoder.finish()]);
        self.texture.unwrap_or_default()
    }

    /// The picture rendered last (gamma-encoded RGBA, transparent where there is nothing, colour premultiplied by
    /// coverage at the edges), for an app's own pass to sample.
    pub fn picture(&self) -> Option<wgpu::TextureView> {
        self.target.as_ref().map(|t| t.resolve.clone())
    }

    fn resize(&mut self, size: [u32; 2]) {
        let target = Target::new(&self.device, size);
        let mut renderer = self.renderer.write();
        match self.texture {
            Some(id) => renderer.update_egui_texture_from_wgpu_texture(
                &self.device,
                &target.resolve,
                wgpu::FilterMode::Linear,
                id,
            ),
            None => {
                self.texture = Some(renderer.register_native_texture(
                    &self.device,
                    &target.resolve,
                    wgpu::FilterMode::Linear,
                ))
            }
        }
        self.target = Some(target);
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.free_texture();
    }
}

/// A colour as linear RGBA for the uniforms.
pub fn linear(c: Color32) -> [f32; 4] {
    egui::Rgba::from(c).to_array()
}
