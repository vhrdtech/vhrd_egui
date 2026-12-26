//! A chart against its picture, the same bytes on every target.
//!
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_chart_kinds --test it` writes the pictures anew, to be looked at.

use std::path::Path;

use ve_chart::{Canvas, Chart, Layout, Palette, Scene, Words, check, svg};

/// Checks `chart` for faults at several sizes, and compares it with `tests/pictures/NAME_paper.svg` and `NAME_dark.svg`
/// at `size` points.
#[expect(
    clippy::disallowed_methods,
    reason = "a test on the desk reads and writes its pictures; it never runs in a browser"
)]
pub fn picture(name: &str, chart: &Chart, size: [f32; 2]) {
    for scale in [0.75, 1.0, 1.6, 3.0] {
        let scene = lay_out(chart, size.map(|side| side * scale));
        assert_eq!(check(chart, &scene), [], "{name} at {scale}");
    }
    let scene = lay_out(chart, size);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
    for (look, palette) in [("paper", Palette::PAPER), ("dark", Palette::DARK)] {
        let picture = svg(&scene, &palette, name);
        let file = folder.join(format!("{name}_{look}.svg"));
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(&file, &picture).unwrap();
        } else {
            let old = std::fs::read_to_string(&file).unwrap_or_default();
            assert!(old == picture, "other than {}", file.display());
        }
    }
}

fn lay_out(chart: &Chart, size: [f32; 2]) -> Scene {
    let words = Words::default();
    let mut layout = Layout::new();
    layout
        .update(chart, &Canvas::new(size, &words))
        .unwrap()
        .clone()
}

#[test]
fn a_plain_chart_passes() {
    use ve_chart::{Axis, Column, Layer, Look, Mark, Pane, Series, Xy};
    let x = Column::Even {
        start: 0.0,
        step: 1.0,
        len: 11,
    };
    let y = (0..11).map(|i| f64::from(i * i)).collect::<Column>();
    let line = Layer::new(
        "square",
        Mark::Line(Series::new(x, y).unwrap()),
        Look::series(0),
    );
    let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Way", "m"));
    picture(
        "plain",
        &Chart::new([Pane::new(plane, [line])]),
        [320.0, 200.0],
    );
}
