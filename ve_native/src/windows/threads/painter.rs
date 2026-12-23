//! Paints one window from its thread, on the device all windows share.
//!
//! `egui_wgpu::winit::Painter` cannot: for each painter it lists the instance's adapters again, which on OpenGL makes
//! the shared context current on a second thread and panics, and it lets wgpu panic when another window submits while a
//! surface is configured.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use std::time::Instant;

use eframe::egui_wgpu::capture::{CaptureReceiver, CaptureSender, CaptureState, capture_channel};
use eframe::egui_wgpu::{
    RenderState, Renderer, RendererOptions, ScreenDescriptor, SurfaceErrorAction, WgpuConfiguration,
};
use eframe::wgpu;
use egui::{ClippedPrimitive, Context, Event, TexturesDelta, UserData, ViewportId};
use winit::dpi::PhysicalSize;
use winit::window::Window;

use crate::windows::AppError;

/// How often a surface is configured before the frame is given up. Each attempt waits for the GPU, and fails only if
/// something was submitted meanwhile.
const ATTEMPTS: usize = 50;

/// What every window's painter starts from.
pub(super) struct Graphics {
    config: WgpuConfiguration,
    options: RendererOptions,
    /// Of the main window, whose painter comes first and picks the device.
    shared: OnceLock<RenderState>,
    /// wgpu refuses to configure a surface when work is submitted meanwhile: written to configure, read to submit.
    submits: RwLock<()>,
}

impl Graphics {
    pub(super) fn new(config: WgpuConfiguration, options: RendererOptions) -> Self {
        Self {
            config,
            options,
            shared: OnceLock::new(),
            submits: RwLock::new(()),
        }
    }

    /// The device of all windows, with a renderer of the new window's own.
    fn render_state(&self) -> Option<RenderState> {
        let shared = self.shared.get()?;
        let renderer = Renderer::new(&shared.device, shared.target_format, self.options);
        Some(RenderState {
            renderer: Arc::new(egui::mutex::RwLock::new(renderer)),
            ..shared.clone()
        })
    }
}

/// The textures a frame is drawn into besides the window's own, in the window's size.
#[derive(Default)]
struct Attachments {
    depth: Option<wgpu::TextureView>,
    multisampled: Option<wgpu::TextureView>,
}

pub(super) struct Painter {
    ctx: Context,
    window: Arc<Window>,
    graphics: Arc<Graphics>,
    pub(super) render_state: RenderState,
    surface: wgpu::Surface<'static>,
    alpha_mode: wgpu::CompositeAlphaMode,
    size: PhysicalSize<u32>,
    attachments: Attachments,
    /// The surface has to be configured before the next frame.
    is_stale: bool,
    /// The surface is lost: the next frame needs a new one.
    is_lost: bool,
    /// How many frames were presented; the main thread reads it to tell which of them a redraw knows of.
    presented: Arc<AtomicU64>,
    capture: Option<CaptureState>,
    captures: (CaptureSender, CaptureReceiver),
}

impl Painter {
    pub(super) fn new(
        ctx: Context,
        window: Arc<Window>,
        graphics: Arc<Graphics>,
        is_transparent: bool,
        presented: Arc<AtomicU64>,
    ) -> Result<Self, AppError> {
        let (render_state, surface) = if let Some(state) = graphics.render_state() {
            let surface = state.instance.create_surface(Arc::clone(&window))?;
            (state, surface)
        } else {
            let instance = pollster::block_on(graphics.config.wgpu_setup.new_instance());
            let surface = instance.create_surface(Arc::clone(&window))?;
            let state = pollster::block_on(RenderState::create(
                &graphics.config,
                &instance,
                Some(&surface),
                graphics.options,
            ))?;
            graphics.shared.get_or_init(|| state.clone());
            (state, surface)
        };
        let alpha_mode = if is_transparent {
            transparent(&surface.get_capabilities(&render_state.adapter).alpha_modes)
        } else {
            wgpu::CompositeAlphaMode::Auto
        };
        Ok(Self {
            size: window.inner_size(),
            ctx,
            window,
            graphics,
            render_state,
            surface,
            alpha_mode,
            attachments: Attachments::default(),
            is_stale: true,
            is_lost: false,
            presented,
            capture: None,
            captures: capture_channel(),
        })
    }

    /// How many frames were presented.
    pub(super) fn presented(&self) -> u64 {
        self.presented.load(Ordering::Acquire)
    }

    pub(super) fn max_texture_side(&self) -> usize {
        self.render_state.device.limits().max_texture_dimension_2d as usize
    }

    /// The window's new size; the next frame has it.
    pub(super) fn resize(&mut self, size: PhysicalSize<u32>) {
        self.is_stale |= self.size != size;
        self.size = size;
    }

    /// Screenshots taken since the last call.
    pub(super) fn screenshots(&self, events: &mut Vec<Event>) {
        for (viewport_id, asked, image) in self.captures.1.try_iter() {
            let image = Arc::new(image);
            events.extend(asked.into_iter().map(|user_data| Event::Screenshot {
                viewport_id,
                user_data,
                image: Arc::clone(&image),
            }));
        }
    }

    /// A window without an area has nothing to paint on.
    fn has_area(&self) -> bool {
        self.size.width > 0 && self.size.height > 0
    }

    /// Fits the surface to the window; `false`: not now.
    fn configure(&mut self) -> bool {
        let PhysicalSize { width, height } = self.size;
        let state = &self.render_state;
        let Some(default) = self
            .surface
            .get_default_config(&state.adapter, width, height)
        else {
            log::error!("the graphics adapter cannot draw on the window");
            return false;
        };
        let set = &state.surface_config;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: state.target_format,
            present_mode: set.present_mode,
            desired_maximum_frame_latency: set
                .desired_maximum_frame_latency
                .unwrap_or(default.desired_maximum_frame_latency),
            alpha_mode: self.alpha_mode,
            view_formats: vec![state.target_format],
            ..default
        };
        for _ in 0..ATTEMPTS {
            // keeps the other windows from submitting; the app itself may still do it, hence the attempts
            let alone = self.graphics.submits.write();
            let _alone = alone.unwrap_or_else(PoisonError::into_inner);
            let errors = state.device.push_error_scope(wgpu::ErrorFilter::Validation);
            self.surface.configure(&state.device, &config);
            match pollster::block_on(errors.pop()) {
                None => {
                    self.attachments = self.new_attachments();
                    self.is_stale = false;
                    return true;
                }
                Some(error) if error.to_string().contains("GPU to come idle") => {}
                Some(error) => {
                    log::error!("the window's surface: {error}");
                    return false;
                }
            }
        }
        log::warn!("the GPU did not come to rest to resize a window: trying again");
        false
    }

    fn new_attachments(&self) -> Attachments {
        let samples = self.graphics.options.msaa_samples.max(1);
        let texture = |label, format, usage| {
            let texture = self
                .render_state
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: self.size.width,
                        height: self.size.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[format],
                });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let target = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let depth = self.graphics.options.depth_stencil_format;
        Attachments {
            depth: depth.map(|format| {
                let usage = target | wgpu::TextureUsages::TEXTURE_BINDING;
                texture("window_depth", format, usage)
            }),
            multisampled: (samples > 1).then(|| {
                let format = self.render_state.target_format;
                texture("window_msaa", format, target)
            }),
        }
    }

    /// The texture of the next frame; `None`: skip it.
    fn acquire(&mut self) -> Option<wgpu::SurfaceTexture> {
        if self.is_lost {
            match self
                .render_state
                .instance
                .create_surface(Arc::clone(&self.window))
            {
                Ok(surface) => self.surface = surface,
                Err(error) => {
                    log::error!("a new surface for a window: {error}");
                    return None;
                }
            }
            self.is_lost = false;
            self.is_stale = true;
        }
        if self.is_stale && !self.configure() {
            self.ctx.request_repaint();
            return None;
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => Some(texture),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                self.is_stale = true;
                Some(texture)
            }
            other => {
                match (self.graphics.config.on_surface_status)(&other) {
                    SurfaceErrorAction::SkipFrame => return None,
                    SurfaceErrorAction::Reconfigure => self.is_stale = true,
                    SurfaceErrorAction::RecreateSurface => self.is_lost = true,
                }
                self.ctx.request_repaint();
                None
            }
        }
    }

    /// Paints and presents a frame and takes the textures it brings; the seconds spent waiting for the window.
    pub(super) fn paint(
        &mut self,
        pixels_per_point: f32,
        clear: [f32; 4],
        shapes: &[ClippedPrimitive],
        textures: &mut TexturesDelta,
        screenshots: Vec<UserData>,
    ) -> f32 {
        if !self.has_area() {
            return 0.0;
        }
        let start = Instant::now();
        let frame = self.acquire();
        let waited = start.elapsed().as_secs_f32();
        let RenderState {
            device,
            queue,
            renderer,
            ..
        } = &self.render_state;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("window"),
        });
        let screen = ScreenDescriptor {
            size_in_pixels: [self.size.width, self.size.height],
            pixels_per_point,
        };
        let mut commands = {
            let mut renderer = renderer.write();
            for (id, deltas) in textures.set.drain() {
                for delta in deltas {
                    renderer.update_texture(device, queue, id, &delta);
                }
            }
            renderer.update_buffers(device, queue, &mut encoder, shapes, &screen)
        };
        let mut captured = None;
        if let Some(frame) = &frame {
            let target = if screenshots.is_empty() {
                &frame.texture
            } else {
                let capture = self
                    .capture
                    .get_or_insert_with(|| CaptureState::new(device, &frame.texture));
                capture.update(device, &frame.texture);
                &capture.texture
            };
            draw(
                &mut encoder,
                &renderer.read(),
                target,
                &self.attachments,
                self.graphics.options.depth_stencil_format,
                clear,
                shapes,
                &screen,
            );
            if !screenshots.is_empty()
                && let Some(capture) = &mut self.capture
            {
                captured = Some(capture.copy_textures(device, frame, &mut encoder));
            }
        }
        commands.push(encoder.finish());
        {
            let submits = self.graphics.submits.read();
            let _submits = submits.unwrap_or_else(PoisonError::into_inner);
            // without a frame too: it carries the uploads
            queue.submit(commands);
            if let (Some(buffer), Some(capture)) = (captured, &mut self.capture) {
                let send = self.captures.0.clone();
                capture.read_screen_rgba(
                    self.ctx.clone(),
                    buffer,
                    screenshots,
                    send,
                    ViewportId::ROOT,
                );
            }
            if let Some(frame) = frame {
                // winit asks for the callback that lets the next redraw through
                self.window.pre_present_notify();
                // after it: a redraw let go before the notice must not count this frame
                self.presented.fetch_add(1, Ordering::AcqRel);
                queue.present(frame);
            }
        }
        // after the submit: the frame may still have used them
        let mut renderer = renderer.write();
        for id in textures.free.drain() {
            renderer.free_texture(&id);
        }
        waited
    }
}

/// How a window blends with what is behind it.
fn transparent(supported: &[wgpu::CompositeAlphaMode]) -> wgpu::CompositeAlphaMode {
    use wgpu::CompositeAlphaMode::{Auto, PostMultiplied, PreMultiplied};
    let best = [PreMultiplied, PostMultiplied]
        .into_iter()
        .find(|mode| supported.contains(mode));
    best.unwrap_or_else(|| {
        log::warn!("the window cannot be transparent on this graphics adapter");
        Auto
    })
}

#[expect(clippy::too_many_arguments, reason = "the parts of one pass, once")]
fn draw(
    encoder: &mut wgpu::CommandEncoder,
    renderer: &Renderer,
    target: &wgpu::Texture,
    attachments: &Attachments,
    depth_format: Option<wgpu::TextureFormat>,
    clear: [f32; 4],
    shapes: &[ClippedPrimitive],
    screen: &ScreenDescriptor,
) {
    let target = target.create_view(&wgpu::TextureViewDescriptor::default());
    let (view, resolve_target) = match &attachments.multisampled {
        Some(view) => (view, Some(&target)),
        None => (&target, None),
    };
    let [r, g, b, a] = clear.map(f64::from);
    let depth = attachments.depth.as_ref().zip(depth_format);
    let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("window"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: depth.map(|(view, format)| {
            wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: format.has_depth_aspect().then_some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: format.has_stencil_aspect().then_some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Discard,
                }),
            }
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    renderer.render(&mut pass.forget_lifetime(), shapes, screen);
}
