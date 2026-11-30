//! Settled states: a state that may be short-lived shows only once it has lasted, and stays a minimum time once
//! shown, so what it inserts into the layout does not blink in and out.
//!
//! [`Settle`] is the plain state machine on a clock of seconds; [`settled`] keeps one in egui's temp memory and
//! asks for the repaint that shows the next change. [`StatusSlot`] is the reserved line a short-lived state goes
//! to instead: it always takes its room, so its text coming and going moves nothing.

use egui::{AsIdSalt, Id, Response, Sense, TextStyle, TextWrapMode, Ui, Vec2, WidgetText};

use crate::status::Status;

/// Seconds a new state must last before it shows, by default.
pub const ENTER_AFTER_S: f64 = 1.5;

/// Seconds a shown state stays at least, by default, also when it ends sooner.
pub const KEEP_AT_LEAST_S: f64 = 3.0;

/// A value that shows once it has lasted, and keeps showing a minimum time.
///
/// The value it is made with is the *rest* value: what shows when nothing is going on (`None`, `false`, an empty
/// state). Leaving the rest needs the new value to last [`Settle::enter_after`] seconds; a value shown, other than
/// the rest, stays at least [`Settle::keep_at_least`] seconds before another one or the rest replaces it. A change
/// from one shown value to another waits only for the keep. Time is in seconds on any clock that only goes up, like
/// egui's `input.time`.
///
/// ```
/// use ve_dash::Settle;
///
/// let mut banner = Settle::new(false).enter_after(1.5).keep_at_least(3.0);
/// assert!(!banner.update(true, 0.0), "a drop of a moment does not show");
/// assert!(!banner.update(false, 0.5));
/// assert!(!banner.update(true, 1.0));
/// assert!(banner.update(true, 2.5), "it lasted 1.5 s: now it shows");
/// assert!(banner.update(false, 3.0), "and stays its 3 s");
/// assert!(!banner.update(false, 5.5));
/// ```
#[derive(Clone, Debug)]
pub struct Settle<T> {
    rest: T,
    shown: T,
    /// When `shown` began to show.
    shown_at: f64,
    /// A raw value other than `shown`, and since when it has been the raw value.
    pending: Option<(T, f64)>,
    enter_after_s: f64,
    keep_at_least_s: f64,
}

impl<T: Clone + PartialEq> Settle<T> {
    /// A settled value resting at `rest`, with the defaults [`ENTER_AFTER_S`] and [`KEEP_AT_LEAST_S`].
    pub fn new(rest: T) -> Self {
        Self {
            shown: rest.clone(),
            rest,
            shown_at: f64::NEG_INFINITY,
            pending: None,
            enter_after_s: ENTER_AFTER_S,
            keep_at_least_s: KEEP_AT_LEAST_S,
        }
    }

    /// Seconds a value other than the rest must last before it shows; 0 shows it at once.
    #[must_use]
    pub fn enter_after(mut self, seconds: f64) -> Self {
        self.enter_after_s = seconds.max(0.0);
        self
    }

    /// Seconds a shown value other than the rest stays at least; 0 lets it go at once.
    #[must_use]
    pub fn keep_at_least(mut self, seconds: f64) -> Self {
        self.keep_at_least_s = seconds.max(0.0);
        self
    }

    /// Takes the raw value at `now` and returns what shows.
    pub fn update(&mut self, raw: T, now: f64) -> &T {
        if raw == self.shown {
            self.pending = None;
            return &self.shown;
        }
        let since = match &self.pending {
            Some((value, since)) if *value == raw => *since,
            _ => now,
        };
        if now >= self.change_at(&raw, since) {
            self.shown = raw;
            self.shown_at = now;
            self.pending = None;
        } else {
            self.pending = Some((raw, since));
        }
        &self.shown
    }

    /// Shows `value` from `now` on at once, skipping the wait: for a first frame that has nothing else to show.
    pub fn show_now(&mut self, value: T, now: f64) {
        if value != self.shown {
            self.shown = value;
            self.shown_at = now;
        }
        self.pending = None;
    }

    /// What shows.
    pub fn shown(&self) -> &T {
        &self.shown
    }

    /// Whether the shown value is the rest.
    pub fn at_rest(&self) -> bool {
        self.shown == self.rest
    }

    /// When the waiting raw value will show, if it stays the raw value: the time to repaint at. `None` while
    /// nothing waits.
    pub fn next_change(&self) -> Option<f64> {
        self.pending
            .as_ref()
            .map(|(value, since)| self.change_at(value, *since))
    }

    /// When `raw`, the raw value since `since`, replaces the shown one.
    fn change_at(&self, raw: &T, since: f64) -> f64 {
        let entered = if self.shown == self.rest && *raw != self.rest {
            since + self.enter_after_s
        } else {
            since
        };
        let kept = if self.shown == self.rest {
            f64::NEG_INFINITY
        } else {
            self.shown_at + self.keep_at_least_s
        };
        entered.max(kept)
    }
}

/// [`Settle`] kept in egui temp memory under `id_salt` (scoped to `ui.id()`), on egui's clock: returns what shows
/// for `raw` this frame, resting at `rest`, with the default times. Asks for a repaint when the next change is due,
/// so a state that lasts shows without other input.
///
/// ```ignore
/// if ve_dash::settled(ui, "link", false, link_down) {
///     ui.label("Нет связи с ТВ");
/// }
/// ```
pub fn settled<T>(ui: &Ui, id_salt: impl AsIdSalt, rest: T, raw: T) -> T
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    settled_with(ui, id_salt, || Settle::new(rest), raw)
}

/// [`settled`] with a [`Settle`] of its own times: `make` builds it the first time.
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
    fn a_blip_never_shows() {
        let mut s = Settle::new(false).enter_after(1.5).keep_at_least(3.0);
        for i in 0..10 {
            let t = f64::from(i) * 0.5;
            // up 0.4 s, down 0.1 s, again and again: never 1.5 s in a row
            assert!(!s.update(true, t));
            assert!(!s.update(false, t + 0.4));
        }
        assert!(s.at_rest());
    }

    #[test]
    fn a_lasting_state_enters_after_the_hold_and_stays_the_keep() {
        let mut s = Settle::new(None).enter_after(1.5).keep_at_least(3.0);
        assert_eq!(s.update(Some("lost"), 10.0), &None);
        assert_eq!(s.next_change(), Some(11.5));
        assert_eq!(s.update(Some("lost"), 11.5), &Some("lost"));
        // It ends at once: still shown until 14.5.
        assert_eq!(s.update(None, 11.6), &Some("lost"));
        assert_eq!(s.next_change(), Some(14.5));
        assert_eq!(s.update(None, 14.5), &None);
    }

    #[test]
    fn one_shown_state_gives_way_to_another_after_the_keep_without_a_new_hold() {
        let mut s = Settle::new(0).enter_after(1.0).keep_at_least(2.0);
        s.update(1, 0.0);
        assert_eq!(*s.update(1, 1.0), 1);
        assert_eq!(*s.update(2, 1.5), 1, "kept until 3.0");
        assert_eq!(*s.update(2, 3.0), 2, "no second hold: it was in already");
    }

    #[test]
    fn a_state_that_comes_back_within_the_keep_never_left() {
        let mut s = Settle::new(false).enter_after(1.0).keep_at_least(3.0);
        s.update(true, 0.0);
        s.update(true, 1.0);
        assert!(s.update(false, 2.0));
        assert!(s.update(true, 2.5));
        assert_eq!(s.next_change(), None, "nothing waits");
        assert!(s.update(true, 10.0));
    }

    #[test]
    fn show_now_skips_the_hold_and_still_keeps() {
        let mut s = Settle::new(false).enter_after(1.5).keep_at_least(3.0);
        s.show_now(true, 0.0);
        assert!(*s.shown());
        assert!(s.update(false, 1.0));
        assert!(!s.update(false, 3.0));
    }
}
