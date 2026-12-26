//! What the wheel and a pinch ask for over a view, with the keys an app has for all of its views.
//!
//! A view reads the wheel from the platform's events itself ([`WheelTurn`]), each turn with the keys of its own event:
//! egui's reading keeps the keys of a touch until the touch ends, turns a wheel with its zoom key held into a zoom and
//! folds one with Alt or Shift held onto one axis.

use egui::{Event, Id, Modifiers, MouseWheelUnit, Ui, Vec2};
use ve_chart::{FAST_WHEEL, StripAction, StripKeys, StripWheel, WheelKey, WheelKeys, strip_wheel};

/// The points of the wheel that zoom by e.
const ZOOM_POINTS: f32 = 200.0;
/// A turn shorter than this comes from a trackpad and is taken as it is, in points; a longer one glides.
const STEP_MAX: f32 = 8.0;

/// `key` as egui writes it.
pub fn modifiers(key: WheelKey) -> Modifiers {
    match key {
        WheelKey::Command => Modifiers::COMMAND,
        WheelKey::Alt => Modifiers::ALT,
        WheelKey::Shift => Modifiers::SHIFT,
    }
}

/// Whether `key` is held in `held`.
pub fn holds(held: Modifiers, key: WheelKey) -> bool {
    held.matches_any(modifiers(key))
}

/// Whether the strip key `key` is held in `held`: the plain wheel's while no key is held but the fast one of `keys`.
pub fn holds_strip(held: Modifiers, key: Option<WheelKey>, keys: StripKeys) -> bool {
    match key {
        Some(key) => holds(held, key),
        None => WheelKey::ALL
            .into_iter()
            .filter(|key| keys.fast() != Some(*key))
            .all(|key| !holds(held, key)),
    }
}

/// One view's wheel this frame, read from the platform's events. A notch glides over a few frames, as egui's does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelTurn {
    /// Points the wheel moved the content this frame: positive x is right, positive y down.
    pub delta: Vec2,
    /// The keys held at the wheel's last event.
    pub modifiers: Modifiers,
    /// The factor a pinch zoomed by this frame: above 1 spreads.
    pub pinch: f32,
}

impl Default for WheelTurn {
    fn default() -> Self {
        Self {
            delta: Vec2::ZERO,
            modifiers: Modifiers::NONE,
            pinch: 1.0,
        }
    }
}

/// What a view's wheel keeps between frames.
#[derive(Clone, Copy, Debug, Default)]
struct Feed {
    /// Points still to move.
    pending: Vec2,
    /// The keys held at the last event.
    modifiers: Modifiers,
    /// The pass it was read in last, and its turn then.
    read: Option<(u64, WheelTurn)>,
}

impl WheelTurn {
    /// This frame's turn for the view `id` under the pointer; the same turn when read twice in a frame.
    ///
    /// A notch not moved whole by the frame after it was read is dropped, so a wheel turned elsewhere never arrives late.
    pub fn read(ui: &Ui, id: Id) -> Self {
        let pass = ui.ctx().cumulative_pass_nr();
        let line = ui.ctx().options(|o| o.input_options.line_scroll_speed);
        let mut feed = ui.data(|d| d.get_temp::<Feed>(id)).unwrap_or_default();
        match feed.read {
            Some((p, turn)) if p == pass => return turn,
            Some((p, _)) if p + 1 == pass => {}
            _ => feed.pending = Vec2::ZERO,
        }
        let turn = ui.input(|i| {
            let (mut delta, mut pinch) = (Vec2::ZERO, 1.0);
            for event in &i.raw.events {
                match event {
                    Event::MouseWheel {
                        unit,
                        delta: by,
                        modifiers,
                        ..
                    } => {
                        let by = match unit {
                            MouseWheelUnit::Point => *by,
                            MouseWheelUnit::Line => *by * line,
                            MouseWheelUnit::Page => *by * i.viewport_rect().height(),
                        };
                        if *unit == MouseWheelUnit::Point && by.length() < STEP_MAX {
                            delta += by;
                        } else {
                            feed.pending += by;
                        }
                        feed.modifiers = *modifiers;
                    }
                    Event::Zoom(by) => pinch *= by,
                    _ => {}
                }
            }
            let share = egui::emath::exponential_smooth_factor(0.90, 0.1, i.stable_dt.min(0.1));
            for axis in 0..2 {
                let all = feed.pending[axis];
                let now = if all.abs() < 1.0 { all } else { all * share };
                delta[axis] += now;
                feed.pending[axis] -= now;
            }
            Self {
                delta,
                modifiers: feed.modifiers,
                pinch: i.multi_touch().map_or(pinch, |touch| touch.zoom_delta),
            }
        });
        if feed.pending != Vec2::ZERO {
            // spirit-level: allow(egui-repaint-every-frame) only while a notch glides
            ui.ctx().request_repaint();
        }
        feed.read = Some((pass, turn));
        ui.data_mut(|d| d.insert_temp(id, feed));
        turn
    }

    /// [`Self::read`], and takes egui's scroll of this frame, so nothing around the view scrolls with it.
    pub fn take(ui: &Ui, id: Id) -> Self {
        let turn = Self::read(ui, id);
        ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        turn
    }

    /// The factor the zoom key's turn zooms by, in when turned up, with a pinch's.
    pub fn zoom(self) -> f64 {
        f64::from(self.pinch) * by_points(self.delta.x + self.delta.y)
    }
}

fn by_points(turned: f32) -> f64 {
    f64::from((turned / ZOOM_POINTS).exp())
}

/// What this frame's wheel and pinch do over a chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartTurn {
    /// Points to move along the axis across: positive shows greater values.
    pub across_px: f32,
    /// Points to move down the chart: positive shows smaller values.
    pub down_px: f32,
    /// The factor to zoom by about the pointer: above 1 comes closer.
    pub zoom: f64,
}

impl ChartTurn {
    /// This frame's turn over a chart, the view `id` under the pointer: the zoom key zooms, the along key and a sideways
    /// turn move across.
    ///
    /// Takes the scroll it uses. A plain turn is left to what is around the chart unless the chart `moves_down` too.
    pub fn take(ui: &Ui, id: Id, keys: WheelKeys, moves_down: bool) -> Self {
        let turn = WheelTurn::read(ui, id);
        let does = Self::of(turn, keys, moves_down);
        let is_held = |key| holds(turn.modifiers, key);
        ui.input_mut(|i| {
            i.smooth_scroll_delta.x = 0.0;
            if is_held(keys.zoom()) || is_held(keys.along()) || moves_down {
                i.smooth_scroll_delta.y = 0.0;
            }
        });
        does
    }

    fn of(turn: WheelTurn, keys: WheelKeys, moves_down: bool) -> Self {
        let is_held = |key| holds(turn.modifiers, key);
        let fast = if is_held(keys.fast()) {
            FAST_WHEEL
        } else {
            1.0
        };
        // the wheel reports how the content moves: turned down, it moves up
        let by = -turn.delta * fast;
        let pinched = Self {
            across_px: 0.0,
            down_px: 0.0,
            zoom: f64::from(turn.pinch),
        };
        if is_held(keys.zoom()) {
            let zoom = turn.zoom();
            Self { zoom, ..pinched }
        } else if is_held(keys.along()) {
            let across_px = if by.x.abs() > by.y.abs() { by.x } else { by.y };
            Self {
                across_px,
                ..pinched
            }
        } else {
            Self {
                across_px: by.x,
                down_px: if moves_down { by.y } else { 0.0 },
                ..pinched
            }
        }
    }
}

/// What this frame's wheel and pinch do over a strip along an axis: a ruler, the numbers of an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripTurn {
    /// Points to move along the axis: positive shows greater values, later times.
    pub along_px: f32,
    /// The factor to zoom the axis by about the pointer: above 1 comes closer.
    pub zoom: f64,
}

impl StripTurn {
    /// This frame's turn over a strip, the view `id` under the pointer, as [`strip_wheel`] says; a pinch zooms. Takes
    /// the scroll, so nothing around the strip scrolls with it.
    pub fn take(ui: &Ui, id: Id, keys: StripKeys) -> Self {
        Self::of(WheelTurn::take(ui, id), keys)
    }

    fn of(turn: WheelTurn, keys: StripKeys) -> Self {
        let is_held = |key| holds_strip(turn.modifiers, key, keys);
        let StripAction { time, zoom } = strip_wheel(StripWheel {
            dx: turn.delta.x,
            dy: turn.delta.y,
            zoom: is_held(keys.zoom()),
            along: is_held(keys.along()),
            fast: is_held(keys.fast()),
        });
        Self {
            along_px: time,
            zoom: f64::from(turn.pinch) * by_points(zoom),
        }
    }
}

/// This frame's zoom over a picture or a plane, for the view `id` under the pointer.
///
/// Every wheel zooms, in when turned up, a pinch too, and the fast key of `keys` goes [`FAST_WHEEL`] times as far.
/// Takes the scroll, so nothing around the view scrolls with it.
pub fn zoom_factor(ui: &Ui, id: Id, keys: WheelKeys) -> f64 {
    let turn = WheelTurn::take(ui, id);
    let fast = if holds(turn.modifiers, keys.fast()) {
        FAST_WHEEL
    } else {
        1.0
    };
    f64::from(turn.pinch) * by_points(turn.delta.y * fast)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_chart::WheelPreset;

    fn turn(delta: [f32; 2], modifiers: Modifiers) -> WheelTurn {
        WheelTurn {
            delta: delta.into(),
            modifiers,
            pinch: 1.0,
        }
    }

    #[test]
    fn the_wheel_alone_is_the_pages_until_the_chart_moves_down() {
        let keys = WheelPreset::Eventfull.keys();
        let of = |delta, held, down| ChartTurn::of(turn(delta, held), keys, down);
        let still = ChartTurn {
            across_px: 0.0,
            down_px: 0.0,
            zoom: 1.0,
        };
        let down = [0.0, -40.0];
        assert_eq!(of(down, Modifiers::NONE, false), still);
        assert_eq!(of(down, Modifiers::NONE, true).down_px, 40.0);
        assert!(of([0.0, 40.0], Modifiers::COMMAND, false).zoom > 1.0);
        assert_eq!(of(down, Modifiers::SHIFT, false).across_px, 40.0);
        let both = Modifiers::SHIFT | Modifiers::ALT;
        assert_eq!(of(down, both, false).across_px, 200.0);
    }

    #[test]
    fn a_preset_swaps_the_keys() {
        let keys = WheelPreset::Resolve;
        let up = [0.0, 40.0];
        let chart = |held| ChartTurn::of(turn(up, held), keys.keys(), false);
        assert!(chart(Modifiers::ALT).zoom > 1.0);
        assert_eq!(chart(Modifiers::COMMAND).across_px, -40.0);
        let strip = |held| StripTurn::of(turn(up, held), keys.strip_keys());
        assert!(strip(Modifiers::NONE).zoom > 1.0);
        assert!(strip(Modifiers::SHIFT).zoom > strip(Modifiers::NONE).zoom);
        assert_eq!(strip(Modifiers::COMMAND).along_px, -40.0);
        assert_eq!(strip(Modifiers::ALT).zoom, 1.0);
    }
}
