//! The pipelines and the one pass that both a view and a page of cells draw with (V3D-6).

use egui_wgpu::wgpu;
use ve_gpu::GrowBuffer;

use super::list::{DrawList, Instance, Run};
use super::uploaded::{EdgeVertex, MeshVertex, Uploaded, Vertices};
use super::{COLOR, DEPTH, MSAA, Stats, Uniforms};

/// How a pipeline writes: the depth test and write, the colour blend and mask.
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

/// Colours come premultiplied by their alpha, as egui takes the picture; at an alpha of 1 it replaces.
const OVER: Option<wgpu::BlendState> = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);

/// The vertices of a mesh, or of edges, and beside them the parts.
struct Kind<'a> {
    vs: &'a str,
    fs: &'a str,
    stride: u64,
    attributes: &'a [wgpu::VertexAttribute],
}

const MESH_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Uint32];
const EDGE_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Uint32, 4 => Float32];
const PART_ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Unorm8x4, 10 => Unorm8x4];

const FACES: Kind<'_> = Kind {
    vs: "vs_mesh",
    fs: "fs_mesh",
    stride: size_of::<MeshVertex>() as u64,
    attributes: &MESH_ATTRIBUTES,
};
const EDGES: Kind<'_> = Kind {
    vs: "vs_edge",
    fs: "fs_edge",
    stride: size_of::<EdgeVertex>() as u64,
    attributes: &EDGE_ATTRIBUTES,
};
const HIDDEN_EDGES: Kind<'_> = Kind {
    vs: "vs_edge_hidden",
    fs: "fs_edge_hidden",
    ..EDGES
};

/// The attachments a pass draws into.
#[derive(Clone, Copy)]
pub(super) struct Attachments<'a> {
    pub(super) msaa: &'a wgpu::TextureView,
    pub(super) depth: &'a wgpu::TextureView,
    pub(super) resolve: &'a wgpu::TextureView,
}

/// Everything a pass needs beside a scene's vertices and its target.
pub(super) struct Pipelines {
    mesh: wgpu::RenderPipeline,
    /// Edges, visible ones: over what they lie on, and through it where their part is see-through
    edge: wgpu::RenderPipeline,
    /// See-through faces: their depth alone, then their colour where it is the nearest, then in X-ray the edges
    /// behind them
    depth: wgpu::RenderPipeline,
    faded: wgpu::RenderPipeline,
    hidden: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instances: GrowBuffer,
}

impl Pipelines {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ve_view3d"),
            source: wgpu::ShaderSource::Wgsl(include_str!("view3d.wgsl").into()),
        });
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ve_view3d uniforms"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ve_view3d"),
            layout: &bindings,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let make = |label, kind, pass| pipeline(device, &shader, &layout, label, &kind, &pass);
        Self {
            mesh: make("ve_view3d mesh", FACES, OPAQUE),
            edge: make(
                "ve_view3d edges",
                EDGES,
                Pass {
                    blend: OVER,
                    ..OPAQUE
                },
            ),
            depth: make(
                "ve_view3d see-through depth",
                FACES,
                Pass {
                    colour: wgpu::ColorWrites::empty(),
                    ..OPAQUE
                },
            ),
            faded: make(
                "ve_view3d see-through faces",
                FACES,
                Pass {
                    depth_write: false,
                    blend: OVER,
                    ..OPAQUE
                },
            ),
            // What lies behind the nearest face: the depth test turned around.
            hidden: make(
                "ve_view3d x-ray hidden edges",
                HIDDEN_EDGES,
                Pass {
                    depth_write: false,
                    compare: wgpu::CompareFunction::Greater,
                    blend: OVER,
                    ..OPAQUE
                },
            ),
            uniforms,
            bind_group,
            instances: GrowBuffer::new(device, "ve_view3d parts", wgpu::BufferUsages::VERTEX),
        }
    }

    /// Write the parts of `list` for the passes to come.
    pub(super) fn write_parts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        list: &DrawList,
        stats: &mut Stats,
    ) {
        let bytes: &[u8] = bytemuck::cast_slice(&list.instances);
        self.instances.write(device, queue, bytes);
        stats.part_bytes += bytes.len() as u64;
    }

    pub(super) fn write_uniforms(&self, queue: &wgpu::Queue, uniforms: &Uniforms) {
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(uniforms));
    }

    /// One pass over `scene` as `list`, the one written last, places it.
    pub(super) fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        to: Attachments<'_>,
        scene: &Uploaded,
        list: &DrawList,
        xray: bool,
        stats: &mut Stats,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ve_view3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to.msaa,
                depth_slice: None,
                resolve_target: Some(to.resolve),
                ops: wgpu::Operations {
                    // Transparent where there is nothing: egui shows its own background through.
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: to.depth,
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
        stats.passes += 1;
        pass.set_bind_group(0, &self.bind_group, &[]);
        let (faces, edges) = (&scene.meshes, &scene.edges);
        let mut draw = |pipeline, vertices: &Vertices, runs: &[Run]| {
            self.runs(&mut pass, pipeline, vertices, runs, stats);
        };
        let (solid, ghost) = (&list.solid, &list.ghost);
        if xray {
            // all faces fade together: only the nearest surface of the whole shows
            for pipeline in [&self.depth, &self.faded] {
                draw(pipeline, faces, &solid.meshes);
                draw(pipeline, faces, &ghost.meshes);
            }
            for pipeline in [&self.edge, &self.hidden] {
                draw(pipeline, edges, &solid.edges);
                draw(pipeline, edges, &ghost.edges);
            }
        } else {
            draw(&self.mesh, faces, &solid.meshes);
            draw(&self.edge, edges, &solid.edges);
            draw(&self.depth, faces, &ghost.meshes);
            draw(&self.faded, faces, &ghost.meshes);
            draw(&self.edge, edges, &ghost.edges);
        }
    }

    fn runs(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        vertices: &Vertices,
        runs: &[Run],
        stats: &mut Stats,
    ) {
        let Some(buffer) = vertices.buffer.as_ref().filter(|_| !runs.is_empty()) else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        for run in runs {
            let range = vertices.range(run.item);
            if range.is_empty() {
                continue;
            }
            // The buffer is bound from the run's first part on: WebGL2 has no first instance to draw from.
            let stride = size_of::<Instance>() as u64;
            let (from, to) = (run.instances.start, run.instances.end);
            let parts = self.instances.buffer();
            pass.set_vertex_buffer(
                1,
                parts.slice(u64::from(from) * stride..u64::from(to) * stride),
            );
            pass.draw(range, 0..to - from);
            stats.draws += 1;
        }
    }
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &str,
    kind: &Kind<'_>,
    pass: &Pass,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(kind.vs),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: kind.stride,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: kind.attributes,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &PART_ATTRIBUTES,
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(kind.fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR,
                blend: pass.blend,
                write_mask: pass.colour,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(pass.depth_write),
            depth_compare: Some(pass.compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: MSAA,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}
