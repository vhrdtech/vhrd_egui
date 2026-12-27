//! What a film costs the thread of its window for each frame: `cargo run --release -p ve_native --example reel_cost`.
//!
//! A window with 600 widgets is drawn 60 times a second as `ve_native` draws one on a thread of its own, but onto a
//! texture: once as it is and once filmed. The film is read on another thread, as an app does.

#![expect(clippy::print_stdout, reason = "it prints what it measured")]

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use eframe::egui_wgpu::capture::{CaptureReceiver, CaptureSender, capture_channel};
use eframe::egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use eframe::wgpu;
use egui::{Context, Event, RawInput, Rect, UserData, ViewportCommand, ViewportId, vec2};
use ring::Ring;

#[path = "../src/windows/threads/ring.rs"]
mod ring;

/// Frames of each run; the middle one counts.
const FRAMES: u32 = 300;

/// How often plain and filmed are measured in turn, for a PC with other work.
const RUNS: u32 = 3;

const EVERY: Duration = Duration::from_nanos(16_666_667);

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// How long a step took, for each frame.
#[derive(Default)]
struct Times(Vec<Duration>);

impl Times {
    /// The time in ms that `part` of the frames stayed under.
    fn at(&mut self, part: f64) -> f64 {
        self.0.sort();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a few hundred frames"
        )]
        let at = (self.0.len() as f64 * part) as usize;
        self.0.get(at).map_or(0.0, |t| t.as_secs_f64() * 1e3)
    }
}

/// What the window's thread took: egui's pass, the drawing with its submit, and both.
#[derive(Default)]
struct Cost {
    pass: Times,
    draw: Times,
    all: Times,
    /// The same for the thread of the film.
    film: Times,
    frames: usize,
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// A window without a screen.
struct Window<'a> {
    gpu: &'a Gpu,
    ctx: Context,
    renderer: Renderer,
    surface: wgpu::Texture,
    ring: Option<Ring>,
    asked: Vec<UserData>,
    captures: (CaptureSender, CaptureReceiver),
}

fn page(ui: &mut egui::Ui, frame: u32) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..300 {
            ui.label(format!("{i}: {:.3} V", f64::from(i + frame) * 0.01));
            let _ = ui.button("Set");
        }
    });
}

impl<'a> Window<'a> {
    fn new(gpu: &'a Gpu, [width, height]: [u32; 2]) -> Self {
        let surface = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("surface"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        Self {
            ctx: Context::default(),
            renderer: Renderer::new(&gpu.device, FORMAT, RendererOptions::default()),
            surface,
            ring: None,
            asked: Vec::new(),
            captures: capture_channel(),
            gpu,
        }
    }

    fn input(&self, frame: u32) -> RawInput {
        #[expect(clippy::cast_precision_loss, reason = "pixels of a screen")]
        let size = vec2(self.surface.width() as f32, self.surface.height() as f32);
        let came = self.captures.1.try_iter();
        let events = came.flat_map(|(viewport_id, asked, image)| {
            let image = Arc::new(image);
            asked.into_iter().map(move |user_data| Event::Screenshot {
                viewport_id,
                user_data,
                image: Arc::clone(&image),
            })
        });
        RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(f64::from(frame) / 60.0),
            events: events.collect(),
            ..RawInput::default()
        }
    }

    fn frame(&mut self, frame: u32, cost: &mut Cost) {
        let start = Instant::now();
        let input = self.input(frame);
        let mut output = self.ctx.run_ui(input, |ui| page(ui, frame));
        let passed = Instant::now();
        for command in &output.viewport_output[&ViewportId::ROOT].commands {
            if let ViewportCommand::Screenshot(data) = command {
                self.asked.push(data.clone());
            }
        }
        let shapes = std::mem::take(&mut output.shapes);
        let shapes = self.ctx.tessellate(shapes, output.pixels_per_point);
        self.draw(&shapes, &output.textures_delta);
        cost.pass.0.push(passed - start);
        cost.draw.0.push(passed.elapsed());
        cost.all.0.push(start.elapsed());
        output.drop_without_applying_deltas();
    }

    fn draw(&mut self, shapes: &[egui::ClippedPrimitive], textures: &egui::TexturesDelta) {
        let Gpu { device, queue } = self.gpu;
        let buffer = (!self.asked.is_empty()).then(|| {
            let ring = self.ring.get_or_insert_with(|| {
                let send = self.captures.0.clone();
                Ring::new(device, &self.surface, self.ctx.clone(), send).expect("a ring")
            });
            ring.fit(device, &self.surface);
            ring.buffer(device)
        });
        let picture = buffer.flatten().zip(self.ring.as_ref());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let screen = ScreenDescriptor {
            size_in_pixels: [self.surface.width(), self.surface.height()],
            pixels_per_point: 1.0,
        };
        for (id, deltas) in &textures.set {
            for delta in deltas {
                self.renderer.update_texture(device, queue, *id, delta);
            }
        }
        let mut commands =
            self.renderer
                .update_buffers(device, queue, &mut encoder, shapes, &screen);
        let target = picture
            .as_ref()
            .map_or(&self.surface, |(_, ring)| ring.target());
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations::default(),
                depth_slice: None,
            })],
            ..Default::default()
        });
        self.renderer
            .render(&mut pass.forget_lifetime(), shapes, &screen);
        if let Some((buffer, ring)) = &picture {
            ring.copy(device, &mut encoder, buffer, &self.surface);
        }
        commands.push(encoder.finish());
        queue.submit(commands);
        if let Some((buffer, ring)) = picture {
            ring.read(buffer, std::mem::take(&mut self.asked));
        }
    }
}

/// Draws a window at 60 frames a second.
fn run(gpu: &Gpu, size: [u32; 2], is_filmed: bool, cost: &mut Cost) {
    let mut window = Window::new(gpu, size);
    let ctx = window.ctx.clone();
    let (wake, woken) = channel();
    let reel = is_filmed.then(|| {
        let wake = move || wake.send(()).unwrap_or_default();
        ve_picture::reel(&ctx, ViewportId::ROOT, 60.0, wake).expect("room for a reel")
    });
    let reader = std::thread::spawn(move || {
        let mut times = Times::default();
        // until the reel ends
        while woken.recv().is_ok() {
            let start = Instant::now();
            while let Some(frame) = reel.and_then(|reel| ve_picture::next_frame(&ctx, reel)) {
                times.0.push(start.elapsed());
                drop(frame);
            }
        }
        times
    });
    let mut warm = Cost::default();
    let mut next = Instant::now();
    for frame in 0..FRAMES + 30 {
        let cost = if frame < 30 { &mut warm } else { &mut *cost };
        window.frame(frame, cost);
        next += EVERY;
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    if let Some(reel) = reel {
        ve_picture::end_reel(&window.ctx, reel);
    }
    drop(window);
    let film = reader.join().expect("the film is read");
    cost.frames += film.0.len();
    cost.film.0.extend(film.0);
}

fn main() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("a GPU");
    println!("{}", adapter.get_info().name);
    let (device, queue) =
        pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
    let gpu = Gpu { device, queue };
    println!("ms a frame, the middle one and what 95 % stay under");
    for size in [[1920, 1080], [2560, 1440]] {
        let (mut plain, mut filmed) = (Cost::default(), Cost::default());
        for _ in 0..RUNS {
            run(&gpu, size, false, &mut plain);
            run(&gpu, size, true, &mut filmed);
        }
        println!(
            "{} x {}: {} of {} frames filmed, {:.2} ms each on the film's thread",
            size[0],
            size[1],
            filmed.frames,
            (FRAMES + 30) * RUNS,
            filmed.film.at(0.5)
        );
        println!("              plain         filmed        the film costs");
        for (name, before, after) in [
            ("egui's pass", &mut plain.pass, &mut filmed.pass),
            ("drawing", &mut plain.draw, &mut filmed.draw),
            ("both", &mut plain.all, &mut filmed.all),
        ] {
            let [a, b, c, d] = [
                before.at(0.5),
                before.at(0.95),
                after.at(0.5),
                after.at(0.95),
            ];
            println!(
                "{name:<12} {a:>5.2} {b:>5.2}   {c:>5.2} {d:>5.2}   {:>5.2} {:>5.2}",
                c - a,
                d - b
            );
        }
    }
}
