//! Where the menu of a drawing goes.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use ve_picture::{GAP, beside};

const WINDOW: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(800.0, 600.0),
};
const MENU: Vec2 = vec2(200.0, 150.0);

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

#[test]
fn the_first_side_with_room_gets_the_menu() {
    let cases = [
        // room everywhere: right
        (rect(300.0, 200.0, 500.0, 300.0), pos2(500.0 + GAP, 200.0)),
        // none on the right: left
        (rect(300.0, 200.0, 700.0, 300.0), pos2(100.0 - GAP, 200.0)),
        // none beside it: below
        (rect(100.0, 100.0, 750.0, 300.0), pos2(100.0, 300.0 + GAP)),
        // only above
        (rect(100.0, 300.0, 750.0, 590.0), pos2(100.0, 150.0 - GAP)),
    ];
    for (drawing, at) in cases {
        assert_eq!(beside(drawing, MENU, WINDOW), at, "{drawing}");
    }
}

#[test]
fn a_menu_beside_a_low_drawing_stays_in_the_window() {
    let drawing = rect(300.0, 550.0, 400.0, 590.0);
    assert_eq!(beside(drawing, MENU, WINDOW), pos2(400.0 + GAP, 450.0));
}

#[test]
fn without_room_it_goes_to_the_corner_farthest_from_the_centre() {
    let cases = [
        (rect(50.0, 50.0, 700.0, 500.0), pos2(600.0, 450.0)),
        (rect(100.0, 100.0, 790.0, 590.0), pos2(0.0, 0.0)),
        (rect(50.0, 100.0, 700.0, 590.0), pos2(600.0, 0.0)),
        (rect(100.0, 10.0, 790.0, 500.0), pos2(0.0, 450.0)),
    ];
    for (drawing, at) in cases {
        assert_eq!(beside(drawing, MENU, WINDOW), at, "{drawing}");
    }
}

/// Every drawing on a grid: covered only when no side has room, and always whole in the window.
#[test]
fn the_menu_covers_a_drawing_only_without_room() {
    let steps = |to: u8| (0..=to).map(|i| f32::from(i) * 50.0);
    for left in steps(15) {
        for top in steps(11) {
            for size in [vec2(20.0, 20.0), vec2(420.0, 90.0), vec2(600.0, 460.0)] {
                let drawing = Rect::from_min_size(pos2(left, top), size).intersect(WINDOW);
                let menu = Rect::from_min_size(beside(drawing, MENU, WINDOW), MENU);
                assert!(WINDOW.contains_rect(menu), "{drawing}: {menu}");
                let room = (WINDOW.right() - drawing.right()).max(drawing.left()) >= MENU.x + GAP
                    || (WINDOW.bottom() - drawing.bottom()).max(drawing.top()) >= MENU.y + GAP;
                assert!(!room || !menu.intersects(drawing), "{drawing}: {menu}");
            }
        }
    }
}

#[test]
fn a_drawing_over_the_edge_and_a_huge_menu_are_placed_too() {
    let over = rect(500.0, 200.0, 2_000.0, 300.0);
    assert_eq!(beside(over, MENU, WINDOW), pos2(300.0 - GAP, 200.0));
    let small = rect(300.0, 200.0, 400.0, 300.0);
    assert_eq!(beside(small, vec2(900.0, 700.0), WINDOW), Pos2::ZERO);
}
