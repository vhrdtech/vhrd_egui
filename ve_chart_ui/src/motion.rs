//! [`Motion`]: what a device with a hand on it, such as a 3D mouse, asks a chart to do.

use egui::Vec2;

/// The longest frame a motion counts, in seconds: a frame after a pause does not jump the chart.
const FRAME_MAX: f32 = 0.1;

/// What a hand on a device asks of the content now, per second. [`ChartView::steer`](crate::ChartView::steer) takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    /// The content's motion in points per second, x right and y down: moved right, a chart shows smaller values.
    pub pan_px_per_s: Vec2,
    /// The content's growth, log scale per second: positive comes closer.
    pub zoom_per_s: f32,
}

impl Motion {
    /// The factor to zoom by and the points to move by in a frame of `frame` seconds. A frame after a pause, or a
    /// broken frame time, counts as the longest one.
    pub(crate) fn in_frame(self, frame: f32) -> (f64, [f32; 2]) {
        let frame = if (0.0..FRAME_MAX).contains(&frame) {
            frame
        } else {
            FRAME_MAX
        };
        let zoom = (f64::from(self.zoom_per_s) * f64::from(frame)).exp();
        (zoom, (self.pan_px_per_s * frame).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn a_long_or_broken_frame_counts_as_the_longest() {
        let motion = Motion {
            pan_px_per_s: vec2(100.0, -50.0),
            zoom_per_s: 1.0,
        };
        let longest = motion.in_frame(FRAME_MAX);
        for frame in [0.5, 60.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(motion.in_frame(frame), longest, "{frame}");
        }
        let (zoom, pan) = motion.in_frame(0.01);
        assert!(zoom > 1.0 && zoom < longest.0);
        assert_eq!(pan, [1.0, -0.5]);
        assert_eq!(Motion::default().in_frame(0.01), (1.0, [0.0, 0.0]));
    }
}
