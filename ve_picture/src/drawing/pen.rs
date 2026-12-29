//! The plugin of a context: it reads the input of its windows before egui does and paints the line.

use std::time::Duration;

use egui::{
    Align2, Context, CursorIcon, FontId, Id, LayerId, Order, RawInput, Stroke, Ui, Vec2,
    ViewportId, pos2,
};

use super::state::{Spot, State, Taken};
use super::{FOCUS_GRACE_SECS, Reason, Seat};
use crate::Tool;
use crate::outline::{corners, dashes};

/// The width of the line while it is drawn, in points.
const LINE_WIDTH: f32 = 2.0;

/// How far under the window's top the hint stands, in points.
const HINT_TOP: f32 = 48.0;

/// The size of the hint's text, in points.
const HINT_SIZE: f32 = 14.0;

#[derive(Default)]
pub(super) struct Pen {
    pub(super) seat: Seat,
    taken: Taken,
    /// The loss of focus being waited out, and since when by this context's clock.
    away: Option<(u64, f64)>,
    /// How long until that wait is over.
    left: Option<Duration>,
}

pub(super) fn repaint<'a>(ctx: &Context, windows: impl Iterator<Item = &'a ViewportId>) {
    for window in windows {
        ctx.request_repaint_of(*window);
    }
    ctx.request_repaint();
}

impl egui::Plugin for Pen {
    fn debug_name(&self) -> &'static str {
        "ve_picture::Pen"
    }

    /// Before any widget sees it: nothing under the line is hovered, clicked, scrolled or closed by drawing it, so
    /// an open menu stays open, and a terminal in focus does not get the Esc.
    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let now = input.time.unwrap_or_else(|| ctx.input(|i| i.time));
        let spot = Spot {
            seat: self.seat.number,
            window: input.viewport_id,
        };
        let mut state = self.seat.drawing.state();
        let before = state.phase();
        input
            .events
            .retain(|event| state.hears(spot, event, &mut self.taken));
        let is_gone =
            |drawn: Spot| drawn.seat == spot.seat && !input.viewports.contains_key(&drawn.window);
        if state.is_drawn_in(is_gone) {
            state.end_without(Reason::Focus);
        }
        self.left = wait_out(&mut state, &mut self.away, now);
        let is_changed = state.phase() != before;
        drop(state);
        if is_changed {
            // also the frame without the line, for the picture
            repaint(ctx, input.viewports.keys());
            self.seat.wake_others();
        }
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        if let Some(left) = self.left {
            ctx.request_repaint_after(left);
        }
        let state = self.seat.drawing.state();
        let Some(armed) = &state.armed else { return };
        ctx.set_cursor_icon(CursorIcon::Crosshair);
        // Painted without a widget: egui calls every plugin when a widget is under the pointer, this one too, and
        // it is locked here.
        let layer = LayerId::new(Order::Tooltip, Id::unique("ve_picture::drawing"));
        let painter = ctx.layer_painter(layer);
        let spot = Spot {
            seat: self.seat.number,
            window: ctx.viewport_id(),
        };
        match &armed.line {
            None => paint_hint(ui, &painter, armed.hint()),
            Some(line) if line.spot == spot => {
                let stroke = Stroke::new(LINE_WIDTH, ui.visuals().selection.stroke.color);
                painter.add(match armed.tool() {
                    Tool::Rectangle => dashes(&corners(&line.points), stroke, true),
                    // closed while it is drawn, so it is seen what is inside
                    Tool::Lasso => dashes(&line.points, stroke, true),
                    Tool::Stroke => dashes(&line.points, stroke, false),
                });
            }
            Some(_) => {}
        }
    }
}

/// Gives the tool back once the app had no focus for [`FOCUS_GRACE_SECS`]; how long that is off, while it is waited
/// for.
fn wait_out(state: &mut State, away: &mut Option<(u64, f64)>, now: f64) -> Option<Duration> {
    let Some(loss) = state.away() else {
        *away = None;
        return None;
    };
    let known = away.filter(|(known, _)| *known == loss);
    let (_, since) = *away.insert(known.unwrap_or((loss, now)));
    let left = since + FOCUS_GRACE_SECS - now;
    if left <= 0.0 {
        state.end_without(Reason::Focus);
        return None;
    }
    Duration::try_from_secs_f64(left).ok()
}

fn paint_hint(ui: &Ui, painter: &egui::Painter, hint: &str) {
    let screen = ui.ctx().content_rect();
    let visuals = ui.visuals();
    let galley = painter.layout_no_wrap(
        hint.to_owned(),
        FontId::proportional(HINT_SIZE),
        visuals.strong_text_color(),
    );
    let at = pos2(screen.center().x, screen.min.y + HINT_TOP);
    let rect = Align2::CENTER_CENTER.anchor_size(at, galley.size());
    painter.rect(
        rect.expand2(Vec2::new(12.0, 8.0)),
        6.0,
        visuals.window_fill,
        visuals.window_stroke,
        egui::StrokeKind::Outside,
    );
    painter.galley(rect.min, galley, visuals.strong_text_color());
}
