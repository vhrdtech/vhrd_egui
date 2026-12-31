//! A texture's pixels, read back without waiting: a browser may not block.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui_wgpu::{RenderState, wgpu};

const BYTES_PER_PIXEL: u32 = 4;

/// Pixels on their way back from the GPU.
pub struct Reading {
    buffer: wgpu::Buffer,
    /// Width and height.
    pub size: [u32; 2],
    stride: u32,
    ready: Arc<AtomicBool>,
}

impl Reading {
    /// Ask for the pixels of `texture`, four bytes each.
    pub fn start(render_state: &RenderState, texture: &wgpu::Texture) -> Self {
        let size = texture.size();
        let row = size.width * BYTES_PER_PIXEL;
        let stride = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = render_state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: u64::from(stride) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = render_state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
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
        render_state.queue.submit([encoder.finish()]);
        let ready = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&ready);
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            // one that failed never gets ready, and the runner's time runs out
            done.store(r.is_ok(), Ordering::Release);
        });
        Self {
            buffer,
            size: [size.width, size.height],
            stride,
            ready,
        }
    }

    /// The pixels, row by row without a gap, once they are there. Poll the device between calls.
    pub fn take(&self) -> Option<Vec<u8>> {
        if !self.ready.load(Ordering::Acquire) {
            return None;
        }
        let mapped = self.buffer.slice(..).get_mapped_range().ok()?;
        let row = (self.size[0] * BYTES_PER_PIXEL) as usize;
        let rows = mapped.chunks(self.stride as usize).flat_map(|r| &r[..row]);
        Some(rows.copied().collect())
    }
}
