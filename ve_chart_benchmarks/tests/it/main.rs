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
        let before = thread_allocs();
        layout.update(&chart, &canvas).unwrap();
        hit(&chart, layout.scene(), [900.0, 300.0], 12.0);
        assert_eq!(thread_allocs() - before, 0, "{name}");
        assert_eq!(check(&chart, layout.scene()), [], "{name}");
    }
}
