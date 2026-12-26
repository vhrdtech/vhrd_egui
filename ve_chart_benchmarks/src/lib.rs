//! The charts that the benchmarks and the allocation test lay out.

use ve_chart::{
    Axis, Bins, Canvas, Cells, Chart, Column, Folds, Grow, Layer, Look, Mark, Pane, Scale, Series,
    Shades, Span, Words, Xy,
};

/// Values that look like noise and are the same in every run.
fn noise(i: usize) -> f64 {
    let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 11) as f64 / (1u64 << 53) as f64 - 0.5
}

/// A slow wave with noise on it.
fn wave(i: usize, len: usize) -> f64 {
    let t = i as f64 / len as f64 * 6.0;
    (t - t.floor() - 0.5).abs() * 4.0 - 1.0 + noise(i) * 0.3
}

/// A picture as wide as a desk's screen, two device pixels a point.
pub fn canvas(words: &Words) -> Canvas<'_> {
    Canvas {
        pixels: 2.0,
        ..Canvas::new([1_500.0, 600.0], words)
    }
}

/// A chart of `mark` over `x`.
fn one(x: Axis, y: Axis, mark: Mark) -> Chart {
    Chart::new([Pane::new(
        Xy::new(x, y),
        [Layer::new("samples", mark, Look::series(0))],
    )])
}

/// `count` frames of eight senders over time, with a pause folded, a note, and a colour for each where
/// `is_coloured`.
fn frames(count: usize, is_coloured: bool) -> Chart {
    let pause = 1_000.0;
    let boxes = (0..count).map(|i| {
        let from = i as f64 + if i < count / 2 { 0.0 } else { pause };
        let row = (i % 8) as f64;
        [[from, row - 0.4], [from + 0.8, row + 0.4]]
    });
    let half = (count / 2) as f64;
    let folds = Folds::new([[half, half + pause - 1.0]]).expect("one stretch");
    let time = Axis::new("Time", "s").folded(folds);
    let names = Axis::of_names("Sender", (0..8).map(|i| format!("sender {i}")));
    let layer = Layer::new(
        "frames",
        Mark::Boxes(boxes.collect::<Vec<_>>().into()),
        Look::series(0),
    );
    let layer = if is_coloured {
        let shades = Shades::new((0..count).map(noise).collect(), Axis::new("Load", "%"));
        layer.shaded(shades.expect("values with a place"))
    } else {
        layer
    };
    Chart::new([Pane::new(Xy::new(time, names), [layer])]).notes(["One pause is folded."])
}

/// Every chart with `len` points, by name.
pub fn charts(len: usize) -> Vec<(&'static str, Chart)> {
    let step = 1e-6;
    let end = len as f64 * step;
    let y: Column = (0..len).map(|i| wave(i, len)).collect();
    let even = Column::Even {
        start: 0.0,
        step,
        len,
    };
    let uneven: Column = (0..len).map(|i| (i as f64 + noise(i)) * step).collect();
    let series = |x: Column| Series::new(x, y.clone()).expect("two columns of one length");
    let time = || Axis::new("Time", "s");
    let volts = || Axis::new("Voltage", "V");
    let samples = series(even.clone());
    let part = Span::new(end * 0.4, end * 0.41).expect("a span");
    let edges = Column::Even {
        start: 0.0,
        step,
        len: len + 1,
    };
    let counts: Column = (0..len).map(|i| (noise(i).abs() * 90.0).floor()).collect();
    let bins = Bins::new(edges, counts).expect("an edge more than heights");
    // a spiral that turns back all the time: x is not sorted
    let turn = |i: usize, shift: f64| {
        let t = i as f64 / len as f64 * 40.0 + shift;
        ((t - t.floor() - 0.5).abs() * 4.0 - 1.0) * (i as f64 / len as f64)
    };
    let spiral = Series::new(
        (0..len).map(|i| turn(i, 0.0)).collect::<Column>(),
        (0..len).map(|i| turn(i, 0.25)).collect::<Column>(),
    )
    .expect("two columns of one length");
    let cloud = Series::new(
        (0..len).map(noise).collect::<Column>(),
        (0..len).map(|i| noise(i + len)).collect::<Column>(),
    )
    .expect("two columns of one length");
    let side = (len as f64).sqrt() as usize;
    let edges = || Column::Even {
        start: 0.0,
        step: 1.0,
        len: side + 1,
    };
    let values = (0..side * side)
        .map(|i| (noise(i).abs() * 50.0).floor())
        .collect();
    let heat = Axis::new("Hits", "counts").scale(Scale::Log);
    let cells = Cells::new(edges(), edges(), values, heat).expect("a value for each cell");
    let none = Series::new(Vec::new(), Vec::new()).expect("two empty columns");
    vec![
        ("axes alone", one(time(), volts(), Mark::Line(none))),
        (
            "line, even samples",
            one(time(), volts(), Mark::Line(samples.clone())),
        ),
        (
            "line, 1 % of it",
            one(time().over(part), volts(), Mark::Line(samples)),
        ),
        (
            "line, own times",
            one(time(), volts(), Mark::Line(series(uneven))),
        ),
        (
            "bars",
            one(
                time(),
                Axis::new("Hits", "counts"),
                Mark::Bars {
                    bins,
                    grow: Grow::Up,
                },
            ),
        ),
        ("unsorted curve", one(volts(), volts(), Mark::Line(spiral))),
        ("unsorted noise", one(volts(), volts(), Mark::Line(cloud))),
        ("frames", frames(len, false)),
        // a frame reads the colour of each one
        ("coloured frames, 1 % as many", frames(len / 100, true)),
        (
            "cells",
            one(
                Axis::new("Row", ""),
                Axis::new("Column", ""),
                Mark::Cells {
                    cells,
                    written: false,
                },
            ),
        ),
    ]
}
