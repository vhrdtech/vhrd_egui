//! The time of a warm frame of 10 million points, of its shapes for egui and of a hit test in it, against the budget of 1 ms.
//!
//! `cargo bench -p ve_chart_benchmarks`

use std::hint::black_box;
use std::time::{Duration, Instant};

use egui::{Context, Pos2, RawInput};
use ve_chart::{Layout, Palette, Words, hit};
use ve_chart_benchmarks::{canvas, charts};
use ve_chart_ui::{ChartPainter, Paint};

const POINTS: usize = 10_000_000;
const WARM: usize = 5;
const FRAMES: usize = 60;
const BUDGET: Duration = Duration::from_millis(1);

/// The median and the least time of a run: on a busy PC the least is nearer to the code's own.
fn times(run: impl FnMut()) -> [Duration; 2] {
    let mut run = run;
    let mut times: Vec<Duration> = (0..WARM + FRAMES)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed()
        })
        .skip(WARM)
        .collect();
    times.sort_unstable();
    [times[times.len() / 2], times[0]]
}

fn main() {
    let start = Instant::now();
    let charts = charts(POINTS);
    println!(
        "{POINTS} points a chart, all made in {:.1?}; the budget of a frame is {BUDGET:?}",
        start.elapsed()
    );
    let words = Words::default();
    let canvas = canvas(&words);
    for (name, chart) in &charts {
        let mut layout = Layout::new();
        let [frame, least] = times(|| {
            layout
                .update(black_box(chart), &canvas)
                .expect("a chart with room");
        });
        let scene = layout.scene();
        let [w, h] = canvas.size;
        let [find, _] = times(|| {
            black_box(hit(chart, scene, black_box([w * 0.6, h * 0.45]), 12.0));
        });
        let mut paint = Duration::ZERO;
        let mut painter = ChartPainter::default();
        let mut out = Context::default().run_ui(RawInput::default(), |ui| {
            let how = Paint {
                palette: &Palette::DARK,
                lit: &[],
            };
            paint = times(|| painter.build(ui.ctx(), black_box(scene), how, Pos2::ZERO))[0];
        });
        out.textures_delta.clear();
        let verdict = if frame + paint <= BUDGET {
            "within"
        } else {
            "OVER"
        };
        println!(
            "{name:20} frame {frame:>9.1?} least {least:>9.1?}  paint {paint:>9.1?} {verdict:6}  hit {find:>10.1?}  shapes {}",
            scene.shapes().len()
        );
    }
}
