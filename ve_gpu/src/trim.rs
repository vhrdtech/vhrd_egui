//! ve_gpu's part in the trim registry (`ve_basics::trim`, BAS-13): the renderer's buffers and staging copies.

use std::sync::{Arc, Weak};

use egui::Context;
use egui::mutex::RwLock;
use egui_wgpu::wgpu;
use ve_basics::trim::{self, TrimLevel, Trimmer};

use crate::renderer::Renderer;

/// ve_gpu's name in the trim registry's report.
pub const TRIM_NAME: &str = "ve_gpu buffers";

/// Reaches the renderer in egui_wgpu's callback resources. Weak, so the renderer does not keep itself alive.
pub(crate) struct GpuTrim {
    renderer: Weak<RwLock<egui_wgpu::Renderer>>,
    device: wgpu::Device,
}

impl GpuTrim {
    /// The renderer of `render_state`, registered in `ctx`'s trim registry; the returned `Arc` keeps it listed.
    pub(crate) fn register(ctx: &Context, render_state: &egui_wgpu::RenderState) -> Arc<Self> {
        let made = Arc::new(Self {
            renderer: Arc::downgrade(&render_state.renderer),
            device: render_state.device.clone(),
        });
        trim::register(ctx, &made);
        made
    }

    /// Runs `f` on ve_gpu's renderer; `None` when the renderer is gone. Takes egui's renderer lock: a trim runs
    /// in the UI pass, never while the frame is painted.
    fn with<T>(&self, f: impl FnOnce(&mut Renderer, &wgpu::Device) -> T) -> Option<T> {
        let renderer = self.renderer.upgrade()?;
        let mut renderer = renderer.write();
        let r = renderer.callback_resources.get_mut::<Renderer>()?;
        Some(f(r, &self.device))
    }
}

impl Trimmer for GpuTrim {
    fn name(&self) -> &str {
        TRIM_NAME
    }

    fn bytes(&self, _ctx: &Context) -> usize {
        self.with(|r, _| r.held_bytes()).unwrap_or(0)
    }

    fn trim(&self, _ctx: &Context, level: TrimLevel) -> usize {
        self.with(|r, device| r.trim(device, level)).unwrap_or(0)
    }
}
