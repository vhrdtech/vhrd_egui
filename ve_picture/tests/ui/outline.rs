//! What a path picks.

use egui::{Pos2, Rect, ViewportId, pos2, vec2};
use ve_picture::{MARGIN, Outline, POINTS_MAX, SIDE_MIN, Tool};

const SQUARE: [Pos2; 4] = [
    pos2(0.0, 0.0),
    pos2(100.0, 0.0),
    pos2(100.0, 100.0),
    pos2(0.0, 100.0),
];

fn drawn(tool: Tool, line: &[Pos2]) -> Outline {
    Outline::new(ViewportId::ROOT, tool, line).expect("a drawing")
}

fn cell(x: f32, y: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(10.0, 10.0))
}

#[test]
fn a_rectangle_and_a_lasso_pick_what_they_touch_inside() {
    for outline in [
        drawn(Tool::Rectangle, &[SQUARE[2], SQUARE[0]]),
        drawn(Tool::Lasso, &SQUARE),
    ] {
        let tool = outline.tool;
        assert!(outline.touches(cell(40.0, 40.0)), "{tool:?}: inside");
        assert!(outline.touches(cell(95.0, 50.0)), "{tool:?}: on the line");
        assert!(
            outline.touches(cell(-5.0, 50.0)),
            "{tool:?}: the closing line"
        );
        assert!(!outline.touches(cell(102.0, 50.0)), "{tool:?}: beside it");
        let around = Rect::from_min_max(pos2(-50.0, -50.0), pos2(200.0, 200.0));
        assert!(outline.touches(around), "{tool:?}: around it");
    }
}

#[test]
fn a_stroke_picks_what_its_line_touches() {
    let stroke = drawn(Tool::Stroke, &SQUARE);
    assert!(!stroke.is_closed());
    assert!(stroke.touches(cell(50.0, -5.0)), "on the line");
    assert!(!stroke.touches(cell(40.0, 40.0)), "between its parts");
    assert!(!stroke.touches(cell(-5.0, 50.0)), "its ends are not joined");
    let through = drawn(Tool::Stroke, &[pos2(0.0, 0.0), pos2(100.0, 100.0)]);
    assert!(through.touches(cell(45.0, 45.0)), "between two points");
    assert!(!through.touches(cell(60.0, 40.0)), "in its bounds only");
}

#[test]
fn a_lasso_that_bends_in_leaves_the_bay_out() {
    let bay = [
        pos2(0.0, 0.0),
        pos2(100.0, 0.0),
        pos2(100.0, 100.0),
        pos2(50.0, 20.0),
        pos2(0.0, 100.0),
    ];
    let lasso = drawn(Tool::Lasso, &bay);
    assert!(lasso.touches(cell(5.0, 5.0)));
    assert!(!lasso.touches(cell(45.0, 80.0)));
}

#[test]
fn nothing_is_never_picked() {
    for tool in [Tool::Rectangle, Tool::Lasso, Tool::Stroke] {
        let outline = drawn(tool, &SQUARE);
        assert!(!outline.touches(Rect::NOTHING), "{tool:?}");
        assert!(!outline.touches(Rect::NAN), "{tool:?}");
        assert!(outline.touches(Rect::EVERYTHING), "{tool:?}");
    }
}

#[test]
fn a_picture_goes_a_margin_around_a_line_but_not_a_rectangle() {
    let beside = pos2(100.0 + MARGIN / 2.0, 50.0);
    assert!(!drawn(Tool::Rectangle, &SQUARE).contains(beside));
    assert!(drawn(Tool::Lasso, &SQUARE).contains(beside));
    let stroke = drawn(Tool::Stroke, &SQUARE);
    assert!(stroke.contains(beside));
    assert!(!stroke.contains(pos2(50.0, 50.0)));
}

#[test]
fn a_flat_rectangle_has_a_side_and_a_click_is_none() {
    let flat = drawn(Tool::Rectangle, &[pos2(10.0, 50.0), pos2(90.0, 50.0)]);
    assert_eq!(flat.bounds().height(), SIDE_MIN);
    assert_eq!(flat.points().len(), 4);
    // a hand that shakes on a click
    let shaken = [pos2(10.0, 10.0), pos2(13.0, 10.0), pos2(10.0, 13.0)].repeat(9);
    for tool in [Tool::Rectangle, Tool::Lasso, Tool::Stroke] {
        assert!(Outline::new(ViewportId::ROOT, tool, &shaken).is_none());
        assert!(Outline::new(ViewportId::ROOT, tool, &SQUARE[..1]).is_none());
        assert!(Outline::new(ViewportId::ROOT, tool, &[]).is_none());
    }
}

#[test]
fn points_are_limited_and_finite() {
    let mut long: Vec<Pos2> = (0..5_000_u16)
        .map(|i| pos2(f32::from(i) * 4.0, 0.0))
        .collect();
    long.push(Pos2::NAN);
    long.push(pos2(f32::INFINITY, 0.0));
    for tool in [Tool::Rectangle, Tool::Lasso, Tool::Stroke] {
        let outline = drawn(tool, &long);
        assert!(outline.points().len() <= POINTS_MAX, "{tool:?}");
        assert!(outline.points().iter().all(|p| p.is_finite()), "{tool:?}");
    }
}
