//! The renderer's buffers in the trim registry (BAS-13): a trim frees them and the next frame draws the same.

use egui::{Color32, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::wgpu::{WgpuTestRenderer, create_render_state, default_wgpu_setup};
use ve_basics::trim::{self, TrimLevel};
use ve_gpu::{Batch, RectStyle};

/// Rects enough to grow the shape buffer past its starting 64 KiB.
const RECTS: usize = 4000;

fn harness() -> Harness<'static, Batch> {
    let rs = create_render_state(
        default_wgpu_setup(),
        egui_wgpu::RendererOptions::PREDICTABLE,
    );
    let installed = rs.clone();
    let mut h = Harness::builder()
        .with_size(vec2(200.0, 200.0))
        .renderer(WgpuTestRenderer::from_render_state(rs))
        .build_ui_state(
            |ui, batch: &mut Batch| {
                let rect = ui.max_rect();
                batch.clear();
                for i in 0..RECTS {
                    let (x, y) = ((i % 100) as f32 * 2.0, (i / 100) as f32 * 5.0);
                    let cell = Rect::from_min_size(rect.min + vec2(x, y), vec2(1.5, 4.0));
                    batch.rect(
                        cell,
                        &RectStyle::filled(Color32::from_gray((i % 200) as u8 + 40)),
                    );
                }
                ui.painter().add(batch.paint(rect));
            },
            Batch::new(),
        );
    ve_gpu::install(&h.ctx, &installed);
    h.run();
    h
}

#[test]
fn a_trim_frees_the_buffers_and_the_next_frame_looks_the_same() {
    let mut h = harness();
    let before = h.render().expect("the scene renders");

    let hidden = trim::run(&h.ctx, TrimLevel::Hidden);
    let part = hidden
        .part(ve_gpu::TRIM_NAME)
        .expect("ve_gpu is in the report");
    assert!(part.freed > 0, "the staging copies go: {part:?}");

    let pressure = trim::run(&h.ctx, TrimLevel::Pressure);
    let part = pressure
        .part(ve_gpu::TRIM_NAME)
        .expect("ve_gpu is in the report");
    assert!(part.freed > 0, "the grown shape buffer goes: {part:?}");
    assert!(part.after < part.before);

    h.run();
    let after = h.render().expect("the scene renders");
    assert!(
        before == after,
        "the frame after the trim draws the same pixels"
    );
    let grown = trim::parts(&h.ctx)
        .into_iter()
        .find(|p| p.name == ve_gpu::TRIM_NAME)
        .expect("still listed");
    assert!(
        grown.bytes > part.after,
        "the next frame grew the buffers again"
    );
}
