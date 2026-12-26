//! The wheel over a chart: which held key does what.

use egui::{Event, Modifiers, MouseWheelUnit, Ui, Vec2};

/// The points of the wheel that zoom by e.
const ZOOM_POINTS: f32 = 200.0;
/// How much faster the wheel goes with its key.
const FAST: f32 = 5.0;
/// A turn shorter than this comes from a trackpad and is taken as it is, in points; a longer one glides.
const STEP_MAX: f32 = 8.0;

/// A key held while the wheel turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeldKey {
    /// Ctrl, or Cmd on a Mac.
    Command,
    /// Shift.
    Shift,
    /// Alt.
    Alt,
}

impl HeldKey {
    fn is_held(self, held: Modifiers) -> bool {
        match self {
            Self::Command => held.command || held.ctrl,
            Self::Shift => held.shift,
            Self::Alt => held.alt,
        }
    }
}

/// What the wheel does over a chart. An app gives the keys that its other views have.
///
/// Over the marks the wheel alone belongs to the page around the chart. Over the numbers of an axis it zooms that axis.
/// A pinch always zooms, and the wheel turned sideways always moves the chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Gestures {
    /// Zooms about the pointer.
    pub zoom: HeldKey,
    /// Moves along the axis across.
    pub along: HeldKey,
    /// Makes both five times as fast.
    pub fast: HeldKey,
}

impl Gestures {
    /// Ctrl zooms, Shift moves, Alt is faster.
    pub const COMMON: Self = Self {
        zoom: HeldKey::Command,
        along: HeldKey::Shift,
        fast: HeldKey::Alt,
    };
    /// As in DaVinci Resolve: Alt zooms, Ctrl moves, Shift is faster.
    pub const RESOLVE: Self = Self {
        zoom: HeldKey::Alt,
        along: HeldKey::Command,
        fast: HeldKey::Shift,
    };
}

impl Default for Gestures {
    fn default() -> Self {
        Self::COMMON
    }
}

/// What the wheel asks for in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turn {
    /// By how much to zoom; 1 for not at all.
    pub(crate) zoom: f64,
    /// By how much to move, in points.
    pub(crate) pan: Vec2,
}

/// The wheel from frame to frame: a notch glides over a few of them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wheel {
    pending: Vec2,
    held: Modifiers,
}

impl Wheel {
    /// Forgets what still glides.
    pub(crate) fn stop(&mut self) {
        self.pending = Vec2::ZERO;
    }

    /// This frame's turn, over the numbers of an axis where `is_strip`. What it takes no longer scrolls the page.
    pub(crate) fn read(&mut self, ui: &Ui, keys: Gestures, is_strip: bool) -> Turn {
        let line = ui.ctx().options(|o| o.input_options.line_scroll_speed);
        let (moved, pinch, touch) = ui.input(|i| {
            let mut moved = Vec2::ZERO;
            let mut pinch = 1.0;
            for event in &i.raw.events {
                match event {
                    Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                        ..
                    } => {
                        let by = match unit {
                            MouseWheelUnit::Point => *delta,
                            MouseWheelUnit::Line => *delta * line,
                            MouseWheelUnit::Page => *delta * i.viewport_rect().height(),
                        };
                        if *unit == MouseWheelUnit::Point && by.length() < STEP_MAX {
                            moved += by;
                        } else {
                            self.pending += by;
                        }
                        self.held = *modifiers;
                    }
                    Event::Zoom(by) => pinch *= by,
                    _ => {}
                }
            }
            let share = egui::emath::exponential_smooth_factor(0.90, 0.1, i.stable_dt.min(0.1));
            for axis in 0..2 {
                let all = self.pending[axis];
                let now = if all.abs() < 1.0 { all } else { all * share };
                moved[axis] += now;
                self.pending[axis] -= now;
            }
            let touch = i.multi_touch().map(|t| (t.zoom_delta, t.translation_delta));
            (moved, pinch, touch)
        });
        if self.pending != Vec2::ZERO {
            ui.ctx().request_repaint();
        }
        let (pinch, slid) = touch.unwrap_or((pinch, Vec2::ZERO));
        let mut turn = keys.turn(moved, self.held, is_strip);
        let takes = moved != Vec2::ZERO && turn != Turn::NONE;
        if takes {
            ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
        turn.zoom *= f64::from(pinch);
        turn.pan += slid;
        turn
    }
}

impl Turn {
    const NONE: Self = Self {
        zoom: 1.0,
        pan: Vec2::ZERO,
    };
}

impl Gestures {
    fn turn(self, moved: Vec2, held: Modifiers, is_strip: bool) -> Turn {
        let moved = if self.fast.is_held(held) {
            moved * FAST
        } else {
            moved
        };
        // some systems turn the wheel sideways while Shift is held
        let along = moved.x + moved.y;
        let is_along = self.along.is_held(held);
        if self.zoom.is_held(held) || (is_strip && !is_along) {
            Turn {
                zoom: f64::from((along / ZOOM_POINTS).exp()),
                ..Turn::NONE
            }
        } else if is_along {
            // on a strip the axis itself moves, whichever way it runs
            let up = if is_strip { along } else { 0.0 };
            Turn {
                pan: Vec2::new(along, up),
                ..Turn::NONE
            }
        } else {
            Turn {
                pan: Vec2::new(moved.x, 0.0),
                ..Turn::NONE
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_alone_is_the_pages() {
        let keys = Gestures::COMMON;
        let down = Vec2::new(0.0, -40.0);
        assert_eq!(keys.turn(down, Modifiers::NONE, false), Turn::NONE);
        assert!(keys.turn(down, Modifiers::NONE, true).zoom < 1.0);
        assert!(keys.turn(-down, Modifiers::CTRL, false).zoom > 1.0);
        assert_eq!(keys.turn(down, Modifiers::SHIFT, false).pan.x, -40.0);
        let both = Modifiers::SHIFT | Modifiers::ALT;
        assert_eq!(keys.turn(down, both, false).pan.x, -200.0);
    }

    #[test]
    fn resolve_swaps_the_keys() {
        let keys = Gestures::RESOLVE;
        let up = Vec2::new(0.0, 40.0);
        assert!(keys.turn(up, Modifiers::ALT, false).zoom > 1.0);
        assert_eq!(keys.turn(up, Modifiers::CTRL, false).pan.x, 40.0);
        assert_eq!(keys.turn(up, Modifiers::SHIFT, false), Turn::NONE);
    }
}
