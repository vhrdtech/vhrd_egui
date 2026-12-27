//! What a reel costs the thread of its window for each frame: `cargo run --release -p ve_picture --example reel_cost`.
//!
//! The passes of a window with 600 widgets with and without a reel, and the copy of a frame out of the GPU's memory as
//! egui-wgpu 0.36 makes it in the same thread.

#![expect(clippy::print_stdout, reason = "it prints what it measured")]
#![expect(
    clippy::disallowed_methods,
    reason = "a measurement takes the clock of the PC"
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    Color32, ColorImage, Context, Event, RawInput, Rect, ViewportCommand, ViewportId, vec2,
};
use egui_kittest::wgpu::create_render_state;
use egui_wgpu::{RendererOptions, WgpuSetup, WgpuSetupCreateNew, wgpu};

/// Frames of each run; the middle one counts.
const FRAMES: u32 = 120;

fn middle(mut times: Vec<Duration>) -> f64 {
    times.sort();
    times
        .get(times.len() / 2)
        .map_or(0.0, |t| t.as_secs_f64() * 1e3)
}

fn page(ui: &mut egui::Ui, frame: u32) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..300 {
            ui.label(format!("{i}: {:.3} V", f64::from(i + frame) * 0.01));
            let _ = ui.button("Set");
        }
    });
}

/// The time of a pass of a window of `size` pixels, filmed or not.
fn passes([width, height]: [usize; 2], is_filmed: bool) -> f64 {
    let ctx = Context::default();
    let images = [Color32::RED, Color32::BLUE]
        .map(|color| Arc::new(ColorImage::filled([width, height], color)));
    let reel = is_filmed
        .then(|| ve_picture::reel(&ctx, ViewportId::ROOT, 1e9, || ()).expect("room for a reel"));
    let mut events = Vec::new();
    let mut times = Vec::new();
    #[expect(clippy::cast_precision_loss, reason = "pixels of a screen")]
    let size = vec2(width as f32, height as f32);
    for frame in 0..FRAMES {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(f64::from(frame) / 60.0),
            events: std::mem::take(&mut events),
            ..RawInput::default()
        };
        let start = Instant::now();
        let output = ctx.run_ui(input, |ui| page(ui, frame));
        times.push(start.elapsed());
        for command in &output.viewport_output[&ViewportId::ROOT].commands {
            if let ViewportCommand::Screenshot(user_data) = command {
                events.push(Event::Screenshot {
                    viewport_id: ViewportId::ROOT,
                    user_data: user_data.clone(),
                    image: Arc::clone(&images[frame as usize % 2]),
                });
            }
        }
        output.drop_without_applying_deltas();
        if let Some(reel) = reel {
            while ve_picture::next_frame(&ctx, reel).is_some() {}
        }
    }
    middle(times)
}

/// The time to copy a frame out of the GPU's memory, pixel by pixel as egui-wgpu does.
fn copies(device: &wgpu::Device, queue: &wgpu::Queue, [width, height]: [usize; 2]) -> f64 {
    let bytes = (width * height * 4) as u64;
    let usage = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ;
    let mut times = Vec::new();
    for _ in 0..FRAMES / 4 {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes,
            usage,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.clear_buffer(&buffer, 0, None);
        queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| ());
        let done = wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        };
        device.poll(done).expect("the GPU answers");
        let start = Instant::now();
        let mapped = buffer.get_mapped_range(..).expect("mapped");
        let mut pixels = Vec::with_capacity(width * height);
        for row in mapped.chunks(width * 4) {
            for color in row.chunks(4) {
                pixels.push(Color32::from_rgba_premultiplied(
                    color[2], color[1], color[0], color[3],
                ));
            }
        }
        std::hint::black_box(ColorImage::new([width, height], pixels));
        times.push(start.elapsed());
    }
    middle(times)
}

fn main() {
    let setup = WgpuSetup::CreateNew(WgpuSetupCreateNew::without_display_handle());
    let gpu = create_render_state(setup, RendererOptions::PREDICTABLE);
    println!("{}", gpu.adapter.get_info().name);
    println!("ms a frame     pass   filmed   copy from the GPU");
    for size in [[1920, 1080], [2560, 1440]] {
        let (plain, filmed) = (passes(size, false), passes(size, true));
        let copy = copies(&gpu.device, &gpu.queue, size);
        println!(
            "{} x {}  {plain:>6.2}  {filmed:>7.2}  {copy:>18.2}",
            size[0], size[1]
        );
    }
}
