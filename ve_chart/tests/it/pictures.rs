//! The pictures: each chart as SVG against the file beside, the same bytes on every target.
//!
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_chart --test it pictures` writes them anew, to be looked at.

use std::path::Path;

use ve_chart::{
    Canvas, Fault, Layout, NameFit, Palette, Words, check, check_palette, check_still, svg,
};

use crate::charts::{all, lay_out, lay_out_with};

#[expect(
    clippy::disallowed_methods,
    reason = "a test on the desk reads and writes its pictures; it never runs in a browser"
)]
#[test]
fn every_chart_is_its_picture() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
    let is_update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut changed = Vec::new();
    for (name, chart, size) in all() {
        let looks = [
            ("paper", Palette::PAPER, NameFit::Whole),
            ("dark", Palette::DARK, NameFit::Cut),
        ];
        for (look, palette, name_fit) in looks {
            let scene = lay_out_with(&chart, size, name_fit);
            assert_eq!(check(&chart, &scene), [], "{name}, {look}");
            let picture = svg(&scene, &palette, name);
            let file = folder.join(format!("{name}_{look}.svg"));
            if is_update {
                std::fs::write(&file, &picture).unwrap();
            } else if std::fs::read_to_string(&file).ok().as_ref() != Some(&picture) {
                changed.push(file);
            }
        }
    }
    assert!(changed.is_empty(), "other than the file: {changed:#?}");
}

#[test]
fn no_chart_has_a_fault_at_any_size() {
    for (name, chart, [w, h]) in all() {
        // three quarters of the small one have no height for two numbers
        for scale in [0.75, 1.0, 1.6, 3.0].into_iter().filter(|s| w * s >= 200.0) {
            let scene = lay_out(&chart, [w * scale, h * scale]);
            assert_eq!(check(&chart, &scene), [], "{name} at {scale}");
        }
    }
}

#[test]
fn every_palette_can_be_read() {
    for palette in [Palette::PAPER, Palette::LIGHT, Palette::DARK] {
        assert_eq!(check_palette(&palette), []);
    }
    let faint = Palette {
        text: [180; 3],
        series: [[230, 40, 30]; 5],
        ..Palette::PAPER
    };
    let faults = check_palette(&faint);
    assert!(matches!(faults[0], Fault::Faint { .. }));
    assert!(faults.contains(&Fault::Alarming { series: 0 }));
}

#[test]
fn a_pane_stays_when_its_values_change() {
    let words = Words::default();
    let canvas = Canvas::new([640.0, 360.0], &words);
    let mut layout = Layout::new();
    let chart = |most: f64| {
        let s = crate::charts::series(crate::charts::even(0.0, 1.0, 50), |x| x * most);
        let line = ve_chart::Layer::new("live", ve_chart::Mark::Line(s), ve_chart::Look::series(0));
        let plane = ve_chart::Xy::new(
            ve_chart::Axis::new("Time", "s"),
            ve_chart::Axis::new("Current", "A"),
        );
        ve_chart::Chart::new([ve_chart::Pane::new(plane, [line])])
    };
    let wide = layout.update(&chart(-123.456), &canvas).unwrap().clone();
    for most in [1e-3, 0.02, 7.0, 99.0] {
        let after = layout.update(&chart(most), &canvas).unwrap();
        assert_eq!(check_still(&wide, after), [], "{most}");
    }
    let small = layout
        .update(&chart(1.0), &Canvas::new([500.0, 360.0], &words))
        .unwrap();
    assert_eq!(check_still(&wide, small), [Fault::Moved { pane: 0 }]);
}

#[test]
fn a_fine_grid_is_a_setting() {
    let (_, mut chart, size) = all().into_iter().next().unwrap();
    let count = |chart: &ve_chart::Chart| {
        let scene = lay_out(chart, size);
        let fine = ve_chart::Part::Grid(ve_chart::Weight::Fine);
        scene.shapes().iter().filter(|s| s.part == fine).count()
    };
    assert_eq!(count(&chart), 1);
    chart.fine_lines = false;
    assert_eq!(count(&chart), 0);
}
