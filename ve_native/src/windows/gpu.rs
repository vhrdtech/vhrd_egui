//! The GPU of a window, found through its context: what a widget needs that came from another window.

use eframe::egui_wgpu::RenderState;
use egui::{Context, Plugin};

/// Holds the window's GPU in its context, where a reset of egui's memory does not reach it. Empty once the window ended,
/// so that a context kept by a thread of the app does not keep the GPU.
struct WindowGpu {
    #[cfg(not(target_arch = "wasm32"))]
    state: Option<RenderState>,
}

impl Plugin for WindowGpu {
    fn debug_name(&self) -> &'static str {
        "ve_native::WindowGpu"
    }
}

/// The GPU of the window that `ctx` draws, as [`super::WindowCx::render_state`] gave it: for a widget that came from
/// another window and registers its textures again.
///
/// `None` before the window's app is made, after the window ended, without the wgpu renderer, and on the web, where no
/// widget changes its window.
#[must_use]
pub fn render_state(ctx: &Context) -> Option<RenderState> {
    #[cfg(not(target_arch = "wasm32"))]
    let state = ctx.with_plugin(|gpu: &mut WindowGpu| gpu.state.clone());
    // wgpu's types stay on their thread there, and a context takes only what may leave it
    #[cfg(target_arch = "wasm32")]
    let state = ctx.with_plugin(|_: &mut WindowGpu| None);
    state.flatten()
}

/// Lets [`render_state`] find `state` until [`forget`].
#[cfg_attr(
    target_arch = "wasm32",
    expect(unused_variables, reason = "not kept there")
)]
pub(super) fn keep(ctx: &Context, state: Option<RenderState>) {
    #[cfg(not(target_arch = "wasm32"))]
    ctx.add_plugin(WindowGpu { state });
}

/// The window ended.
pub(super) fn forget(ctx: &Context) {
    #[cfg(not(target_arch = "wasm32"))]
    ctx.with_plugin(|gpu: &mut WindowGpu| gpu.state = None);
    #[cfg(target_arch = "wasm32")]
    ctx.with_plugin(|_: &mut WindowGpu| ());
}
