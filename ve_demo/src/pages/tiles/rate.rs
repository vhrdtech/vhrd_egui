//! The frame rate of the window a widget is in, as the widget counts it.

use std::collections::VecDeque;
use std::time::Duration;

use egui::Ui;
use exact_units::format::{Decimals, Field, SignPlace};
use ve_dash::{Reading, Readout};

const FPS: Field = Field::live(Decimals::Places(0)).sign(SignPlace::WhenNegative);

/// How far back frames count.
const SPAN: Duration = Duration::from_secs(2);

/// How long after [`SPAN`] a window at rest is woken to show a dash. egui wakes it a frame early: without this the wake
/// falls into the span, counts as a frame and asks for the next one.
const REST_MARGIN: Duration = Duration::from_millis(100);

/// The frames a widget was drawn in, over the last 2 s of its window's clock.
#[derive(Clone, Debug, Default)]
pub struct Rate {
    at_s: VecDeque<f64>,
}

impl Rate {
    /// Counts a frame at `now_s` and gives the frames per second, or `None` when it is the only one of the span: the
    /// window draws only when something changes. A second pass of one frame counts once.
    pub fn frame(&mut self, now_s: f64) -> Option<f64> {
        match self.at_s.back().copied() {
            // another window's clock
            Some(last) if now_s < last => self.clear(),
            Some(last) if now_s > last => {}
            Some(_) => return self.fps(),
            None => {}
        }
        self.at_s.push_back(now_s);
        while self
            .at_s
            .front()
            .is_some_and(|at| now_s - at > SPAN.as_secs_f64())
        {
            self.at_s.pop_front();
        }
        self.fps()
    }

    fn fps(&self) -> Option<f64> {
        let (first, last) = (self.at_s.front()?, self.at_s.back()?);
        let frames = self.at_s.len() - 1;
        (frames > 0).then(|| frames as f64 / (last - first))
    }

    /// Starts again, for a widget that came to another window.
    pub fn clear(&mut self) {
        self.at_s.clear();
    }

    /// Counts this frame and shows the rate.
    pub fn ui(&mut self, ui: &mut Ui) {
        let fps = self.frame(ui.input(|i| i.time));
        if fps.is_some() {
            // a window that stops drawing would keep its last rate on the screen
            ui.ctx().request_repaint_after(SPAN + REST_MARGIN);
        }
        ui.horizontal(|ui| {
            ui.weak("This window");
            ui.add(Readout::new("frame rate", Reading::plain(FPS, fps, "fps")))
                .on_hover_text(
                    "Frames per second of the OS window this widget is in, over the last 2 s.\nA dash: the window \
                     draws only when something changes.",
                );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_frames_of_the_last_two_seconds() {
        let mut rate = Rate::default();
        assert_eq!(rate.frame(1.0), None, "one frame has no rate");
        assert_eq!(rate.frame(1.5), Some(2.0));
        assert_eq!(rate.frame(1.5), Some(2.0), "a second pass is no frame");
        assert_eq!(rate.frame(2.0), Some(2.0));
        // 1.0 and 1.5 are too old
        assert_eq!(rate.frame(3.75), Some(1.0 / 1.75));
    }

    #[test]
    fn a_window_that_stood_still_has_no_rate() {
        let mut rate = Rate::default();
        rate.frame(1.0);
        rate.frame(1.25);
        assert_eq!(rate.frame(10.0), None);
    }

    #[test]
    fn a_clock_that_went_back_starts_again() {
        let mut rate = Rate::default();
        rate.frame(100.0);
        rate.frame(100.5);
        assert_eq!(rate.frame(0.5), None);
        assert_eq!(rate.frame(0.75), Some(4.0));
    }
}
