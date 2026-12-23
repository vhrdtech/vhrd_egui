//! What the transport remembers between frames to move: the shown place running back, a jump key's pull, the
//! ring of a recording that starts.

use egui::{Id, Ui};

use super::{Playhead, RecordLight};
use crate::motion::{Easing, duration, reduced};

/// How long the shown place runs back after a stop.
const STOP_SECS: f32 = 0.18;
/// How long the shown place runs after a jump, and the jump's key pulls.
const REWIND_SECS: f32 = 0.35;
/// How long the ring of a starting recording grows.
const RING_SECS: f32 = 0.5;
/// A jump to the start from further than this is a rewind, also when a key of the keyboard asked for it.
const REWIND_FROM_S: f64 = 0.25;
/// Between two frames of the breathing light.
const BREATH_FRAME: std::time::Duration = std::time::Duration::from_millis(33);

/// The run of the shown place back to the playhead's.
#[derive(Clone, Copy, Debug)]
struct Run {
    from_s: f64,
    since: f64,
    secs: f32,
}

/// Kept in egui's memory under the transport's id.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Memory {
    shown_s: Option<f64>,
    run: Option<Run>,
    pulled: Option<f64>,
    /// The jump on pulls, not the one back.
    next: bool,
    light: Option<RecordLight>,
    ring: Option<f64>,
}

/// What moves this frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moves {
    /// The place to show, seconds.
    pub at_s: f64,
    /// How far the triangle of a jump's key is pulled, 0 to 1.
    pub pull: f32,
    /// Whether the jump on pulls, not the one back.
    pub next: bool,
    /// How far the ring of a starting recording has grown, 0 to 1; none while there is no ring.
    pub ring: Option<f32>,
    /// Where the light's breath is, 0 to 1.
    pub breath: f32,
}

impl Memory {
    pub fn load(ui: &Ui, id: Id) -> Self {
        ui.data(|d| d.get_temp(id)).unwrap_or_default()
    }

    pub fn store(self, ui: &Ui, id: Id) {
        ui.data_mut(|d| d.insert_temp(id, self));
    }

    /// Stop was clicked: the shown place runs to where the playhead goes.
    pub fn stop(&mut self, now: f64) {
        self.start(now, STOP_SECS);
    }

    /// A jump was clicked, the one on when `next`.
    pub fn jump(&mut self, now: f64, next: bool) {
        self.next = next;
        self.start(now, REWIND_SECS);
        self.pulled = Some(now);
    }

    fn start(&mut self, now: f64, secs: f32) {
        if let Some(from_s) = self.shown_s {
            self.run = Some(Run {
                from_s,
                since: now,
                secs,
            });
        }
    }

    /// The frame's moves for `playhead` and `light`, asking for a repaint while something moves.
    pub fn step(
        &mut self,
        ui: &Ui,
        playhead: Option<Playhead>,
        light: RecordLight,
        looping: bool,
    ) -> Moves {
        let now = ui.input(|i| i.time);
        let target = playhead.map_or(0.0, |p| p.at_s);
        let jumped = self.shown_s.is_some_and(|s| s > REWIND_FROM_S) && target == 0.0;
        if jumped && !looping && self.run.is_none() && playhead.is_some() {
            self.jump(now, false);
        }
        let at_s = self.place(ui, now, target);
        self.shown_s = playhead.map(|_| at_s);
        let started = light == RecordLight::Recording
            && self.light.is_some_and(|l| l != RecordLight::Recording);
        if started && !reduced(ui) {
            self.ring = Some(now);
        }
        self.light = Some(light);
        let pull = part(ui, now, &mut self.pulled, REWIND_SECS)
            .map_or(0.0, |k| (k * std::f32::consts::PI).sin());
        let ring = part(ui, now, &mut self.ring, RING_SECS);
        let moving = self.run.is_some() || self.pulled.is_some() || self.ring.is_some();
        if moving {
            ui.ctx().request_repaint();
        }
        Moves {
            at_s,
            pull,
            next: self.next,
            ring,
            breath: breath(ui, now, light),
        }
    }

    /// The place shown on the way to `target`.
    fn place(&mut self, ui: &Ui, now: f64, target: f64) -> f64 {
        let Some(run) = self.run else { return target };
        match part(ui, now, &mut Some(run.since), run.secs) {
            Some(k) => {
                let k = f64::from(Easing::CubicOut.apply(k));
                run.from_s + (target - run.from_s) * k
            }
            None => {
                self.run = None;
                target
            }
        }
    }
}

/// How far a motion of `secs` begun at `since` is, 0 to 1; over, it forgets its start.
#[expect(clippy::cast_possible_truncation, reason = "a fraction of a second")]
fn part(ui: &Ui, now: f64, since: &mut Option<f64>, secs: f32) -> Option<f32> {
    let secs = duration(ui, secs);
    let elapsed = (now - (*since)?) as f32;
    if elapsed < secs {
        return Some((elapsed / secs).max(0.0));
    }
    *since = None;
    None
}

/// The breath of the light at `now`: halfway, still, unless recording with motion on.
#[expect(clippy::cast_possible_truncation, reason = "a phase below one turn")]
fn breath(ui: &Ui, now: f64, light: RecordLight) -> f32 {
    if light != RecordLight::Recording || reduced(ui) {
        return 0.5;
    }
    ui.ctx().request_repaint_after(BREATH_FRAME);
    let period = f64::from(crate::Motion::of_ui(ui).loop_secs);
    let turn = (now / period).fract() as f32;
    0.5 - 0.5 * (turn * std::f32::consts::TAU).cos()
}
