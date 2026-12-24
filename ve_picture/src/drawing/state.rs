//! What the events of all windows do to the one armed drawing.

use egui::{Event, Key, PointerButton, Pos2, ViewportId};

use super::{Arm, Drawn, Ended, GivenBack, Reason, Wake};
use crate::outline::push;
use crate::{Outline, Tool};

/// A window of the app: the context it is in, and its name there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Spot {
    pub(super) seat: u64,
    pub(super) window: ViewportId,
}

/// The drawing while the button is down.
pub(super) struct Line {
    pub(super) spot: Spot,
    pub(super) points: Vec<Pos2>,
}

pub(super) struct Armed {
    arm: Arm,
    /// The context it was armed in.
    seat: u64,
    pub(super) line: Option<Line>,
}

impl Armed {
    pub(super) fn tool(&self) -> Tool {
        self.arm.tool
    }

    pub(super) fn hint(&self) -> &str {
        &self.arm.hint
    }

    fn draw(&mut self, at: Pos2) {
        let Some(line) = &mut self.line else { return };
        match self.arm.tool {
            Tool::Rectangle => {
                line.points.truncate(1);
                line.points.push(at);
            }
            Tool::Lasso | Tool::Stroke => push(&mut line.points, at),
        }
    }
}

/// What a context took from its app and has to take the end of too: a release whose press the app did not see.
#[derive(Default)]
pub(super) struct Taken {
    is_escape: bool,
    buttons: Vec<PointerButton>,
}

/// What an armed drawing looks like, to know when the windows must be drawn again.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Armed,
    Drawing,
}

#[derive(Default)]
pub(super) struct State {
    /// The contexts, each with how to wake it.
    seats: Vec<(u64, Option<Wake>)>,
    next: u64,
    pub(super) armed: Option<Armed>,
    /// How the last one ended, and the context that is told.
    ended: Option<(u64, Ended)>,
    /// The window known to have the focus.
    focused: Option<Spot>,
    /// How often the focus left the app.
    losses: u64,
    /// The app has no focus since this loss.
    is_away: bool,
}

impl State {
    pub(super) fn join(&mut self, wake: Option<Wake>) -> u64 {
        self.next += 1;
        self.seats.push((self.next, wake));
        self.next
    }

    /// The context `seat` ended; whether that ended a drawing in it.
    pub(super) fn leave(&mut self, seat: u64) -> bool {
        self.seats.retain(|(known, _)| *known != seat);
        self.focused.take_if(|spot| spot.seat == seat);
        self.is_drawn_in(|spot| spot.seat == seat) && self.end_without(Reason::Focus)
    }

    pub(super) fn wakes_but(&self, seat: u64) -> Vec<Wake> {
        let others = self.seats.iter().filter(|(known, _)| *known != seat);
        others.filter_map(|(_, wake)| wake.clone()).collect()
    }

    pub(super) fn arm(&mut self, seat: u64, mut arm: Arm) {
        if let Some(armed) = self.armed.take() {
            arm.before = armed.arm.before;
        }
        self.armed = Some(Armed {
            arm,
            seat,
            line: None,
        });
        self.ended = None;
        self.is_away = false;
    }

    pub(super) fn phase(&self) -> Phase {
        match &self.armed {
            None => Phase::Idle,
            Some(armed) if armed.line.is_none() => Phase::Armed,
            Some(_) => Phase::Drawing,
        }
    }

    /// The loss of focus that an armed tool may end by; none while the person draws.
    pub(super) fn away(&self) -> Option<u64> {
        (self.is_away && self.phase() == Phase::Armed).then_some(self.losses)
    }

    pub(super) fn is_drawn_in(&self, is_it: impl Fn(Spot) -> bool) -> bool {
        let line = self.armed.as_ref().and_then(|armed| armed.line.as_ref());
        line.is_some_and(|line| is_it(line.spot))
    }

    pub(super) fn take_back(&mut self, why: Reason) -> Option<GivenBack> {
        self.armed.take().map(|armed| given_back(armed.arm, why))
    }

    /// Ends the armed tool without a drawing; whether one was armed.
    pub(super) fn end_without(&mut self, why: Reason) -> bool {
        let Some(armed) = self.armed.take() else {
            return false;
        };
        let given = given_back(armed.arm, why);
        self.ended = Some((armed.seat, Ended::GivenBack(given)));
        true
    }

    /// What is told in the context `seat`; what a context that ended is not told any more goes to any other.
    pub(super) fn take_ended(&mut self, seat: u64) -> Option<Ended> {
        let seats = &self.seats;
        let is_here = |to: u64| to == seat || !seats.iter().any(|(known, _)| *known == to);
        self.ended
            .take_if(|(to, _)| is_here(*to))
            .map(|(_, ended)| ended)
    }

    /// Takes `event` of the window `spot` for the drawing; whether the app gets it.
    pub(super) fn hears(&mut self, spot: Spot, event: &Event, taken: &mut Taken) -> bool {
        match event {
            Event::WindowFocused(is_focused) => {
                self.hears_focus(spot, *is_focused);
                if !is_focused {
                    // its release goes to another window
                    taken.is_escape = false;
                }
                true
            }
            Event::Key {
                key: Key::Escape,
                pressed,
                ..
            } => !self.takes_escape(*pressed, taken),
            Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } => !self.takes_button(spot, *pos, (*button, *pressed), taken),
            Event::PointerMoved(at) => {
                if self.is_drawn_in(|drawn| drawn == spot)
                    && let Some(armed) = &mut self.armed
                {
                    armed.draw(*at);
                }
                self.armed.is_none()
            }
            Event::MouseMoved(_)
            | Event::MouseWheel { .. }
            | Event::Touch { .. }
            | Event::Zoom(_) => self.armed.is_none(),
            _ => true,
        }
    }

    fn hears_focus(&mut self, spot: Spot, is_focused: bool) {
        if is_focused {
            self.focused = Some(spot);
            self.is_away = false;
            return;
        }
        // the window that got the focus may have told first
        if self.focused.is_none_or(|known| known == spot) {
            self.focused = None;
            self.losses += 1;
            self.is_away = true;
        }
        if self.is_drawn_in(|drawn| drawn == spot) {
            self.end_without(Reason::Focus);
        }
    }

    fn takes_escape(&mut self, is_pressed: bool, taken: &mut Taken) -> bool {
        if !is_pressed {
            return std::mem::take(&mut taken.is_escape);
        }
        // a held key repeats: it is all one press
        taken.is_escape |= self.end_without(Reason::Escape);
        taken.is_escape
    }

    fn takes_button(
        &mut self,
        spot: Spot,
        at: Pos2,
        (button, is_pressed): (PointerButton, bool),
        taken: &mut Taken,
    ) -> bool {
        let was_taken = taken.buttons.contains(&button);
        taken.buttons.retain(|known| *known != button);
        if is_pressed {
            let Some(armed) = &mut self.armed else {
                return false;
            };
            taken.buttons.push(button);
            if button == PointerButton::Primary {
                let points = vec![at];
                armed.line = Some(Line { spot, points });
                self.is_away = false;
            }
            return true;
        }
        if button == PointerButton::Primary && self.is_drawn_in(|drawn| drawn == spot) {
            self.finish(at);
        }
        // a button that was down before the tool came is let go in the app
        was_taken
    }

    fn finish(&mut self, at: Pos2) {
        let Some(armed) = &mut self.armed else { return };
        armed.draw(at);
        let tool = armed.tool();
        let outline = armed.line.as_ref().and_then(|line| {
            Some((
                line.spot,
                Outline::new(line.spot.window, tool, &line.points)?,
            ))
        });
        let Some((spot, outline)) = outline else {
            self.end_without(Reason::Click);
            return;
        };
        let by = armed.arm.by;
        self.armed = None;
        self.ended = Some((spot.seat, Ended::Drawn(Drawn { outline, by })));
    }
}

fn given_back(arm: Arm, why: Reason) -> GivenBack {
    GivenBack {
        tool: arm.tool,
        by: arm.by,
        why,
        before: arm.before,
    }
}
