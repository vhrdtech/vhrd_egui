//! wgpu building blocks for egui widgets that draw more than egui's shapes carry cheaply.
//!
//! - [`Batch`]: shapes and range columns drawn through one egui paint callback, one instance each, antialiased
//!   in the shader: rects with corners and an inner stroke, segments with dashes, diamonds, hatching
//!   ([`RectStyle`], [`LineStyle`], [`Hatch`]), and runs of [`Column`]s (a value's lowest, highest and mean per
//!   pixel column, mapped by [`ColumnStyle`]). A warm frame allocates nothing on the CPU and writes each GPU buffer
//!   once for all batches.
//! - [`plumbing`]: what any paint callback needs: [`Target`] (the pass egui draws into), [`ScreenUniform`] and
//!   [`COMMON_WGSL`] (points to pixels, egui's colours and rounding), [`GrowBuffer`], [`RetainedCallback`].
//! - [`web`]: which of wgpu's web backends a page draws with, WebGPU or WebGL2, from one bundle with both.
//! - [`headless`] (native only): a device without a window, egui frames rendered offscreen, read back and timed.
//!
//! Shaders stay within wgpu's downlevel WebGL2 limits: instanced vertex attributes and uniforms, no storage
//! buffers, so the GL backend, the software adapter and the web all draw them.
//!
//! Once, with the app's context and render state (eframe: `cc.egui_ctx`, `cc.wgpu_render_state`): [`install`]. It
//! also lists the renderer's buffers in the context's trim registry (`ve_basics::trim`, [`TRIM_NAME`]): a hidden
//! trim drops the CPU staging copies, a pressure trim also shrinks the GPU buffers. Then each frame, per widget:
//! fill a [`Batch`] and add [`Batch::paint`]'s shape to the painter. Texts and the rest stay on egui's painter:
//! what is added after the batch draws over it.
//!
//! An app whose windows each have an egui context and renderer of their own does [`install`] in every window that draws
//! with ve_gpu, a widget in its `Widget::moved`. A
//! [`Batch`] or [`RetainedCallback`] may then move from one window to another, on another thread too: it is uploaded
//! where it is drawn, and the old window lets go of it.

mod batch;
#[cfg(not(target_arch = "wasm32"))]
pub mod headless;
pub mod plumbing;
mod renderer;
#[cfg(not(target_arch = "wasm32"))]
mod trim;
pub mod web;

pub use batch::Batch;
pub use batch::columns::{Axis, Column, ColumnStyle};
pub use batch::shapes::{Dash, Hatch, LineStyle, RectStyle};
pub use plumbing::{COMMON_WGSL, GrowBuffer, RetainedCallback, ScreenUniform, Target};
pub use renderer::FrameStats;
#[cfg(not(target_arch = "wasm32"))]
pub use trim::TRIM_NAME;

use egui_wgpu::RenderState;
use renderer::Renderer;

/// Sets up ve_gpu's pipelines in `render_state`'s egui renderer, for eframe's default pass (no multisampling, no
/// depth), and lists its buffers in `ctx`'s trim registry (not on the web, where wgpu's objects stay on their
/// thread). Again with the same target does nothing. Without it a [`Batch`] draws nothing and
/// logs a warning.
///
/// It is for one egui renderer. In an app whose windows have one each, a widget that draws with ve_gpu calls it in
/// `Widget::moved`, with the new window's `ve_native::render_state(ctx)`.
pub fn install(ctx: &egui::Context, render_state: &RenderState) {
    install_with(ctx, render_state, Target::new(render_state.target_format));
}

/// [`install`] for a pass of `target`: give the multisampling and depth format the app gives eframe.
pub fn install_with(ctx: &egui::Context, render_state: &RenderState, target: Target) {
    let mut renderer = render_state.renderer.write();
    install_in(&mut renderer, &render_state.device, target);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(r) = renderer.callback_resources.get_mut::<Renderer>()
        && r.trim.is_none()
    {
        r.trim = Some(trim::GpuTrim::register(ctx, render_state));
    }
    #[cfg(target_arch = "wasm32")]
    let _ = ctx;
}

/// [`install`] into an egui renderer of one's own. Its buffers are not in a trim registry: that needs the shared
/// render state.
pub fn install_in(
    renderer: &mut egui_wgpu::Renderer,
    device: &egui_wgpu::wgpu::Device,
    target: Target,
) {
    let resources = &mut renderer.callback_resources;
    if resources
        .get::<Renderer>()
        .is_some_and(|r| r.target() == target)
    {
        return;
    }
    resources.insert(Renderer::new(device, target));
}

/// Whether [`install`] was done on `render_state`.
pub fn is_installed(render_state: &RenderState) -> bool {
    render_state
        .renderer
        .read()
        .callback_resources
        .get::<Renderer>()
        .is_some()
}

/// What the batches of the last frame drew; `None` before [`install`].
pub fn frame_stats(render_state: &RenderState) -> Option<FrameStats> {
    render_state
        .renderer
        .read()
        .callback_resources
        .get::<Renderer>()
        .map(Renderer::last_stats)
}
