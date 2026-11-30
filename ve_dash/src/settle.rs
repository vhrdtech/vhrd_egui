//! Settled states: a state shows at once, and once shown it stays until it has been gone a hold, so a state that
//! blinks reads as one steady state instead of flashing.
//!
//! [`Settle`] is the plain state machine on a clock of seconds; [`settled`] keeps one in egui's temp memory and
//! asks for the repaint that shows the next change. [`StatusSlot`] is the reserved line a short-lived state goes
//! to: it always takes its room, so its text coming and going moves nothing.

use egui::{AsIdSalt, Id, Response, Sense, TextStyle, TextWrapMode, Ui, Vec2, WidgetText};

use crate::status::Status;

/// Seconds a shown state stays after it is gone, by default.
pub const HOLD_S: f64 = 3.0;

/// A value that shows at once and leaves only after a hold.
///
/// The value it is made with is the *rest* value: what shows when nothing is going on (`None`, `false`, an empty
/// state). Any other value shows in the frame it comes, also in place of another shown value. Going back to the
/// rest waits until the raw value has been the rest for [`Settle::hold`] seconds; a state that comes back within
/// the hold never left. Time is in seconds on any clock that only goes up, like egui's `input.time`.
///
/// ```
/// use ve_dash::Settle;
///
/// let mut lost = Settle::new(false).hold(3.0);
/// assert!(*lost.update(true, 0.0), "a drop shows at once");
/// assert!(*lost.update(false, 0.5), "and stays while the hold runs");
/// assert!(*lost.update(true, 1.0), "back within the hold: it never left");
/// assert!(*lost.update(false, 2.0));
/// assert!(!*lost.update(false, 5.0), "gone 3 s: now it leaves");
/// ```
#[derive(Clone, Debug)]
pub struct Settle<T> {
    rest: T,
    shown: T,
    /// Since when the raw value has been the rest while `shown` is not.
    resting_since: Option<f64>,
    hold_s: f64,
}

impl<T: Clone + PartialEq> Settle<T> {
    /// A settled value resting at `rest`, with the default hold [`HOLD_S`].
    pub fn new(rest: T) -> Self {
        Self {
            shown: rest.clone(),
            rest,
            resting_since: None,
            hold_s: HOLD_S,
        }
    }

    /// Seconds a shown value stays after the raw value went back to the rest; 0 lets it go at once.
    #[must_use]
    pub fn hold(mut self, seconds: f64) -> Self {
        self.hold_s = seconds.max(0.0);
        self
    }

    /// Takes the raw value at `now` and returns what shows.
    pub fn update(&mut self, raw: T, now: f64) -> &T {
        if raw != self.rest {
            self.shown = raw;
            self.resting_since = None;
        } else if self.shown != self.rest {
            let since = *self.resting_since.get_or_insert(now);
            if now >= since + self.hold_s {
                self.shown = raw;
                self.resting_since = None;
            }
        }
        &self.shown
    }

    /// Goes to the rest at once, skipping the hold: for a state the person dismissed, or one that has nothing left
    /// to say.
    pub fn release(&mut self) {
        self.shown = self.rest.clone();
        self.resting_since = None;
    }

    /// What shows.
    pub fn shown(&self) -> &T {
        &self.shown
    }

    /// Whether the shown value is the rest.
    pub fn at_rest(&self) -> bool {
        self.shown == self.rest
    }

    /// When the shown value leaves, if the raw value stays the rest: the time to repaint at. `None` while nothing
    /// waits.
    pub fn next_change(&self) -> Option<f64> {
        self.resting_since.map(|since| since + self.hold_s)
    }
}

/// [`Settle`] kept in egui temp memory under `id_salt` (scoped to `ui.id()`), on egui's clock: returns what shows
/// for `raw` this frame, resting at `rest`, with the default hold. Asks for a repaint when the shown value leaves,
/// so it goes without other input.
///
/// ```ignore
/// let line = ve_dash::settled(ui, "hub", None, hub_line);
/// ve_dash::StatusSlot::new().show(ui, line.as_ref());
/// ```
pub fn settled<T>(ui: &Ui, id_salt: impl AsIdSalt, rest: T, raw: T) -> T
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    settled_with(ui, id_salt, || Settle::new(rest), raw)
}

/// [`settled`] with a [`Settle`] of its own hold: `make` builds it the first time.
pub fn settled_with<T>(
    ui: &Ui,
    id_salt: impl AsIdSalt,
    make: impl FnOnce() -> Settle<T>,
    raw: T,
) -> T
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let id = ui.id().with("ve_dash::settled").with(id_salt);
    settled_in(ui.ctx(), id, make, raw)
}

/// [`settled_with`] under a full `id`, for code outside a `Ui`.
pub fn settled_in<T>(ctx: &egui::Context, id: Id, make: impl FnOnce() -> Settle<T>, raw: T) -> T
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let now = ctx.input(|i| i.time);
    let mut settle = ctx
        .data(|d| d.get_temp::<Settle<T>>(id))
        .unwrap_or_else(make);
    let shown = settle.update(raw, now).clone();
    if let Some(at) = settle.next_change() {
        let wait = (at - now).max(0.0);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
    }
    ctx.data_mut(|d| d.insert_temp(id, settle));
    shown
}

/// What a [`StatusSlot`] shows: a status light, one line of text, and the full story on hover.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotLine {
    pub status: Status,
    pub text: String,
    /// The hover text; the line's own text when empty.
    pub hover: String,
}

impl SlotLine {
    /// A line with `status` and `text`, its hover the same text.
    pub fn new(status: Status, text: impl Into<String>) -> Self {
        Self {
            status,
            text: text.into(),
            hover: String::new(),
        }
    }

    /// The hover text: the cause, the seconds, what to do.
    #[must_use]
    pub fn hover(mut self, hover: impl Into<String>) -> Self {
        self.hover = hover.into();
        self
    }
}

/// A reserved status line: one line of body text that always takes its room, full width, whether it shows a line
/// or nothing. A short-lived state goes here instead of a label inserted into the layout.
///
/// The text is cut with an ellipsis to fit; the hover shows all of it. Color is never alone: the light comes with
/// the text.
///
/// ```ignore
/// ve_dash::StatusSlot::new().show(ui, link_line.as_ref());
/// ```
#[derive(Clone, Debug, Default)]
#[must_use = "call .show(ui, line)"]
pub struct StatusSlot {
    text_style: Option<TextStyle>,
}

impl StatusSlot {
    /// A slot of one line of body text.
    pub fn new() -> Self {
        Self::default()
    }

    /// The text style the slot is one line of; body by default.
    pub fn text_style(mut self, style: TextStyle) -> Self {
        self.text_style = Some(style);
        self
    }

    /// Draws `line`, or nothing in the same room. The response covers the whole slot.
    pub fn show(self, ui: &mut Ui, line: Option<&SlotLine>) -> Response {
        let style = self.text_style.unwrap_or(TextStyle::Body);
        let row = ui.text_style_height(&style);
        let dot = row * 0.5;
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row), Sense::hover());
        let Some(line) = line else {
            return response;
        };
        if ui.is_rect_visible(rect) {
            let theme = crate::Theme::from_tokens(&ve_theme::Tokens::of_ui(ui));
            let color = line.status.color(&theme);
            let center = egui::pos2(rect.left() + dot * 0.5 + 1.0, rect.center().y);
            ui.painter().circle_filled(center, dot * 0.5, color);
            let text_left = rect.left() + dot + ui.spacing().item_spacing.x;
            let galley = WidgetText::from(line.text.as_str()).into_galley(
                ui,
                Some(TextWrapMode::Truncate),
                (rect.right() - text_left).max(0.0),
                style,
            );
            let pos = egui::pos2(text_left, rect.center().y - galley.size().y * 0.5);
            ui.painter().galley(pos, galley, ui.visuals().text_color());
        }
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, line.text.as_str())
        });
        let hover = if line.hover.is_empty() {
            line.text.clone()
        } else {
            line.hover.clone()
        };
        response.on_hover_text(hover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_shows_in_its_first_update() {
        let mut s = Settle::new(None).hold(3.0);
        assert_eq!(s.update(Some("lost"), 10.0), &Some("lost"));
        assert_eq!(s.next_change(), None, "nothing waits while it lasts");
    }

    #[test]
    fn a_state_leaves_only_after_the_hold() {
        let mut s = Settle::new(None).hold(3.0);
        s.update(Some("lost"), 10.0);
        assert_eq!(s.update(None, 10.1), &Some("lost"));
        assert_eq!(s.next_change(), Some(13.1));
        assert_eq!(s.update(None, 13.0), &Some("lost"));
        assert_eq!(s.update(None, 13.1), &None);
        assert!(s.at_rest());
    }

    #[test]
    fn a_blinking_state_shows_as_one() {
        let mut s = Settle::new(false).hold(3.0);
        for i in 0..20 {
            let t = f64::from(i) * 0.5;
            // up 0.1 s, down 0.4 s, again and again: never gone 3 s in a row
            assert!(*s.update(true, t));
            assert!(*s.update(false, t + 0.1), "still shown at {t}");
        }
    }

    #[test]
    fn another_state_replaces_the_shown_one_at_once() {
        let mut s = Settle::new(0).hold(3.0);
        s.update(1, 0.0);
        assert_eq!(*s.update(2, 0.1), 2);
        s.update(0, 0.2);
        assert_eq!(
            *s.update(3, 0.3),
            3,
            "a new state does not wait for the hold"
        );
    }

    #[test]
    fn release_skips_the_hold() {
        let mut s = Settle::new(false).hold(3.0);
        s.update(true, 0.0);
        s.update(false, 0.1);
        s.release();
        assert!(s.at_rest());
        assert_eq!(s.next_change(), None);
        assert!(
            *s.update(true, 0.2),
            "and the next state still shows at once"
        );
    }
}
