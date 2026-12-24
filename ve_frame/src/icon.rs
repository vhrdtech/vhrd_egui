//! The icon a title starts with (FRM-29).

use std::fmt;
use std::sync::Arc;

use egui::{Color32, Rect, Response, Sense, Ui, Vec2};

/// The largest side of an icon, points: the header keeps its height.
const SIDE_MAX: f32 = 18.0;

/// Draws an icon into the rectangle, in the ink of the title beside it.
type Paint = dyn Fn(&Ui, Rect, Color32) + Send + Sync;

/// An icon between the LED and the title, in a frame's header and on a tab. The app draws it.
///
/// It says nothing to a screen reader: the title beside it has to name what it shows.
#[derive(Clone)]
pub struct TitleIcon {
    side: f32,
    paint: Arc<Paint>,
}

impl TitleIcon {
    /// An icon in a square with sides of `side` points, at most 18. `paint` gets the square and the title's colour,
    /// which it may use or not; its theme is that of the `Ui` ([`ve_theme::Tokens::of_ui`]).
    pub fn new(side: f32, paint: impl Fn(&Ui, Rect, Color32) + Send + Sync + 'static) -> Self {
        Self {
            side: side.clamp(0.0, SIDE_MAX),
            paint: Arc::new(paint),
        }
    }

    /// The length of its sides, points.
    pub fn side(&self) -> f32 {
        self.side
    }

    /// Draws it into `rect`, for a place that shows it in place of the header (a tab).
    pub fn paint(&self, ui: &Ui, rect: Rect, ink: Color32) {
        (self.paint)(ui, rect, ink);
    }

    /// Draws it at the cursor of `ui`.
    pub(crate) fn show(&self, ui: &mut Ui, ink: Color32) -> Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(self.side), Sense::hover());
        if ui.is_rect_visible(rect) {
            self.paint(ui, rect, ink);
        }
        response
    }
}

impl fmt::Debug for TitleIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TitleIcon")
            .field("side", &self.side)
            .finish_non_exhaustive()
    }
}

/// Two are equal when one is a clone of the other: what they draw cannot be compared.
impl PartialEq for TitleIcon {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.paint, &other.paint)
    }
}
