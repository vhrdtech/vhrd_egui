//! Batches that go from one window to another (PLT-25): two egui renderers on one device, each with a context of its
//! own. The threads' interleavings are played out by callbacks that run a step of the other window at a fixed point.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use egui::{Color32, ColorImage, Context, Rect, Shape, pos2, vec2};
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use ve_basics::trim::{self, TrimLevel};
use ve_gpu::headless::{Headless, HeadlessOptions};
use ve_gpu::{Batch, RectStyle};
use ve_theme::Tokens;

use crate::scenes::ALL;

const RED: Color32 = Color32::from_rgb(220, 30, 30);
const BLUE: Color32 = Color32::from_rgb(30, 30, 220);

type Step = Mutex<Option<Box<dyn FnOnce() + Send>>>;

/// Runs a step of another window inside a frame of this one, once.
#[derive(Default)]
struct Meanwhile {
    in_prepare: Step,
    in_paint: Step,
}

fn run(step: &Step) {
    let step = step.lock().expect("no step panicked").take();
    if let Some(step) = step {
        step();
    }
}

impl CallbackTrait for Meanwhile {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        _resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        run(&self.in_prepare);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        _pass: &mut wgpu::RenderPass<'static>,
        _resources: &CallbackResources,
    ) {
        run(&self.in_paint);
    }
}

fn while_preparing(step: impl FnOnce() + Send + 'static) -> Shape {
    shape(Meanwhile {
        in_prepare: Mutex::new(Some(Box::new(step))),
        ..Meanwhile::default()
    })
}

fn while_painting(step: impl FnOnce() + Send + 'static) -> Shape {
    shape(Meanwhile {
        in_paint: Mutex::new(Some(Box::new(step))),
        ..Meanwhile::default()
    })
}

fn shape(meanwhile: Meanwhile) -> Shape {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(64.0, 48.0));
    Shape::Callback(egui_wgpu::Callback::new_paint_callback(rect, meanwhile))
}

/// Two windows of `size_px` on one device.
fn two_windows(size_px: [u32; 2]) -> [(Headless, Context); 2] {
    let first = Headless::new(HeadlessOptions {
        size_px,
        ..HeadlessOptions::default()
    })
    .expect("a wgpu adapter: the software one at least");
    let second = first.another_window();
    [(first, Context::default()), (second, Context::default())]
}

/// A frame of `window` with `batch` as it is.
fn show((window, ctx): &mut (Headless, Context), batch: &Batch) -> ColorImage {
    window
        .frame(ctx, |ui| {
            ui.painter().add(batch.paint(ui.max_rect()));
        })
        .expect("a frame");
    window.read().expect("the pixels")
}

fn count(img: &ColorImage, c: Color32) -> usize {
    img.pixels().iter().filter(|p| **p == c).count()
}

/// A batch of `n` rects of 4 by 4 pixels in a row.
fn squares(n: usize, color: Color32) -> Batch {
    let mut batch = Batch::new();
    fill(&mut batch, n, color);
    batch
}

fn fill(batch: &mut Batch, n: usize, color: Color32) {
    for i in 0..n {
        let at = pos2((i % 8) as f32 * 8.0, ((i / 8) % 6) as f32 * 8.0);
        batch.rect(
            Rect::from_min_size(at, vec2(4.0, 4.0)),
            &RectStyle::filled(color),
        );
    }
}

#[test]
fn a_batch_looks_the_same_in_the_window_it_moved_to() {
    let palette = Tokens::dark().colors;
    for (name, scene) in ALL {
        let [mut old, mut new] = two_windows([480, 320]);
        let mut batch = Batch::new();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(480.0, 320.0));
        scene(&mut batch, rect, &palette, 1.0);
        let before = show(&mut old, &batch);
        assert!(
            before.pixels().iter().any(|p| *p != Color32::BLACK),
            "{name} draws something"
        );
        // both windows are at their first frame: the counts are equal, the frames are not
        let after = show(&mut new, &batch);
        assert!(before == after, "{name} is the same in the other window");
        let back = show(&mut old, &batch);
        assert!(before == back, "{name} is the same back in the first");
    }
}

#[test]
fn a_moved_batch_reads_its_own_place_not_the_old_windows() {
    let [mut old, mut new] = two_windows([64, 48]);
    let (first, second) = (squares(5, BLUE), squares(3, RED));
    let (window, ctx) = &mut old;
    window
        .frame(ctx, |ui| {
            ui.painter().add(first.paint(ui.max_rect()));
            ui.painter().add(second.paint(ui.max_rect()));
        })
        .expect("a frame");
    // behind five others there, the first here
    let img = show(&mut new, &second);
    assert_eq!(count(&img, RED), 3 * 16);
    assert_eq!(count(&img, BLUE), 0);
}

#[test]
fn a_batch_painted_elsewhere_while_a_frame_is_drawn_is_left_out_of_it() {
    let [(mut old, old_ctx), mut new] = two_windows([64, 48]);
    let batch = Arc::new(Mutex::new(squares(3, RED)));
    let moved = Arc::clone(&batch);
    // the old window has uploaded three squares and is about to draw them
    let meanwhile = while_painting(move || {
        let mut batch = moved.lock().expect("no other holder");
        batch.clear();
        // more than any buffer of the old window has room for
        fill(&mut batch, 4000, BLUE);
        drop(batch.paint(Rect::EVERYTHING));
    });
    old.frame(&old_ctx, |ui| {
        ui.painter().add(meanwhile.clone());
        let shape = batch.lock().expect("no other holder").paint(ui.max_rect());
        ui.painter().add(shape);
    })
    .expect("a frame");
    let img = old.read().expect("the pixels");
    assert_eq!(count(&img, RED) + count(&img, BLUE), 0, "it left");
    let img = show(&mut new, &batch.lock().expect("no other holder"));
    assert_eq!(count(&img, BLUE), 48 * 16, "all of it is in the new window");
}

#[test]
fn the_old_windows_last_frame_takes_nothing_from_the_new_one() {
    let [(mut old, old_ctx), (mut new, new_ctx)] = two_windows([64, 48]);
    let batch = squares(3, RED);
    // the old window's last pass is done, its picture is drawn in the middle of the new window's first
    let last = old_ctx.run_ui(old.raw_input(), |ui| {
        ui.painter().add(batch.paint(ui.max_rect()));
    });
    let old_picture = Arc::new(Mutex::new(None));
    let picture = Arc::clone(&old_picture);
    let meanwhile = while_preparing(move || {
        old.paint(&old_ctx, last, Instant::now())
            .expect("the old window's frame");
        *picture.lock().expect("no other holder") = Some(old.read().expect("the pixels"));
    });
    new.frame(&new_ctx, |ui| {
        ui.painter().add(batch.paint(ui.max_rect()));
        ui.painter().add(meanwhile.clone());
    })
    .expect("a frame");
    let img = new.read().expect("the pixels");
    assert_eq!(count(&img, RED), 3 * 16, "the new window has it");
    let old_picture = old_picture.lock().expect("no other holder").take();
    let old_picture = old_picture.expect("the old window drew");
    assert_eq!(count(&old_picture, RED), 3 * 16, "the old one had it too");
}

#[test]
fn each_window_lists_its_own_buffers_and_frees_them_by_its_own_trim() {
    let mut windows = two_windows([64, 48]);
    for (window, ctx) in &windows {
        ve_gpu::install(ctx, window.render_state());
    }
    let bytes = |ctx: &Context| {
        let mut parts = trim::parts(ctx);
        parts.retain(|p| p.name == ve_gpu::TRIM_NAME);
        assert_eq!(parts.len(), 1, "a window lists its own buffers alone");
        parts[0].bytes
    };
    let [old, new] = &mut windows;
    let batch = squares(4000, RED);
    let fresh = bytes(&new.1);
    let before = show(old, &batch);
    assert_eq!(
        bytes(&new.1),
        fresh,
        "nothing is uploaded where it is not drawn"
    );
    let after = show(new, &batch);
    assert!(before == after, "the same picture in the new window");

    let report = trim::run(&old.1, TrimLevel::Pressure);
    let part = report.part(ve_gpu::TRIM_NAME).expect("in the report");
    assert!(part.freed > 0, "the old window's copy goes: {part:?}");
    assert!(
        bytes(&new.1) > part.after,
        "the new window keeps its own copy"
    );
    let still = show(new, &batch);
    assert!(
        before == still,
        "the old window's trim changes nothing here"
    );

    let [(window, ctx), _] = windows;
    drop(window);
    assert!(
        trim::parts(&ctx)
            .iter()
            .all(|p| p.name != ve_gpu::TRIM_NAME),
        "a closed window's buffers are in no list"
    );
}

#[test]
fn a_batch_dropped_on_another_thread_does_not_wait_for_the_window_that_draws_it() {
    let [(mut window, ctx), _] = two_windows([64, 48]);
    let batch = Arc::new(Mutex::new(Some(squares(3, RED))));
    let dropped = Arc::clone(&batch);
    // joined inside the frame, whose renderer is locked: a drop that wanted it would never end
    let meanwhile = while_painting(move || {
        let gone = std::thread::spawn(move || drop(dropped.lock().expect("free").take()));
        gone.join().expect("the drop does not panic");
    });
    window
        .frame(&ctx, |ui| {
            ui.painter().add(meanwhile.clone());
            if let Some(batch) = &*batch.lock().expect("free") {
                ui.painter().add(batch.paint(ui.max_rect()));
            }
        })
        .expect("a frame");
    let img = window.read().expect("the pixels");
    assert_eq!(count(&img, RED), 3 * 16, "the frame under way is whole");
}

/// Counts the warnings about a missing [`ve_gpu::install`].
struct Warnings(AtomicUsize);

static WARNINGS: Warnings = Warnings(AtomicUsize::new(0));

impl log::Log for Warnings {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        if record.level() == log::Level::Warn
            && record.args().to_string().contains("ve_gpu::install")
        {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn flush(&self) {}
}

#[test]
fn a_window_without_ve_gpu_says_so_once() {
    log::set_logger(&WARNINGS).expect("the only logger of these tests");
    log::set_max_level(log::LevelFilter::Warn);
    let [(mut window, ctx), _] = two_windows([64, 48]);
    let rs = window.render_state().clone();
    *rs.renderer.write() = egui_wgpu::Renderer::new(
        &rs.device,
        rs.target_format,
        egui_wgpu::RendererOptions::PREDICTABLE,
    );
    let batches = [squares(3, RED), squares(2, BLUE)];
    for _ in 0..2 {
        window
            .frame(&ctx, |ui| {
                for batch in &batches {
                    ui.painter().add(batch.paint(ui.max_rect()));
                }
            })
            .expect("a frame");
    }
    assert_eq!(WARNINGS.0.load(Ordering::Relaxed), 1);

    ve_gpu::install(&ctx, &rs);
    let mut window = (window, ctx);
    assert_eq!(count(&show(&mut window, &batches[0]), RED), 3 * 16);
}
