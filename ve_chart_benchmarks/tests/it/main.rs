//! What a warm frame allocates, counted by `ve_alloc_count` installed as this binary's allocator.

use ve_alloc_count::{CountingAlloc, thread_allocs};
use ve_chart::{Layout, Words, check, hit};
use ve_chart_benchmarks::{canvas, charts};

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

/// Enough for every reduction to be at work, and quick to make in a debug build.
const POINTS: usize = 400_000;

#[test]
fn a_warm_frame_allocates_nothing_and_follows_its_pixels() {
    let before = thread_allocs();
    drop(std::hint::black_box(vec![0u8; 100]));
    assert!(thread_allocs() > before, "the allocator counts");
    let words = Words::default();
    let canvas = canvas(&words);
    for (name, chart) in charts(POINTS) {
        let mut layout = Layout::new();
        for _ in 0..2 {
            layout.update(&chart, &canvas).unwrap();
        }
        let ctx = egui::Context::default();
        let colours = ve_chart::Palette::DARK;
        let mut painter = ve_chart_ui::ChartPainter::default();
        let mut on_paint = 0;
        // the fonts are there from the first pass on
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let paint = ve_chart_ui::Paint {
                palette: &colours,
                lit: &[],
            };
            let mut build = || painter.build(ui.ctx(), layout.scene(), paint, egui::Pos2::ZERO);
            (0..2).for_each(|_| build());
            let before = thread_allocs();
            build();
            on_paint = thread_allocs() - before;
        });
        out.textures_delta.clear();
        assert_eq!(on_paint, 0, "{name} painted");
        let before = thread_allocs();
        layout.update(&chart, &canvas).unwrap();
        hit(&chart, layout.scene(), [900.0, 300.0], 12.0);
        assert_eq!(thread_allocs() - before, 0, "{name}");
        assert_eq!(check(&chart, layout.scene()), [], "{name}");
    }
}
