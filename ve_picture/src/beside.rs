//! Where a menu goes that belongs to something on the window and must not cover it.

use egui::{Pos2, Rect, Vec2, pos2};

/// The space between a drawing and its menu, in points.
pub const GAP: f32 = 8.0;

/// The top left corner of a menu of `size` beside `drawing` in `window`: right, left, below or above it, the first
/// side with room. With room on none it is in the window's corner farthest from the drawing's centre.
///
/// The part of the drawing outside the window does not count. A menu bigger than the window starts at its top left.
pub fn beside(drawing: Rect, size: Vec2, window: Rect) -> Pos2 {
    let seen = Rect::from_min_max(window.clamp(drawing.min), window.clamp(drawing.max));
    // the last place where the menu is still whole in the window
    let last = (window.max - size).max(window.min);
    let x = seen.left().clamp(window.left(), last.x);
    let y = seen.top().clamp(window.top(), last.y);
    let is_low = size.y <= window.height();
    let is_narrow = size.x <= window.width();
    let need = size + Vec2::splat(GAP);
    let sides = [
        (
            is_low && window.right() - seen.right() >= need.x,
            pos2(seen.right() + GAP, y),
        ),
        (
            is_low && seen.left() - window.left() >= need.x,
            pos2(seen.left() - need.x, y),
        ),
        (
            is_narrow && window.bottom() - seen.bottom() >= need.y,
            pos2(x, seen.bottom() + GAP),
        ),
        (
            is_narrow && seen.top() - window.top() >= need.y,
            pos2(x, seen.top() - need.y),
        ),
    ];
    if let Some((_, at)) = sides.into_iter().find(|(has_room, _)| *has_room) {
        return at;
    }
    let from = seen.center();
    let corners = [
        (window.right_bottom(), last),
        (window.right_top(), pos2(last.x, window.top())),
        (window.left_bottom(), pos2(window.left(), last.y)),
        (window.left_top(), window.min),
    ];
    let far = |(corner, _): &(Pos2, Pos2)| corner.distance_sq(from);
    corners
        .into_iter()
        .max_by(|a, b| far(a).total_cmp(&far(b)))
        .map_or(window.min, |(_, at)| at)
}
