//! The stepper form of [`ScalarField`]: a − and a + button around the field (THM-33).
//!
//! One box holds the three: the buttons are 20 pt squares inset in its ends and repeat while held, the value and
//! its unit sit centred between them; the arrow keys step a focused field; the wheel steps only
//! a focused field, so scrolling a panel never changes a number on the way. A button at the range limit is
//! disabled and says so on hover.

use egui::{
    Color32, CornerRadius, Id, Key, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::{ScalarField, field_height, theme_of};
use crate::Tokens;

/// Width of a − or + button, points.
pub const BUTTON_WIDTH: f32 = 24.0;
/// Seconds a button is held before it starts to repeat.
const REPEAT_DELAY: f64 = 0.4;
/// Seconds between two repeats.
const REPEAT_PERIOD: f64 = 0.07;
/// Shift steps by this fraction of the step.
const FINE: f64 = 0.1;

/// How many steps a button held for `held` seconds has made: one at the press, then one per period after the
/// delay.
pub fn steps_after(held: f64) -> u32 {
    if held < 0.0 {
        0
    } else if held < REPEAT_DELAY {
        1
    } else {
        2 + ((held - REPEAT_DELAY) / REPEAT_PERIOD) as u32
    }
}

#[derive(Clone, Copy)]
struct Held {
    since: f64,
    made: u32,
}

/// One button: returns how many steps it asks for this frame (0 when idle or disabled).
fn button(ui: &mut Ui, rect: Rect, id: Id, plus: bool, why_off: Option<String>, tip: &str) -> u32 {
    let t = Tokens::of_ui(ui);
    let enabled = why_off.is_none();
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let down = enabled && response.is_pointer_button_down_on();
    let held_id = id.with("held");
    let now = ui.input(|i| i.time);
    let mut steps = 0;
    if down {
        let mut h = ui.data(|d| d.get_temp::<Held>(held_id)).unwrap_or(Held {
            since: now,
            made: 0,
        });
        let total = steps_after(now - h.since);
        steps = total.saturating_sub(h.made);
        h.made = total;
        ui.data_mut(|d| d.insert_temp(held_id, h));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(REPEAT_PERIOD));
    } else {
        ui.data_mut(|d| d.remove::<Held>(held_id));
    }
    let color = if !enabled {
        t.colors.text_muted.gamma_multiply(0.5)
    } else if down || response.hovered() {
        t.colors.text
    } else {
        t.colors.text_muted
    };
    // an inset square inside the group's box, a step lighter than the field
    let side = (rect.width().min(rect.height()) - 2.0 * BUTTON_INSET).max(1.0);
    let square = Rect::from_center_size(rect.center(), vec2(side, side));
    let rest = super::control_fill(&t, theme_of(ui));
    let fill = if !enabled {
        Color32::TRANSPARENT
    } else if down {
        rest.lerp_to_gamma(t.colors.line_strong, 0.6)
    } else if response.hovered() {
        rest.lerp_to_gamma(t.colors.line_strong, 0.3)
    } else {
        rest
    };
    let painter = ui.painter_at(rect.expand(1.0));
    painter.rect_filled(square, CornerRadius::same(t.radius.s), fill);
    if enabled && response.has_focus() {
        painter.rect_stroke(
            square,
            CornerRadius::same(t.radius.s),
            Stroke::new(t.stroke.medium, t.colors.focus),
            StrokeKind::Inside,
        );
    }
    let c = rect.center();
    let arm = 4.0;
    let line = Stroke::new(t.stroke.medium.max(1.5), color);
    painter.line_segment([pos2(c.x - arm, c.y), pos2(c.x + arm, c.y)], line);
    if plus {
        painter.line_segment([pos2(c.x, c.y - arm), pos2(c.x, c.y + arm)], line);
    }
    let name = if plus { "Increase" } else { "Decrease" };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
    match why_off {
        Some(why) => {
            response.on_hover_text(why);
        }
        None => {
            response.on_hover_text(tip);
        }
    }
    steps
}

/// How far a button's square sits inside the group's box.
const BUTTON_INSET: f32 = 2.0;

/// `field` between a − and a + button, stepping by `step`: one box around the three, the value centred.
pub(super) fn show(mut field: ScalarField<'_>, step: f64, ui: &mut Ui) -> Response {
    let t = Tokens::of_ui(ui);
    let h = field_height(ui, &t);
    let w = field
        .width
        .unwrap_or_else(|| ui.available_width())
        .max(2.0 * BUTTON_WIDTH + h * 2.0);
    let (id, rect) = ui.allocate_space(vec2(w, h));
    // the group's box goes under the buttons; the field fills it in once it knows its focus
    let slot = ui.painter().add(egui::Shape::Noop);
    let minus = Rect::from_min_size(rect.min, vec2(BUTTON_WIDTH, h));
    let plus = Rect::from_min_size(
        pos2(rect.right() - BUTTON_WIDTH, rect.top()),
        vec2(BUTTON_WIDTH, h),
    );
    let mid = Rect::from_min_max(
        pos2(minus.right(), rect.top()),
        pos2(plus.left(), rect.bottom()),
    );

    let (lo, hi) = (*field.range.start(), *field.range.end());
    let value = (field.get_set)(None);
    let off = field.disabled_because.clone();
    let why_min = off
        .clone()
        .or_else(|| (value <= lo).then(|| format!("at the minimum, {}", field.format(lo))));
    let why_max = off
        .clone()
        .or_else(|| (value >= hi).then(|| format!("at the maximum, {}", field.format(hi))));
    let fine = ui.input(|i| i.modifiers.shift);
    let unit = if fine { step * FINE } else { step };
    let tip = |what: &str| {
        format!(
            "{what} by {} (Shift: {}); hold to repeat",
            field.format(step),
            field.format(step * FINE)
        )
    };
    let (tip_dec, tip_inc) = (tip("Decrease"), tip("Increase"));

    let mut delta = 0i32;
    delta -= button(ui, minus, id.with("minus"), false, why_min, &tip_dec) as i32;
    delta += button(ui, plus, id.with("plus"), true, why_max, &tip_inc) as i32;

    field.width = Some(mid.width());
    field.pending = (delta, unit);
    field.group = Some((rect, slot));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(mid)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.add(field)
}

/// The steps a focused, not editing field takes from the keys and the wheel this frame.
pub(super) fn keys_and_wheel(ui: &Ui, response: &Response) -> i32 {
    ui.input(|i| {
        let wheel = if response.hovered() {
            i.raw
                .events
                .iter()
                .map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } => {
                        delta.y.signum() as i32 * (delta.y != 0.0) as i32
                    }
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        i.key_pressed(Key::ArrowUp) as i32 - i.key_pressed(Key::ArrowDown) as i32 + wheel
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_schedule() {
        assert_eq!(steps_after(-1.0), 0);
        assert_eq!(steps_after(0.0), 1);
        assert_eq!(steps_after(0.39), 1);
        assert_eq!(steps_after(REPEAT_DELAY), 2);
        assert_eq!(steps_after(REPEAT_DELAY + 3.5 * REPEAT_PERIOD), 5);
    }
}
