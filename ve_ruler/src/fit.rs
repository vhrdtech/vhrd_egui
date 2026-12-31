//! How labels fit along a ruler: the room each needs, and how it fades near what takes its room.

/// Which way a ruler runs, which decides what a label takes along it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// Across: a label takes its width.
    Horizontal,
    /// Down or up: a label takes the height of its lines.
    Vertical,
}

/// Room a horizontal label needs beyond its width, in points.
pub const LABEL_GAP_HORIZONTAL: f64 = 14.0;
/// The along extent of one line of a vertical label, in points.
pub const LINE_PX: f64 = 12.0;
/// Room a vertical label needs beyond its lines, in points.
pub const LABEL_GAP_V: f64 = 8.0;
/// The least gap between two placed labels or landmarks, in points.
pub const SLOT_GAP: f64 = 4.0;
/// Wall labels are fitted for windows across the boundary of every rung up to this many window spans long, so the level
/// holds where a window crosses one.
///
/// A window crosses a longer one in fewer than one place in this many, and labels grown longer there drop for room
/// while the level holds.
pub const CROSSING_SPANS_MAX: f64 = 20.0;
/// Steps of a rung tried to find one of its boundaries that is no longer rung's: every ladder rung nests at most
/// this many times in the next one that is not its multiple.
pub(crate) const CROSSING_STEPS_MAX: usize = 64;
/// The distance over which a label fades out as it nears a ruler end or a taken slot, in points: a label moved
/// slowly fades slowly, and nothing changes while the view is still.
pub const LABEL_FADE_PX: f64 = 24.0;

/// A label's opacity at `clear` points from the nearest ruler end or taken slot: 1 from `fade_px` on, falling
/// linearly to 0 at 0; 1 when `fade_px` is 0.
pub fn label_alpha(clear: f64, fade_px: f64) -> f64 {
    if fade_px <= 0.0 {
        1.0
    } else {
        (clear / fade_px).clamp(0.0, 1.0)
    }
}
/// How labels fit: the painter's text width, and the orientation that decides their extent along the axis.
#[derive(Clone, Copy)]
pub struct LabelFit<'a> {
    /// Which way time runs.
    pub orientation: Orientation,
    /// The width of `text` in points, bold or not, in the ruler's tick font.
    pub width: &'a dyn Fn(&str, bool) -> f64,
    /// The distance over which labels fade near a ruler end or a taken slot, [LABEL_FADE_PX]; 0 never fades.
    pub fade_px: f64,
    /// The ruler's size as a factor of the design's : line heights, gaps and the room across a
    /// vertical ruler grow with it; `width` measures in the font of that size.
    pub scale: f64,
}

impl<'a> LabelFit<'a> {
    /// The fit of labels measured by `width`, fading over [LABEL_FADE_PX].
    pub fn new(orientation: Orientation, width: &'a dyn Fn(&str, bool) -> f64) -> Self {
        LabelFit {
            orientation,
            width,
            fade_px: LABEL_FADE_PX,
            scale: 1.0,
        }
    }

    /// `px` design points at the ruler's size.
    pub fn px(&self, px: f64) -> f64 {
        px * self.scale
    }

    /// The label's extent along the axis without its gap: its width, or its lines' height.
    pub fn size(&self, text: &str, bold: bool) -> f64 {
        match self.orientation {
            Orientation::Horizontal => text
                .split('\n')
                .map(|l| (self.width)(l, bold))
                .fold(0.0, f64::max),
            Orientation::Vertical => (text.split('\n').count()) as f64 * self.px(LINE_PX),
        }
    }

    /// The spacing a label of `lines` lines needs along the axis: text width + 14 horizontally, 12 per line + 8
    /// vertically.
    pub fn need(&self, text: &str, bold: bool, lines: usize) -> f64 {
        match self.orientation {
            Orientation::Horizontal => (self.width)(text, bold) + self.px(LABEL_GAP_HORIZONTAL),
            Orientation::Vertical => lines as f64 * self.px(LINE_PX) + self.px(LABEL_GAP_V),
        }
    }

    /// Whether each line of `text` fits in `room` points across a vertical ruler; always true horizontally.
    pub fn fits_across(&self, text: &str, bold: bool, room: f64) -> bool {
        self.orientation == Orientation::Horizontal
            || text.split('\n').all(|l| (self.width)(l, bold) <= room)
    }
}
