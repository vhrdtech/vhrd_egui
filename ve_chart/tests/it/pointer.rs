//! What the pointer finds, and a chart in words.

use ve_chart::{Chart, GapWhy, Mark, Reading, Side, describe, hit, read, rows_between};

use crate::charts::{all, data_plot, even, histogram, lay_out, maps, noise, smith, span};

/// Where a point of the first pane is on screen.
fn px(chart: &Chart, size: [f32; 2], point: [f64; 2]) -> [f32; 2] {
    let scene = lay_out(chart, size);
    scene.panes()[0]
        .place
        .px(Side::Left, point)
        .unwrap()
        .map(|v| v as f32)
}

#[test]
fn every_row_drawn_is_found_where_it_is() {
    for (name, chart, size) in all() {
        let scene = lay_out(&chart, size);
        for (pane, p) in chart.panes.iter().enumerate() {
            for (layer, l) in p.layers.iter().enumerate() {
                let (ve_chart::Mark::Line(s) | ve_chart::Mark::Points(s)) = &l.mark else {
                    continue;
                };
                if s.len() > 1_000 {
                    continue;
                }
                for row in (0..s.len()).filter(|r| s.gaps().iter().all(|g| !g.rows.contains(r))) {
                    let [x, y] = s.point(row);
                    let at = scene.panes()[pane]
                        .place
                        .px(l.side, [x, y + l.lift])
                        .unwrap()
                        .map(|v| v as f32);
                    let found = hit(&chart, &scene, at, 6.0)
                        .unwrap_or_else(|| panic!("{name} {layer} {row}"));
                    // a point that lies over the row of a line comes before it
                    let is_under_point = matches!(l.mark, Mark::Line(_))
                        && matches!(p.layers[found.layer].mark, Mark::Points(_));
                    assert!(
                        found.distance < 0.01 || is_under_point,
                        "{name} {layer} {row}: {found:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_nearest_of_a_million_is_the_one_a_full_search_finds() {
    let len = 1_000_000;
    let y = (0..len).map(noise).collect::<ve_chart::Column>();
    let s = ve_chart::Series::new(even(0.0, 1.0, len), y).unwrap();
    let points = ve_chart::Layer::new(
        "a",
        ve_chart::Mark::Points(s.clone()),
        ve_chart::Look::series(0),
    );
    let plane = ve_chart::Xy::new(ve_chart::Axis::new("", "s"), ve_chart::Axis::new("", "V"));
    let chart = Chart::new([ve_chart::Pane::new(plane, [points])]);
    let scene = lay_out(&chart, [800.0, 400.0]);
    let place = &scene.panes()[0].place;
    for at in [[300.0f32, 200.0], [512.5, 60.25], [700.0, 340.0]] {
        let away = |row: usize| {
            let [x, y] = place.px(Side::Left, s.point(row)).unwrap();
            libm::hypot(x - f64::from(at[0]), y - f64::from(at[1]))
        };
        let least = (0..len).map(away).fold(f64::INFINITY, f64::min);
        let found = hit(&chart, &scene, at, 10.0).unwrap();
        assert!(
            (f64::from(found.distance) - least).abs() < 1e-6,
            "{found:?}, {least}"
        );
    }
}

#[test]
fn bars_cells_and_lines_are_found_by_where_they_are() {
    let size = [640.0, 320.0];
    let chart = histogram();
    let scene = lay_out(&chart, size);
    let at = |x, y| hit(&chart, &scene, px(&chart, size, [x, y]), 4.0).map(|h| (h.layer, h.row));
    assert_eq!(
        at(-10.5e-9, 100.0),
        Some((1, Some(29))),
        "a bar before the region behind it"
    );
    assert_eq!(
        at(-19.5e-9, 800.0),
        Some((0, None)),
        "over the bars the region"
    );
    assert_eq!(at(-38e-9, 800.0), None);
    assert_eq!(
        at(11e-9, 500.0),
        Some((3, None)),
        "the line of a percentile before all"
    );
    let chart = maps();
    let scene = lay_out(&chart, [640.0, 380.0]);
    let at = px(&chart, [640.0, 380.0], [1.05, 72.0]);
    let found = hit(&chart, &scene, at, 3.0).unwrap();
    assert_eq!((found.layer, found.row), (0, Some(7 * 12)));
}

#[test]
fn a_reading_tells_a_value_or_its_gap() {
    let chart = data_plot();
    let layers = &chart.panes[0].layers;
    let f = |row: i32| 100.0 * libm::exp10(f64::from(row) / 10.0);
    let Some(Reading::Point { row, values }) = read(&layers[0], f(12) * 1.05) else {
        panic!("a point")
    };
    assert_eq!((row, values[0]), (12, f(12)));
    assert_eq!(
        read(&layers[0], f(7)),
        Some(Reading::Gap(GapWhy::NotRecorded))
    );
    assert_eq!(
        read(&layers[0], f(16)),
        Some(Reading::Gap(GapWhy::NotTrusted))
    );
    assert_eq!(
        read(&layers[0], f(5) * 1.02),
        Some(Reading::Gap(GapWhy::NotRecorded)),
        "no value beside a gap"
    );
    assert_eq!(read(&layers[0], 10.0), None, "before the first");
    assert_eq!(
        read(&smith().panes[0].layers[1], 0.0),
        None,
        "no x on a circle"
    );
    assert_eq!(rows_between(&layers[2], [f(3) * 0.99, f(8) * 1.01]), 3..9);
    let bars = &histogram().panes[0].layers[1];
    assert_eq!(rows_between(bars, [-10.5e-9, -8.5e-9]), 29..32);
}

#[test]
fn a_chart_in_words() {
    let text = describe(&data_plot());
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "pane 1: Gain over Frequency");
    assert_eq!(
        lines[1],
        "  before: line, 41 rows, x 100 Hz to 1 MHz, y −33.9811 dB to −1.08572·10⁻⁴ dB, 1 not recorded, 1 not trusted, 1 left out"
    );
    assert_eq!(lines[5], "  limit: rule, y −3 dB");
}

#[test]
fn a_box_and_a_stacked_bar_are_found() {
    let chart = crate::charts::ladder();
    let scene = lay_out(&chart, [760.0, 300.0]);
    let Mark::Boxes(boxes) = &chart.panes[0].layers[1].mark else {
        panic!("boxes")
    };
    let [a, b] = boxes.list()[3];
    let middle = [a[0].midpoint(b[0]), a[1].midpoint(b[1])];
    let px = scene.panes()[0].place.px(Side::Left, middle).unwrap();
    let found = hit(&chart, &scene, px.map(|v| v as f32), 4.0).unwrap();
    assert_eq!((found.layer, found.row), (1, Some(3)));

    let chart = crate::charts::stacked();
    let scene = lay_out(&chart, [640.0, 320.0]);
    let Mark::Bars { bins, .. } = &chart.panes[0].layers[2].mark else {
        panic!("bars")
    };
    let (_, height) = bins.bin(4).unwrap();
    let inside = [4.0, bins.base(4) + height / 2.0];
    let px = scene.panes()[0].place.px(Side::Left, inside).unwrap();
    let found = hit(&chart, &scene, px.map(|v| v as f32), 4.0).unwrap();
    assert_eq!((found.layer, found.row), (2, Some(4)));
    assert_eq!(found.values, [4.0, height]);
}

#[test]
fn areas_and_shaded_marks_give_way_to_a_line_close_by() {
    use ve_chart::{Axis, Circle, Layer, Look, Pane, Series, Shades, Xy};
    let flat = |y: f64| Series::new(vec![0.0, 1.0, 2.0], vec![y; 3]).unwrap();
    let shades = || {
        let values = vec![1.0, 2.0, 3.0];
        Shades::new(values, Axis::new("Heat", "K")).unwrap()
    };
    let look = || Look::series(0).unnamed();
    let discs = [0.0, 1.0, 2.0].map(|x| Circle::new([x, 1.0], 0.1)).to_vec();
    let above = [
        Layer::new("area", Mark::Area(flat(1.0)), look()),
        Layer::new("points", Mark::Points(flat(1.0)), look()).shaded(shades()),
        Layer::new("discs", Mark::Circles(discs), look()).shaded(shades()),
    ];
    for upper in above {
        let name = upper.name.clone();
        let line = Layer::new("line", Mark::Line(flat(1.02)), look());
        let plane = Xy::new(
            Axis::new("Time", "s"),
            Axis::new("Level", "V").over(span(0.0, 2.0)),
        );
        let chart = Chart::new([Pane::new(plane, [line, upper])]);
        let size = [500.0, 300.0];
        let scene = lay_out(&chart, size);
        // on the upper mark, the line a few points off
        let at = px(&chart, size, [1.0, 1.0]);
        let found = hit(&chart, &scene, at, 10.0).unwrap();
        assert_eq!(found.layer, 0, "{name}: {found:?}");
    }
}

#[test]
fn a_point_under_the_pointer_comes_before_a_line_through_it() {
    use ve_chart::{Axis, Layer, Look, Pane, Series, Xy};
    let size = [500.0, 300.0];
    for is_upper in [true, false] {
        let slope = Series::new(vec![0.0, 1.0, 2.0], vec![0.0, 1.0, 2.0]).unwrap();
        let line = Layer::new("line", Mark::Line(slope), Look::series(0));
        let dot = Series::new(vec![1.2], vec![1.2]).unwrap();
        let dot = Layer::new("dot", Mark::Points(dot), Look::series(1).size(8.0));
        let plane = Xy::new(Axis::new("Time", "s"), Axis::new("Level", "V"));
        let layers = if is_upper { [line, dot] } else { [dot, line] };
        let chart = Chart::new([Pane::new(plane, layers)]);
        let scene = lay_out(&chart, size);
        let [x, y] = px(&chart, size, [1.2, 1.2]);
        let name = |at| {
            let found = hit(&chart, &scene, at, 20.0).unwrap();
            chart.panes[0].layers[found.layer].name.clone()
        };
        // on the dot the line is nearer, but for its very middle
        for off in [[0.0, 0.0], [3.0, 0.0], [0.0, 4.0], [-4.0, -2.0]] {
            assert_eq!(
                name([x + off[0], y + off[1]]),
                "dot",
                "{off:?}, upper: {is_upper}"
            );
        }
        // beside it, still within reach of both
        assert_eq!(name([x + 12.0, y]), "line", "upper: {is_upper}");
    }
}
