//! A device that moves the chart: a [`Motion`] in, another part shown.

use egui::{Response, Ui};
use ve_chart::{AxisSide, Place};

use super::input::only;
use super::{ChartView, Frame};
use crate::motion::Motion;

/// A pane, the axes of it that a push zooms, and the point they zoom about.
type Aim = (usize, (&'static [AxisSide], [f32; 2]));

impl ChartView {
    /// Moves the chart in the next frame it is shown in as `motion` asks: about the pointer where that is over the chart,
    /// over the numbers of an axis that axis alone, as the wheel does, else about the middle of a pane. The axes a push
    /// zooms are those of [`Self::zooms`].
    ///
    /// The app gives it each frame that the device is pushed, and asks for the next frame itself.
    /// [`ChartResponse::has_moved`](super::ChartResponse::has_moved) tells whether anything changed.
    pub fn steer(&mut self, motion: Motion) {
        self.motion = Some(motion);
    }

    /// Whether nothing moves or zooms the chart it showed last: a Smith chart, a polar one, a triangle. `false` before
    /// it showed one.
    pub fn is_always_whole(&self) -> bool {
        let panes = self.layout.scene().panes();
        !panes.is_empty() && !panes.iter().any(|pane| moves(&pane.place))
    }

    /// Does what [`Self::steer`] asked of this frame.
    pub(super) fn follow_motion(&mut self, ui: &Ui, response: &Response, frame: Frame<'_>) {
        let Some(motion) = self.motion.take() else {
            return;
        };
        let (frame_s, at) = ui.input(|i| (i.stable_dt, i.pointer.latest_pos()));
        let at = at
            .filter(|_| response.contains_pointer())
            .map(|at| frame.to_chart(at));
        let Some((pane, what)) = at
            .and_then(|at| self.pointed_at(at))
            .or_else(|| self.middle())
        else {
            return;
        };
        let by = motion.in_frame(frame_s);
        self.has_moved |= self.view.steer(frame.chart, &self.layout, pane, what, by);
    }

    /// The pane at `at`, or the one whose axis has its numbers there, with the axes that a push zooms there.
    fn pointed_at(&self, at: [f32; 2]) -> Option<Aim> {
        if let Some((pane, side)) = self.strip_at(at) {
            return Some((pane, (only(side), at)));
        }
        let pane = self.pane_at(at)?;
        Some((pane, (self.zooms, at)))
    }

    /// The middle of the pane that the keyboard reads, or of the first one that moves.
    fn middle(&self) -> Option<Aim> {
        let panes = self.layout.scene().panes();
        let read = self.reading.filter(|read| read.by_keys);
        let pane = read
            .map(|read| read.hit.pane)
            .or_else(|| panes.iter().position(|pane| moves(&pane.place)))?;
        Some((pane, (self.zooms, panes.get(pane)?.rect.middle())))
    }
}

/// Whether a part of a pane at `place` can be shown.
fn moves(place: &Place) -> bool {
    matches!(place, Place::Xy { .. })
}
