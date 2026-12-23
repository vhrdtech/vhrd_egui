//! The selection marker that slides to the picked row (CHR-20): the plate and the accent bar of a list, the
//! active item of a rail.
//!
//! The marker is painted once, under the rows, at a position that glides ([`Glide`], THM-23) over the glide
//! time. The glide runs on the offset from the top of the content, so scrolling moves the marker with its
//! rows instead of making it chase them. A move of more than [`FAR_ROWS`] rows, or a marker that was not
//! there the frame before, jumps.

use egui::{CornerRadius, Id, Painter, Rect, Shape, Ui, epaint::RectShape, pos2};

use super::paint::snap;
use crate::Tokens;
use crate::motion::Glide;

/// A move over more rows than this jumps instead of gliding.
pub(crate) const FAR_ROWS: usize = 6;

/// Where the marker is this frame: the glided offset for the row `index` (`None`: nothing selected) whose
/// own offset from the top of the content is `target`. `jump` puts it there at once (a pick by the pointer).
pub(crate) fn offset(
    ui: &Ui,
    id: Id,
    index: Option<usize>,
    target: f32,
    jump: bool,
) -> Option<f32> {
    let prev_id = id.with("prev");
    let prev = ui.data(|d| d.get_temp::<Option<usize>>(prev_id)).flatten();
    ui.data_mut(|d| d.insert_temp(prev_id, index));
    let i = index?;
    let jump = jump || prev.is_none_or(|p| p.abs_diff(i) > FAR_ROWS);
    Some(Glide::new(id).jump(jump).value(ui, target))
}

/// Reserve the marker's place in the paint order, before the rows are drawn.
pub(crate) fn reserve(painter: &Painter) -> egui::layers::ShapeIdx {
    painter.add(Shape::Noop)
}

/// Fill the reserved place with the plate and, when `bar_x` is given, the bar at that x.
pub(crate) fn paint(
    painter: &Painter,
    slot: egui::layers::ShapeIdx,
    t: &Tokens,
    plate: Rect,
    radius: u8,
    bar_x: Option<f32>,
) {
    let plate = snap(painter, plate);
    let mut shapes =
        vec![RectShape::filled(plate, CornerRadius::same(radius), t.colors.selection).into()];
    if let Some(x) = bar_x {
        let bar = snap(
            painter,
            Rect::from_min_max(pos2(x, plate.min.y), pos2(x + t.stroke.thick, plate.max.y)),
        );
        shapes.push(RectShape::filled(bar, CornerRadius::ZERO, t.colors.primary).into());
    }
    painter.set(slot, Shape::Vec(shapes));
}
