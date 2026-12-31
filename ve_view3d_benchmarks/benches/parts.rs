//! 64 moving parts in a view and 64 poses in a page, on the software adapter and the GPU. Prints medians.
//!
//! `cargo bench -p ve_view3d_benchmarks [-- --gpu | --software]`

use std::time::{Duration, Instant};

use egui::{Context, vec2};
use egui_wgpu::{RenderState, wgpu};
use ve_gpu::headless::{AdapterPick, Headless, HeadlessOptions};
use ve_view3d::glam::{EulerRot, Quat, Vec3};
use ve_view3d::{Camera, Cell, CellLook, Cells, Model, Part, Stats, View3d, ViewPreset, shapes};

const COUNT: u32 = 64;
const WARM: u32 = 10;
const FRAMES: u32 = 200;

fn turn(i: u32, time: f32) -> Quat {
    let t = i as f32 + time;
    Quat::from_euler(EulerRot::ZYX, t * 2.4, t * 1.7, t * 0.9)
}

fn median(mut v: Vec<Duration>) -> f64 {
    v.sort();
    v.get(v.len() / 2).map_or(0.0, |d| d.as_secs_f64() * 1e3)
}

/// Time `draw` until it returns and until the GPU is done, over [`FRAMES`].
fn measure(rs: &RenderState, mut draw: impl FnMut(f32)) -> (f64, f64) {
    let (mut cpu, mut done) = (Vec::new(), Vec::new());
    for frame in 0..WARM + FRAMES {
        let start = Instant::now();
        draw(frame as f32 * 0.01);
        let submitted = start.elapsed();
        rs.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes");
        if frame >= WARM {
            cpu.push(submitted);
            done.push(start.elapsed());
        }
    }
    (median(cpu), median(done))
}

fn print(name: &str, (cpu, done): (f64, f64), stats: Stats) {
    let passes = stats.passes.max(1);
    println!(
        "  {name:<28} cpu {cpu:.3} ms, done {done:.3} ms | per pass {} draws, {} bytes | {} upload, {} bytes",
        stats.draws / passes,
        stats.part_bytes / passes,
        stats.uploads,
        stats.scene_bytes
    );
}

fn run(adapter: AdapterPick) {
    let gpu = match Headless::new(HeadlessOptions {
        adapter,
        ..HeadlessOptions::default()
    }) {
        Ok(gpu) => gpu,
        Err(e) => {
            println!("{adapter:?}: skipped: {e}");
            return;
        }
    };
    let rs = gpu.render_state();
    println!("{}", gpu.adapter_name());
    let ctx = Context::default();
    let model = Model::new(shapes::orientation());

    let mut view = View3d::new(rs);
    view.set_model(&model);
    let parts = |time: f32| -> Vec<Part> {
        let one = |i: u32| {
            let at = Vec3::new((i % 8) as f32 - 3.5, (i / 8) as f32 - 3.5, 0.0) * 3.0;
            let part = Part::mesh(shapes::ORIENTATION_BODY).with_lines(0);
            part.turned(turn(i, time)).at(at)
        };
        (0..COUNT).map(one).collect()
    };
    view.parts = Some(parts(0.0));
    view.view(ViewPreset::Iso);
    let times = measure(rs, |time| {
        view.parts = Some(parts(time));
        view.render_offscreen(&ctx, vec2(1280.0, 720.0))
            .expect("a graphics device");
    });
    print("64 parts moving, 1280 x 720", times, view.stats());

    let mut cells = Cells::new(rs);
    let page = cells.page(128);
    let look = CellLook {
        camera: Camera::default(),
        pixels_per_point: 1.0,
    };
    let times = measure(rs, |time| {
        let poses: Vec<_> = (0..COUNT).map(|i| Cell::new(i, turn(i, time))).collect();
        cells
            .draw(&page, &model, &look, &poses)
            .expect("a page of this device");
    });
    print("64 cells of 128 x 128", times, cells.stats());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if !has("--gpu") {
        run(AdapterPick::Software);
    }
    if !has("--software") {
        run(AdapterPick::Gpu);
    }
}
