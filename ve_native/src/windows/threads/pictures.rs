//! The pictures of a window that egui's `ViewportCommand::Screenshot` asks for.

use std::time::{Duration, Instant};

use eframe::egui_wgpu::RenderState;
use eframe::egui_wgpu::capture::{CaptureReceiver, CaptureSender, CaptureState, capture_channel};
use eframe::wgpu;
use egui::{Context, Event, UserData, ViewportId};

use super::ring::Ring;

/// How long the memory for pictures is kept without a picture. A film looks at a window at rest once a second.
const KEPT: Duration = Duration::from_secs(5);

/// The most that wait for a picture; past it the oldest get none.
const ASKED_MAX: usize = 64;

/// Who reads the pictures.
enum Reads {
    Ring(Ring),
    /// For OpenGL, where all threads share one context. On Mesa's software renderer a picture can have tiles that were
    /// not drawn yet: on a loaded PC in 1 of 48 films this way, in every third with the ring's thread in the context.
    Window(CaptureState),
}

pub(super) struct Pictures {
    ctx: Context,
    /// And when a picture was taken last.
    reads: Option<(Reads, Instant)>,
    /// Those who want the next frame that can be taken.
    asked: Vec<UserData>,
    /// Where the frame that is drawn now goes.
    buffer: Option<wgpu::Buffer>,
    captures: (CaptureSender, CaptureReceiver),
}

impl Pictures {
    pub(super) fn new(ctx: Context) -> Self {
        Self {
            ctx,
            reads: None,
            asked: Vec::new(),
            buffer: None,
            captures: capture_channel(),
        }
    }

    /// Adds the pictures that came to the `events` of the next pass.
    pub(super) fn give(&self, events: &mut Vec<Event>) {
        for (viewport_id, asked, image) in self.captures.1.try_iter() {
            let image = std::sync::Arc::new(image);
            events.extend(asked.into_iter().map(|user_data| Event::Screenshot {
                viewport_id,
                user_data,
                image: std::sync::Arc::clone(&image),
            }));
        }
    }

    pub(super) fn ask(&mut self, screenshots: Vec<UserData>) {
        self.asked.extend(screenshots);
        // while no frame is drawn nobody is served
        let over = self.asked.len().saturating_sub(ASKED_MAX);
        self.asked.drain(..over);
    }

    /// What to draw the frame into instead of the window's `surface` when a picture is taken of it. Those who asked
    /// wait while too many are on their way.
    pub(super) fn target(
        &mut self,
        gpu: &RenderState,
        surface: &wgpu::Texture,
    ) -> Option<wgpu::Texture> {
        if self.asked.is_empty() {
            self.reads.take_if(|(_, used)| used.elapsed() > KEPT);
            return None;
        }
        let device = &gpu.device;
        if self.reads.is_none() {
            self.reads = self.start(gpu, surface).map(|r| (r, Instant::now()));
        }
        let (reads, used) = self.reads.as_mut()?;
        *used = Instant::now();
        match reads {
            Reads::Ring(ring) => {
                ring.fit(device, surface);
                self.buffer = Some(ring.buffer(device)?);
                Some(ring.target().clone())
            }
            Reads::Window(capture) => {
                capture.update(device, surface);
                Some(capture.texture.clone())
            }
        }
    }

    fn start(&mut self, gpu: &RenderState, surface: &wgpu::Texture) -> Option<Reads> {
        if gpu.adapter.get_info().backend == wgpu::Backend::Gl {
            return Some(Reads::Window(CaptureState::new(&gpu.device, surface)));
        }
        let send = self.captures.0.clone();
        match Ring::new(&gpu.device, surface, self.ctx.clone(), send) {
            Ok(ring) => Some(Reads::Ring(ring)),
            Err(error) => {
                log::error!("{error}");
                self.asked.clear();
                None
            }
        }
    }

    /// Copies the frame drawn into [`Self::target`] out of it and onto the window.
    pub(super) fn copy(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::SurfaceTexture,
    ) {
        match (&mut self.reads, &self.buffer) {
            (Some((Reads::Ring(ring), _)), Some(buffer)) => {
                ring.copy(device, encoder, buffer, &frame.texture);
            }
            (Some((Reads::Window(capture), _)), _) => {
                self.buffer = Some(capture.copy_textures(device, frame, encoder));
            }
            _ => {}
        }
    }

    /// Has the frame of [`Self::copy`] read, once it is submitted.
    pub(super) fn read(&mut self) {
        let Some(buffer) = self.buffer.take() else {
            return;
        };
        let asked = std::mem::take(&mut self.asked);
        match &self.reads {
            Some((Reads::Ring(ring), _)) => ring.read(buffer, asked),
            Some((Reads::Window(capture), _)) => {
                let (ctx, send) = (self.ctx.clone(), self.captures.0.clone());
                capture.read_screen_rgba(ctx, buffer, asked, send, ViewportId::ROOT);
            }
            None => {}
        }
    }
}
