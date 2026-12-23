//! The GPU side of [`Batch`](crate::Batch): pipelines and buffers kept in egui_wgpu's callback resources, the
//! frame's batches packed into one write per buffer, and the draws of each batch in egui's render pass.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::mutex::Mutex;
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};

use crate::batch::columns::{COLUMN_BYTES, RUN_BYTES};
use crate::batch::shapes::SHAPE_BYTES;
use crate::batch::{Item, Placed, Run, Shared};
use crate::plumbing::{COMMON_WGSL, GrowBuffer, ScreenUniform, Target};
#[cfg(not(target_arch = "wasm32"))]
use ve_basics::trim::TrimLevel;

const SHAPES_WGSL: &str = include_str!("shaders/shapes.wgsl");
const COLUMNS_WGSL: &str = include_str!("shaders/columns.wgsl");

/// What the batches of the last frame drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Batches painted.
    pub batches: usize,
    /// Shapes in them.
    pub shapes: usize,
    /// Columns in their runs, the edges' copies and band pixels included.
    pub columns: usize,
    /// Runs of columns.
    pub runs: usize,
    /// Draw calls.
    pub draws: usize,
    /// Bytes written to the GPU.
    pub upload_bytes: u64,
    /// Allocations of the callbacks' own CPU work (prepare and packing), with the feature `alloc-count` and
    /// `ve_alloc_count::CountingAlloc` installed; `None` otherwise.
    pub allocations: Option<u64>,
}

/// The CPU copies of the frame's buffers, kept to be reused.
#[derive(Default)]
struct Staging {
    shapes: Vec<u8>,
    columns: Vec<u8>,
    runs: Vec<u8>,
    moves: Vec<u8>,
}

/// The number of the next renderer. One count for all windows, whose batches go from one renderer to another.
static NEXT_RENDERER: AtomicU64 = AtomicU64::new(0);

/// Bytes of one paint's offset as the shaders read it (`Moved`): a vec4, its first two the offset in points.
const MOVE_BYTES: u64 = 16;

/// Pipelines, buffers and the frame's queue of batches, in egui_wgpu's callback resources.
pub(crate) struct Renderer {
    target: Target,
    screen: ScreenUniform,
    shapes_pipe: wgpu::RenderPipeline,
    band_pipe: wgpu::RenderPipeline,
    mean_pipe: wgpu::RenderPipeline,
    edge_max_pipe: wgpu::RenderPipeline,
    edge_min_pipe: wgpu::RenderPipeline,
    run_layout: wgpu::BindGroupLayout,
    run_group: wgpu::BindGroup,
    run_stride: u64,
    move_layout: wgpu::BindGroupLayout,
    move_group: wgpu::BindGroup,
    /// Bytes between two offsets in the moves buffer: the device's uniform offset alignment.
    move_stride: u64,
    shapes: GrowBuffer,
    columns: GrowBuffer,
    runs: GrowBuffer,
    /// The offsets of the frame's moved paints, slot 0 all zero for every plain paint.
    moves: GrowBuffer,
    staging: Staging,
    /// The batches queued since the last upload.
    pending: Vec<Arc<Mutex<Shared>>>,
    /// This renderer among those of all windows.
    id: u64,
    /// The frame being prepared or drawn, counted by each renderer for itself.
    frame: u64,
    /// The frame's batches are on the GPU; the next prepare starts a new frame.
    uploaded: bool,
    stats: FrameStats,
    last_stats: FrameStats,
    /// Keeps the renderer listed in the trim registry while it lives.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) trim: Option<Arc<crate::trim::GpuTrim>>,
}

fn instances(stride: u64, attributes: &[wgpu::VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: stride,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes,
    }
}

fn run_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    slot_group(device, ("ve_gpu runs", layout), buffer, RUN_BYTES)
}

fn move_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    slot_group(device, ("ve_gpu moves", layout), buffer, MOVE_BYTES)
}

/// A bind group on one `size` bytes slot of `buffer`, picked by a dynamic offset.
fn slot_group(
    device: &wgpu::Device,
    (label, layout): (&str, &wgpu::BindGroupLayout),
    buffer: &wgpu::Buffer,
    size: u64,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: wgpu::BufferSize::new(size),
            }),
        }],
    })
}

/// The layout of one uniform slot of `size` bytes picked by a dynamic offset.
fn slot_layout(device: &wgpu::Device, label: &str, size: u64) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        }],
    })
}

/// Allocations so far, when counted.
fn allocations() -> Option<u64> {
    #[cfg(feature = "alloc-count")]
    {
        ve_alloc_count::totals().map(|(n, _)| n)
    }
    #[cfg(not(feature = "alloc-count"))]
    {
        None
    }
}

impl Renderer {
    pub(crate) fn new(device: &wgpu::Device, target: Target) -> Self {
        let screen = ScreenUniform::new(device);
        let module = |label: &str, body: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(format!("{COMMON_WGSL}\n{body}").into()),
            })
        };
        let shapes_module = module("ve_gpu shapes", SHAPES_WGSL);
        let columns_module = module("ve_gpu columns", COLUMNS_WGSL);
        let run_layout = slot_layout(device, "ve_gpu runs", RUN_BYTES);
        let move_layout = slot_layout(device, "ve_gpu moves", MOVE_BYTES);
        let shapes_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ve_gpu shapes"),
            bind_group_layouts: &[Some(screen.layout()), Some(&move_layout)],
            immediate_size: 0,
        });
        let columns_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ve_gpu columns"),
            bind_group_layouts: &[Some(screen.layout()), Some(&run_layout), Some(&move_layout)],
            immediate_size: 0,
        });
        let pipe = |label: &str,
                    layout: &wgpu::PipelineLayout,
                    module: &wgpu::ShaderModule,
                    (vs, fs): (&str, &str),
                    buffers: &[Option<wgpu::VertexBufferLayout<'_>>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: target.depth_stencil(),
                multisample: target.multisample(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(target.color_target())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shape_attrs =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32x4];
        let col = [
            wgpu::vertex_attr_array![0 => Float32x4],
            wgpu::vertex_attr_array![1 => Float32x4],
            wgpu::vertex_attr_array![2 => Float32x4],
            wgpu::vertex_attr_array![3 => Float32x4],
        ];
        let shapes_pipe = pipe(
            "ve_gpu shapes",
            &shapes_layout,
            &shapes_module,
            ("vs_shape", "fs_shape"),
            &[Some(instances(SHAPE_BYTES, &shape_attrs))],
        );
        let band_pipe = pipe(
            "ve_gpu bands",
            &columns_layout,
            &columns_module,
            ("vs_band", "fs_band"),
            &[Some(instances(COLUMN_BYTES, &col[0]))],
        );
        let mean_pipe = pipe(
            "ve_gpu means",
            &columns_layout,
            &columns_module,
            ("vs_mean", "fs_mean"),
            &[
                Some(instances(COLUMN_BYTES, &col[0])),
                Some(instances(COLUMN_BYTES, &col[1])),
            ],
        );
        // a piece of an edge with the columns before and after it, for its joins
        let four = col.each_ref().map(|a| Some(instances(COLUMN_BYTES, a)));
        let edge_max_pipe = pipe(
            "ve_gpu edges max",
            &columns_layout,
            &columns_module,
            ("vs_edge_max", "fs_edge"),
            &four,
        );
        let edge_min_pipe = pipe(
            "ve_gpu edges min",
            &columns_layout,
            &columns_module,
            ("vs_edge_min", "fs_edge"),
            &four,
        );
        let runs = GrowBuffer::new(device, "ve_gpu runs", wgpu::BufferUsages::UNIFORM);
        let run_group = run_group(device, &run_layout, runs.buffer());
        let moves = GrowBuffer::new(device, "ve_gpu moves", wgpu::BufferUsages::UNIFORM);
        let move_group = move_group(device, &move_layout, moves.buffer());
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        Self {
            target,
            screen,
            shapes_pipe,
            band_pipe,
            mean_pipe,
            edge_max_pipe,
            edge_min_pipe,
            run_stride: align.max(RUN_BYTES),
            run_layout,
            run_group,
            move_stride: align.max(MOVE_BYTES),
            move_layout,
            move_group,
            shapes: GrowBuffer::new(device, "ve_gpu shapes", wgpu::BufferUsages::VERTEX),
            columns: GrowBuffer::new(device, "ve_gpu columns", wgpu::BufferUsages::VERTEX),
            runs,
            moves,
            staging: Staging::default(),
            pending: Vec::new(),
            id: NEXT_RENDERER.fetch_add(1, Ordering::Relaxed),
            frame: 0,
            uploaded: true,
            stats: FrameStats::default(),
            last_stats: FrameStats::default(),
            #[cfg(not(target_arch = "wasm32"))]
            trim: None,
        }
    }

    pub(crate) fn target(&self) -> Target {
        self.target
    }

    pub(crate) fn last_stats(&self) -> FrameStats {
        self.last_stats
    }

    /// Bytes of the GPU buffers and the CPU staging copies.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn held_bytes(&self) -> usize {
        let st = &self.staging;
        let gpu = self.shapes.size() + self.columns.size() + self.runs.size() + self.moves.size();
        usize::try_from(gpu).unwrap_or(usize::MAX)
            + st.shapes.capacity()
            + st.columns.capacity()
            + st.runs.capacity()
            + st.moves.capacity()
            + self.pending.capacity() * std::mem::size_of::<Arc<Mutex<Shared>>>()
    }

    /// Drops what `level` allows: the staging copies (packed again from the batches next frame), and on
    /// [`TrimLevel::Pressure`] the GPU buffers back to their starting size. Returns the bytes freed.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn trim(&mut self, device: &wgpu::Device, level: TrimLevel) -> usize {
        let before = self.held_bytes();
        self.staging = Staging::default();
        if self.uploaded {
            self.pending = Vec::new();
        }
        if level == TrimLevel::Pressure {
            self.shapes.shrink(device);
            self.columns.shrink(device);
            if self.runs.shrink(device) {
                self.run_group = run_group(device, &self.run_layout, self.runs.buffer());
            }
            if self.moves.shrink(device) {
                self.move_group = move_group(device, &self.move_layout, self.moves.buffer());
            }
        }
        before.saturating_sub(self.held_bytes())
    }

    fn count_allocations(&mut self, before: Option<u64>) {
        if let (Some(b), Some(a)) = (before, allocations()) {
            *self.stats.allocations.get_or_insert(0) += a - b;
        }
    }

    /// Queues `shared` for this frame, starting a new frame after an upload.
    fn queue(
        &mut self,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        shared: &Arc<Mutex<Shared>>,
    ) {
        if self.uploaded {
            self.uploaded = false;
            self.frame += 1;
            self.stats = FrameStats::default();
            self.screen.write(queue, screen, self.target.is_linear());
            self.stats.upload_bytes = ScreenUniform::bytes();
        }
        // wgpu's write above is its own work, not counted
        let before = allocations();
        if shared.lock().queue(self.id, self.frame) {
            self.pending.push(shared.clone());
        }
        self.count_allocations(before);
    }

    /// Packs the frame's batches into the staging buffers and records where each landed.
    fn pack(&mut self) {
        let st = &mut self.staging;
        st.shapes.clear();
        st.columns.clear();
        st.runs.clear();
        st.moves.clear();
        let pad = (self.run_stride - RUN_BYTES) as usize;
        let move_stride = self.move_stride as usize;
        // slot 0: no offset, for every plain paint
        st.moves.resize(move_stride, 0);
        for shared in &self.pending {
            let mut s = shared.lock();
            let placed = Placed {
                shapes: st.shapes.len() as u64,
                columns: st.columns.len() as u64,
                runs: st.runs.len() as u64,
                moves: (st.moves.len() / move_stride) as u64,
            };
            // painted anew by another window since it was queued here: it left this one
            if !s.place(self.id, self.frame, placed) {
                continue;
            }
            for m in s.moves.iter().skip(1) {
                let at = st.moves.len();
                st.moves
                    .extend_from_slice(bytemuck::cast_slice(&[m[0], m[1], 0.0, 0.0]));
                st.moves.resize(at + move_stride, 0);
            }
            st.shapes
                .extend_from_slice(bytemuck::cast_slice(&s.data.shapes));
            st.columns
                .extend_from_slice(bytemuck::cast_slice(&s.data.columns));
            for run in &s.data.runs {
                st.runs.extend_from_slice(bytemuck::bytes_of(&run.uniform));
                st.runs.resize(st.runs.len() + pad, 0);
            }
            self.stats.batches += 1;
            self.stats.shapes += s.data.shapes.len();
            self.stats.columns += s.data.columns.len();
            self.stats.runs += s.data.runs.len();
            self.stats.draws += s.data.draws();
        }
    }

    /// Writes the frame's batches to the GPU, one write per buffer.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let before = allocations();
        self.pack();
        self.count_allocations(before);
        let st = &self.staging;
        self.shapes.write(device, queue, &st.shapes);
        self.columns.write(device, queue, &st.columns);
        if self.runs.write(device, queue, &st.runs) {
            self.run_group = run_group(device, &self.run_layout, self.runs.buffer());
        }
        // slot 0 stays all zero: written only with the frame's moved paints, a buffer starts zeroed
        let moved = if st.moves.len() > self.move_stride as usize {
            if self.moves.write(device, queue, &st.moves) {
                self.move_group = move_group(device, &self.move_layout, self.moves.buffer());
            }
            st.moves.len()
        } else {
            0
        };
        self.stats.upload_bytes +=
            (st.shapes.len() + st.columns.len() + st.runs.len() + moved) as u64;
        self.uploaded = true;
        // a batch that leaves for another window is not kept here
        self.pending.clear();
        self.last_stats = self.stats;
    }

    /// The dynamic offset of the slot paint `k` of a batch placed at `placed` reads its offset from.
    fn move_offset(&self, placed: &Placed, k: u32) -> Option<u32> {
        let slot = if k == 0 {
            0
        } else {
            placed.moves + u64::from(k) - 1
        };
        u32::try_from(slot * self.move_stride).ok()
    }

    fn draw_shapes(
        &self,
        pass: &mut wgpu::RenderPass<'static>,
        (placed, moved): (&Placed, u32),
        range: &std::ops::Range<u32>,
    ) {
        let at = placed.shapes + u64::from(range.start) * SHAPE_BYTES;
        let end = placed.shapes + u64::from(range.end) * SHAPE_BYTES;
        pass.set_pipeline(&self.shapes_pipe);
        pass.set_bind_group(1, &self.move_group, &[moved]);
        pass.set_vertex_buffer(0, self.shapes.buffer().slice(at..end));
        pass.draw(0..6, 0..range.end - range.start);
    }

    fn draw_run(
        &self,
        pass: &mut wgpu::RenderPass<'static>,
        (placed, moved): (&Placed, u32),
        k: u32,
        run: &Run,
    ) {
        let col = |i: u32| placed.columns + u64::from(i) * COLUMN_BYTES;
        let offset = placed.runs + u64::from(k) * self.run_stride;
        let Ok(offset) = u32::try_from(offset) else {
            return;
        };
        let buffer = self.columns.buffer();
        let u = &run.uniform;
        pass.set_bind_group(1, &self.run_group, &[offset]);
        pass.set_bind_group(2, &self.move_group, &[moved]);
        if u.has_band() && !run.band.is_empty() {
            pass.set_pipeline(&self.band_pipe);
            pass.set_vertex_buffer(0, buffer.slice(col(run.band.start)..col(run.band.end)));
            pass.draw(0..6, 0..run.band.end - run.band.start);
        }
        let n = run.columns.end - run.columns.start;
        if n < 2 {
            return;
        }
        let pieces = n - 1;
        if u.has_edges() {
            // piece k reads columns k - 1 to k + 2: the copy before the run's first, and after its last, close it
            for slot in 0..4u32 {
                let from = run.columns.start + slot - 1;
                pass.set_vertex_buffer(slot, buffer.slice(col(from)..col(from + pieces)));
            }
            for pipe in [&self.edge_max_pipe, &self.edge_min_pipe] {
                pass.set_pipeline(pipe);
                pass.draw(0..48, 0..pieces);
            }
        }
        if u.has_mean() {
            let s = run.columns.start;
            pass.set_vertex_buffer(0, buffer.slice(col(s)..col(s + pieces)));
            pass.set_vertex_buffer(1, buffer.slice(col(s + 1)..col(s + 1 + pieces)));
            pass.set_pipeline(&self.mean_pipe);
            pass.draw(0..6, 0..pieces);
        }
    }
}

/// In the callback resources of a renderer without ve_gpu once the log says so.
struct ToldMissing;

/// A batch's paint callback: queues the batch in prepare, uploads the frame's batches in the first finish, draws
/// the batch in paint, moved by the offset of its paint (0 the plain one, see [`Shared::moves`]).
pub(crate) struct BatchCallback(pub(crate) Arc<Mutex<Shared>>, pub(crate) u32);

impl CallbackTrait for BatchCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(r) = resources.get_mut::<Renderer>() {
            r.queue(queue, screen, &self.0);
        } else if resources.get::<ToldMissing>().is_none() {
            resources.insert(ToldMissing);
            log::warn!(
                "a ve_gpu::Batch draws nothing in a window where ve_gpu::install was not called"
            );
        }
        Vec::new()
    }

    fn finish_prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(r) = resources.get_mut::<Renderer>()
            && !r.uploaded
        {
            r.upload(device, queue);
        }
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(r) = resources.get::<Renderer>() else {
            return;
        };
        let s = self.0.lock();
        if !r.uploaded || self.1 as usize >= s.moves.len() {
            return;
        }
        let Some(placed) = s.placed(r.id, r.frame) else {
            return;
        };
        let Some(moved) = r.move_offset(&placed, self.1) else {
            return;
        };
        let [w, h] = info.screen_size_px;
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
        pass.set_bind_group(0, r.screen.group(), &[]);
        for item in &s.data.items {
            match item {
                Item::Shapes(range) => r.draw_shapes(pass, (&placed, moved), range),
                Item::Columns(k) => {
                    if let Some(run) = s.data.runs.get(*k as usize) {
                        r.draw_run(pass, (&placed, moved), *k, run);
                    }
                }
            }
        }
    }
}
