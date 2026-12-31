//! The offscreen target of one size: colour with 4x MSAA, depth, and the resolved picture.

use egui_wgpu::wgpu;

use super::pipelines::Attachments;
use super::{COLOR, DEPTH, MSAA};

pub(super) struct Target {
    pub(super) size: [u32; 2],
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// The picture, one sample per pixel.
    pub(super) resolve: wgpu::TextureView,
}

impl Target {
    pub(super) fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let view = |label, format, samples, usage| {
            texture(device, label, size, format, samples, usage)
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            size,
            msaa: view("ve_view3d msaa", COLOR, MSAA, attach),
            depth: view("ve_view3d depth", DEPTH, MSAA, attach),
            // also copied from: into a page of cells, or by an app that reads it back
            resolve: view(
                "ve_view3d picture",
                COLOR,
                1,
                attach | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            ),
        }
    }

    pub(super) fn attachments(&self) -> Attachments<'_> {
        Attachments {
            msaa: &self.msaa,
            depth: &self.depth,
            resolve: &self.resolve,
        }
    }
}

pub(super) fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    samples: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}
