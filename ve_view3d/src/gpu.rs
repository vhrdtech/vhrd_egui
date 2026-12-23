//! The GPU side: pipelines, the scene's buffers, the offscreen target with depth and 4x MSAA, and its egui
//! texture (V3D-1).
//!
//! The view renders into a texture of its own instead of a paint callback because egui's render pass has no depth
//! buffer, which faces need. One render per changed frame, submitted from `ui()` before egui's own submit, so
//! egui samples the finished picture.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use egui::Color32;
use egui_wgpu::wgpu;
use glam::Vec3;

use ve_gpu::GrowBuffer;

use crate::scene::Scene;

/// The colour format of the target: egui's own, gamma-encoded bytes sampled as is (egui 0.36 textures are not
/// sRGB-aware). The shader shades in linear light and encodes at the end; the MSAA resolve averages encoded values,
/// as egui's own blending does.
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Multisampling of the offscreen target.
pub const MSAA: u32 = 4;
/// Edge keys have this bit set, face keys not; 0 is "none".
pub const EDGE_BIT: u32 = 0x8000_0000;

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

/// Up to this many selected items are highlighted.
pub const MAX_SELECTED: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeshVertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [u8; 4],
    key: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct EdgeInstance {
    a: [f32; 3],
    b: [f32; 3],
    color: [u8; 4],
    key: u32,
    width: f32,
}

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

/// The offscreen target of one size.
struct Target {
    size: [u32; 2],
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolve: wgpu::TextureView,
}

/// The GPU state of one view.
pub struct Gpu {
    /// Whose device it is: wgpu tells devices apart only within one instance.
    instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Arc<egui::mutex::RwLock<egui_wgpu::Renderer>>,
    mesh_pipeline: wgpu::RenderPipeline,
    edge_pipeline: wgpu::RenderPipeline,
    /// X-ray: the faces' depth alone, then the faces faded where it is the nearest, then the edges behind them
    depth_pipeline: wgpu::RenderPipeline,
    faded_pipeline: wgpu::RenderPipeline,
    hidden_pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    meshes: (GrowBuffer, u32),
    edges: (GrowBuffer, u32),
    target: Option<Target>,
    texture: Option<egui::TextureId>,
    max_size: u32,
}

impl Gpu {
    pub fn new(rs: &egui_wgpu::RenderState) -> Self {
        let device = rs.device.clone();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ve_view3d"),
            source: wgpu::ShaderSource::Wgsl(include_str!("view3d.wgsl").into()),
        });
        let layout_bg = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ve_view3d"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ve_view3d"),
            bind_group_layouts: &[Some(&layout_bg)],
            immediate_size: 0,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ve_view3d uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ve_view3d"),
            layout: &layout_bg,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let depth = |write, compare| {
            Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };
        /// How a pipeline writes: the depth test and write, the colour blend and mask
        struct Pass {
            depth_write: bool,
            compare: wgpu::CompareFunction,
            blend: Option<wgpu::BlendState>,
            colour: wgpu::ColorWrites,
        }
        const OPAQUE: Pass = Pass {
            depth_write: true,
            compare: wgpu::CompareFunction::LessEqual,
            blend: None,
            colour: wgpu::ColorWrites::ALL,
        };
        let pipeline =
            |label, vs, fs, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], pass: Pass| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers,
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: COLOR,
                            blend: pass.blend,
                            write_mask: pass.colour,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: depth(pass.depth_write, pass.compare),
                    multisample: wgpu::MultisampleState {
                        count: MSAA,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
            };
        let mesh_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<MeshVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Uint32],
        })];
        let edge_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<EdgeInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Uint32, 4 => Float32],
        })];
        let mesh_pipeline = pipeline("ve_view3d mesh", "vs_mesh", "fs_mesh", &mesh_layout, OPAQUE);
        let edge_pipeline = pipeline(
            "ve_view3d edges",
            "vs_edge",
            "fs_edge",
            &edge_layout,
            OPAQUE,
        );
        let depth_pipeline = pipeline(
            "ve_view3d x-ray depth",
            "vs_mesh",
            "fs_mesh",
            &mesh_layout,
            Pass {
                colour: wgpu::ColorWrites::empty(),
                ..OPAQUE
            },
        );
        // The faces' colour is premultiplied by their alpha, as egui takes the picture.
        let faded_pipeline = pipeline(
            "ve_view3d x-ray faces",
            "vs_mesh",
            "fs_mesh",
            &mesh_layout,
            Pass {
                depth_write: false,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                ..OPAQUE
            },
        );
        // What lies behind the nearest face: the depth test turned around.
        let hidden_pipeline = pipeline(
            "ve_view3d x-ray hidden edges",
            "vs_edge_hidden",
            "fs_edge_hidden",
            &edge_layout,
            Pass {
                depth_write: false,
                compare: wgpu::CompareFunction::Greater,
                ..OPAQUE
            },
        );
        let meshes = GrowBuffer::new(&device, "ve_view3d mesh", wgpu::BufferUsages::VERTEX);
        let edges = GrowBuffer::new(&device, "ve_view3d edges", wgpu::BufferUsages::VERTEX);
        Self {
            max_size: device.limits().max_texture_dimension_2d,
            instance: rs.instance.clone(),
            device,
            queue: rs.queue.clone(),
            renderer: rs.renderer.clone(),
            mesh_pipeline,
            edge_pipeline,
            depth_pipeline,
            faded_pipeline,
            hidden_pipeline,
            uniforms,
            bind_group,
            meshes: (meshes, 0),
            edges: (edges, 0),
            target: None,
            texture: None,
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

    /// Upload a scene's meshes (flattened to one vertex per corner, carrying its face's key and colour) and edges.
    pub fn upload(&mut self, scene: &Scene, keys: &Keys) {
        let mut verts = Vec::with_capacity(scene.triangle_count() * 3);
        for (mi, mesh) in scene.meshes.iter().enumerate() {
            for (ti, t) in mesh.triangles.iter().enumerate() {
                let Some(c) = mesh.corners(ti) else { continue };
                let face = mesh.face(ti);
                let key = keys.face(mi, face);
                let color = mesh.color(face).to_srgba_unmultiplied();
                let flat = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Z);
                for k in 0..3 {
                    let normal = mesh.normals.get(t[k] as usize).copied().unwrap_or(flat);
                    verts.push(MeshVertex {
                        position: c[k].to_array(),
                        normal: normal.to_array(),
                        color,
                        key,
                    });
                }
            }
        }
        let mut edges = Vec::new();
        for (si, set) in scene.lines.iter().enumerate() {
            let color = set.color.to_srgba_unmultiplied();
            for (e, a, b) in set.segments() {
                edges.push(EdgeInstance {
                    a: a.to_array(),
                    b: b.to_array(),
                    color,
                    key: keys.edge(si, e),
                    width: set.width,
                });
            }
        }
        self.meshes.1 = verts.len() as u32;
        self.meshes
            .0
            .write(&self.device, &self.queue, bytemuck::cast_slice(&verts));
        self.edges.1 = edges.len() as u32;
        self.edges
            .0
            .write(&self.device, &self.queue, bytemuck::cast_slice(&edges));
    }

    /// Render the scene into a target of `size` pixels and return the egui texture showing it.
    pub fn render(&mut self, size: [u32; 2], uniforms: &Uniforms) -> egui::TextureId {
        let size = [
            size[0].clamp(1, self.max_size),
            size[1].clamp(1, self.max_size),
        ];
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            self.resize(size);
        }
        let Some(target) = &self.target else {
            return egui::TextureId::default();
        };
        self.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(uniforms));
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ve_view3d"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ve_view3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.msaa,
                    depth_slice: None,
                    resolve_target: Some(&target.resolve),
                    ops: wgpu::Operations {
                        // Transparent where there is nothing: egui shows its own background through.
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            let xray = uniforms.xray[0] < 1.0;
            if let (buf, n @ 1..) = &self.meshes {
                pass.set_vertex_buffer(
                    0,
                    buf.buffer()
                        .slice(..u64::from(*n) * size_of::<MeshVertex>() as u64),
                );
                if xray {
                    pass.set_pipeline(&self.depth_pipeline);
                    pass.draw(0..*n, 0..1);
                    pass.set_pipeline(&self.faded_pipeline);
                } else {
                    pass.set_pipeline(&self.mesh_pipeline);
                }
                pass.draw(0..*n, 0..1);
            }
            if let (buf, n @ 1..) = &self.edges {
                pass.set_vertex_buffer(
                    0,
                    buf.buffer()
                        .slice(..u64::from(*n) * size_of::<EdgeInstance>() as u64),
                );
                pass.set_pipeline(&self.edge_pipeline);
                pass.draw(0..6, 0..*n);
                if xray {
                    pass.set_pipeline(&self.hidden_pipeline);
                    pass.draw(0..6, 0..*n);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
        self.texture.unwrap_or_default()
    }

    /// The picture rendered last (gamma-encoded RGBA, transparent where there is nothing, colour premultiplied by
    /// coverage at the edges), for an app's own pass to sample.
    pub fn picture(&self) -> Option<wgpu::TextureView> {
        self.target.as_ref().map(|t| t.resolve.clone())
    }

    fn resize(&mut self, size: [u32; 2]) {
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = |label, format, samples, usage, view_formats: &[wgpu::TextureFormat]| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats,
            })
        };
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let picture = texture(
            "ve_view3d picture",
            COLOR,
            1,
            attach | wgpu::TextureUsages::TEXTURE_BINDING,
            &[],
        );
        let target = Target {
            size,
            msaa: view(&texture("ve_view3d msaa", COLOR, MSAA, attach, &[])),
            depth: view(&texture("ve_view3d depth", DEPTH, MSAA, attach, &[])),
            resolve: view(&picture),
        };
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
