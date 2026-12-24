use egui::{
    Area, Button, Context, Id, InnerResponse, Order, Pos2, Rect, Response, Shape, Stroke, Ui,
};

use crate::outline::dashes;
use crate::{Holds, Outline, tell};

/// The width of the lit line, in points.
const LINE_WIDTH: f32 = 2.0;

/// A drawing that is over, still shown: its line, faint, and its name on it. Hovering the name lights it.
pub struct Mark<'a> {
    id: Id,
    outline: &'a Outline,
    name: &'a str,
    lit: bool,
}

impl<'a> Mark<'a> {
    /// `name` is short, as `sw:31`; `id` is the drawing's own.
    pub fn new(id: Id, outline: &'a Outline, name: &'a str) -> Self {
        Self {
            id,
            outline,
            name,
            lit: false,
        }
    }

    /// Draws the line in full: what it belongs to is hovered somewhere else.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    /// Shows it in the window that is being drawn; `None` in another one than its own. `more` gets the name's
    /// response: its tooltip, its hover link. The response tells a click on the name.
    pub fn show<R>(
        self,
        ctx: &Context,
        more: impl FnOnce(&Ui, &Response) -> R,
    ) -> Option<InnerResponse<R>> {
        if ctx.viewport_id() != self.outline.window {
            return None;
        }
        let area = Area::new(self.id)
            .order(Order::Foreground)
            .fixed_pos(self.corner())
            .fade_in(false)
            .show(ctx, |ui| {
                let whole = ui.painter().with_clip_rect(ctx.content_rect());
                // under the name, though its colour hangs on the name being hovered
                let line = whole.add(Shape::Noop);
                let chip = ui.add(Button::new(self.name).small());
                let inner = more(ui, &chip);
                let is_lit = self.lit || chip.hovered();
                let accent = ui.visuals().selection.stroke.color;
                let stroke = if is_lit {
                    Stroke::new(LINE_WIDTH, accent)
                } else {
                    Stroke::new(1.0, accent.gamma_multiply(0.45))
                };
                whole.set(
                    line,
                    dashes(self.outline.points(), stroke, self.outline.is_closed()),
                );
                // The app's own drawing. What it lies over stays blanked where that is private.
                tell(ui, chip.rect, Holds::Plain, |_| None);
                let line = Rect::from_points(self.outline.points()).expand(LINE_WIDTH);
                tell(ui, line, Holds::Plain, |_| None);
                InnerResponse::new(inner, chip)
            });
        Some(area.inner)
    }

    /// The highest point of the line: the name stands there.
    fn corner(&self) -> Pos2 {
        let by_height = |a: &&Pos2, b: &&Pos2| a.y.total_cmp(&b.y);
        self.outline
            .points()
            .iter()
            .min_by(by_height)
            .copied()
            .unwrap_or(Pos2::ZERO)
    }
}
