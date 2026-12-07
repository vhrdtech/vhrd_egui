//! Where a [`ScalarField`]'s parts sit and how they are painted: the box with its edge, the axis chip and its
//! band, the unit and the number.

use std::sync::Arc;

use egui::epaint::RectShape;
use egui::{
    Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::{ScalarField, caption_font};
use crate::Tokens;

/// The parts of a [`ScalarField`] for one frame.
pub(super) struct Parts {
    /// The axis chip at the left, and the band in the axis colour at its left end.
    chip: Option<(Rect, Rect)>,
    /// Where the number is typed: inside the padding, right of the chip, left of the unit.
    pub(super) room: Rect,
    /// The unit at the right, while it is not beside the number.
    unit_right: Option<(Arc<Galley>, Pos2)>,
    /// The number as shown while not typed in, and its top left corner.
    pub(super) number: (Arc<Galley>, Pos2),
    /// The unit beside the number (a stepper's), while not typed in.
    unit_beside: Option<(Arc<Galley>, Pos2)>,
}

/// The colours of the box: its fill, its edge, the text's.
#[derive(Clone, Copy)]
pub(super) struct Inks {
    pub(super) fill: Color32,
    pub(super) edge: Color32,
    pub(super) text: Color32,
    pub(super) enabled: bool,
}

impl ScalarField<'_> {
    /// The parts in `rect` for `value`, typed in or not.
    pub(super) fn parts(
        &self,
        painter: &Painter,
        t: &Tokens,
        rect: Rect,
        value: f64,
        editing: bool,
    ) -> Parts {
        let centred = self.group.is_some();
        let mut room = rect.shrink2(vec2(t.space.m, 0.0));
        let chip = self.axis.as_ref().map(|axis| {
            let g = painter.layout_no_wrap(
                axis.name.clone(),
                t.type_scale.body.font_id(),
                t.colors.text,
            );
            let chip_w = g.size().x + 2.0 * t.space.m;
            let chip = Rect::from_min_max(rect.min, pos2(rect.left() + chip_w, rect.bottom()));
            let band = Rect::from_min_max(
                chip.min,
                pos2(chip.left() + t.stroke.thick + 1.0, chip.bottom()),
            );
            room.min.x = chip.right() + t.space.m;
            (chip, band)
        });
        let unit = self
            .unit
            .as_ref()
            .map(|u| painter.layout_no_wrap(u.clone(), caption_font(t), t.colors.text_muted));
        let beside = centred && !editing;
        let mut unit_right = None;
        let mut unit_beside = None;
        if let Some(g) = unit.clone()
            && !beside
        {
            let at = pos2(
                room.right() - g.size().x,
                rect.center().y - g.size().y * 0.5,
            );
            room.max.x -= g.size().x + t.space.s;
            unit_right = Some((g, at));
        }
        let number =
            painter.layout_no_wrap(self.format(value), number_font(t), Color32::PLACEHOLDER);
        let unit_w = unit
            .as_ref()
            .filter(|_| beside)
            .map_or(0.0, |u| t.space.xs + u.size().x);
        let total = number.size().x + unit_w;
        let left = if centred {
            (room.center().x - total * 0.5).max(room.left())
        } else {
            room.left()
        };
        if let Some(g) = unit.filter(|_| beside) {
            let at = pos2(
                left + number.size().x + t.space.xs,
                rect.center().y - g.size().y * 0.5,
            );
            unit_beside = Some((g, at));
        }
        let at = pos2(left, rect.center().y - number.size().y * 0.5);
        Parts {
            chip,
            room,
            unit_right,
            number: (number, at),
            unit_beside,
        }
    }

    /// The box with its edge, the chip with its band and name; the unit at the right.
    pub(super) fn paint_box(
        &self,
        ui: &Ui,
        painter: &Painter,
        t: &Tokens,
        rect: Rect,
        parts: &Parts,
        inks: Inks,
    ) {
        let radius = CornerRadius::same(t.radius.m);
        let fill = inks.fill;
        let stroke = Stroke::new(t.stroke.thin, inks.edge);
        let frame = |r: Rect| RectShape::new(r, radius, fill, stroke, StrokeKind::Inside);
        match self.group {
            Some((group, slot)) => ui.painter().set(slot, frame(group)),
            None => {
                painter.add(frame(rect));
            }
        }
        if let (Some(axis), Some((chip, band))) = (&self.axis, parts.chip) {
            let left = CornerRadius {
                nw: t.radius.m,
                sw: t.radius.m,
                ne: 0,
                se: 0,
            };
            painter.rect_filled(
                chip,
                left,
                t.colors.surface_raised.lerp_to_gamma(t.colors.line, 0.5),
            );
            let band_color = if inks.enabled {
                axis.color
            } else {
                axis.color.gamma_multiply(0.5)
            };
            painter.rect_filled(band, left, band_color);
            let g = painter.layout_no_wrap(
                axis.name.clone(),
                t.type_scale.body.font_id(),
                t.colors.text,
            );
            let at = chip.center() - g.size() * 0.5 + vec2(1.0, 0.0);
            painter.galley(at, g, inks.text);
        }
        if let Some((g, at)) = &parts.unit_right {
            painter.galley(*at, g.clone(), t.colors.text_muted);
        }
    }

    /// The number as shown while not typed in, and a stepper's unit beside it.
    pub(super) fn paint_number(&self, painter: &Painter, t: &Tokens, parts: &Parts, text: Color32) {
        let (g, at) = &parts.number;
        painter.galley(*at, g.clone(), text);
        if let Some((g, at)) = &parts.unit_beside {
            painter.galley(*at, g.clone(), t.colors.text_muted);
        }
    }
}

/// The font of a field's number: monospace, so the digits are tabular.
pub(super) fn number_font(t: &Tokens) -> FontId {
    FontId::monospace(t.type_scale.body.size)
}
