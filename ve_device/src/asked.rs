//! What a control gives back: a wish for the device, never a change.

use egui::{Popup, Response, Ui};
use ve_i18n::t;

use crate::base::arrow_steps;

/// What the person asked of a control this frame.
///
/// A control shows what the device reported and only asks. Send [`Self::wanted`] to the device, pass
/// [`State::Busy`](crate::State::Busy) while it is on its way, and change the value once the device answered; a
/// refusal is [`State::refused`](crate::State::refused).
#[must_use = "read `wanted`: the control only asks, it changes nothing itself"]
pub struct Asked<T> {
    /// What to ask the device for.
    pub wanted: Option<T>,
    /// The value under the pointer during a drag, for the number beside the control.
    pub held: Option<T>,
    /// The whole control.
    pub response: Response,
}

/// What a switch at `now` is asked for: a click flips it. While the device does not say how it stands there is no
/// position to flip, so a click offers both.
pub(crate) fn asked_switch(ui: &mut Ui, response: &Response, now: Option<bool>) -> Option<bool> {
    if let Some(on) = now {
        return response.clicked().then_some(!on);
    }
    let mut wanted = None;
    Popup::menu(response).show(|ui| {
        for (on, label) in [(true, t!("switch-on")), (false, t!("switch-off"))] {
            if ui.button(label).clicked() {
                wanted = Some(on);
            }
        }
    });
    let _ = ui;
    wanted
}

/// A place on a scale from 0 to 1 that is dragged or moved with the arrow keys.
pub(crate) struct Slide {
    /// Where the mark is drawn: under the pointer during a drag.
    pub shown: Option<f64>,
    /// Where it was let go, or where an arrow key wants it.
    pub wanted: Option<f64>,
    /// Where the pointer holds it.
    pub held: Option<f64>,
}

/// Follows a drag of the mark at `now`; `place` turns the pointer's x into a place, `step` is one arrow key.
pub(crate) fn slide(
    ui: &Ui,
    response: &Response,
    now: Option<f64>,
    step: f64,
    place: impl Fn(f32) -> f64,
) -> Slide {
    let pointer = response
        .interact_pointer_pos()
        .map(|p| place(p.x).clamp(0.0, 1.0));
    let released = response.drag_stopped() || response.clicked();
    let steps = f64::from(arrow_steps(ui, response));
    let keyed = (steps != 0.0).then(|| (now.unwrap_or(1.0) + steps * step).clamp(0.0, 1.0));
    let held = pointer.filter(|_| !released && response.dragged());
    Slide {
        shown: held.or(now),
        wanted: pointer.filter(|_| released).or(keyed),
        held,
    }
}
