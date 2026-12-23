//! Moving by steps: the − and + buttons, the arrow keys, and [`CountField`], a count between two buttons.

use std::ops::RangeInclusive;

use egui::{
    Align2, CursorIcon, EventFilter, Id, Key, Rect, Response, Sense, StrokeKind, Ui, Vec2, Widget,
    WidgetInfo, WidgetType, vec2,
};

use super::look::{Look, OFF_OPACITY};
use super::say::{Say, says};

/// Side of a − or + button, points.
pub(super) const STEP_BUTTON: f32 = 22.0;
/// Half the length of the button's strokes, points.
const SIGN: f32 = 3.5;
/// Room for the number between the buttons, points.
const COUNT_WIDTH: f32 = 28.0;
/// Between the number and the buttons, points.
const COUNT_GAP: f32 = 4.0;

/// The steps the Left and Right keys ask of the focused `r`, right counted up. The part keeps those keys for itself.
pub(super) fn arrow_steps(ui: &Ui, r: &Response) -> i32 {
    if !r.has_focus() {
        return 0;
    }
    let keep = EventFilter {
        horizontal_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(r.id, keep));
    ui.input(|i| {
        let pressed = |key| i32::try_from(i.num_presses(key)).unwrap_or(i32::MAX);
        pressed(Key::ArrowRight).saturating_sub(pressed(Key::ArrowLeft))
    })
}

/// `index` moved by `steps` within `0..count`.
pub(super) fn step_index(index: usize, steps: i32, count: usize) -> usize {
    let by = steps.unsigned_abs() as usize;
    let moved = if steps < 0 {
        index.saturating_sub(by)
    } else {
        index.saturating_add(by)
    };
    moved.min(count.saturating_sub(1))
}

/// The handle of the slider `r`, at `at`: where the pointer is across the screen while it drags the handle. A press on
/// it gives the slider the keyboard and moves nothing.
pub(super) fn drag_handle(ui: &Ui, r: &mut Response, at: Rect) -> Option<f32> {
    // No stop of Tab: the slider is one.
    let handle = ui
        .interact(at, r.id.with("handle"), Sense::CLICK | Sense::DRAG)
        .on_hover_cursor(CursorIcon::ResizeHorizontal);
    // At the release too: egui takes the focus from what a click did not hit, and the handle lies over the slider.
    if handle.is_pointer_button_down_on() || handle.clicked() {
        r.request_focus();
    }
    let x = if handle.dragged() {
        handle.interact_pointer_pos().map(|pos| pos.x)
    } else {
        None
    };
    *r |= handle;
    x
}

/// Which way a step button goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Less,
    More,
}

/// A − or + button called `name`; true when pressed. At the end of the range (`at_end`) it is dimmed.
pub(super) fn step_button(
    ui: &Ui,
    rect: Rect,
    id: Id,
    (step, name): (Step, &str),
    at_end: bool,
) -> bool {
    let look = Look::of(ui);
    let mut painter = ui.painter().clone();
    let sense = if at_end {
        painter.multiply_opacity(OFF_OPACITY);
        Sense::hover()
    } else {
        Sense::click()
    };
    let r = ui.interact(rect, id, sense);
    let on = ui.is_enabled() && !at_end;
    let hot = on && r.hovered();
    let radius = look.tokens.radius.m;
    let (line, ink) = if hot {
        (look.muted, look.ink)
    } else {
        (look.line, look.label)
    };
    painter.rect_stroke(rect, radius, look.thin(line), StrokeKind::Inside);
    let c = rect.center();
    painter.hline(c.x - SIGN..=c.x + SIGN, c.y, look.thin(ink));
    if step == Step::More {
        painter.vline(c.x, c.y - SIGN..=c.y + SIGN, look.thin(ink));
    }
    look.focus_ring(&painter, rect, radius, &r);
    let sign = if step == Step::More { '+' } else { '−' };
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, format!("{name} {sign}")));
    on && r.clicked()
}

/// A count between a − and a + button: "− 8 +". The arrow keys step it too.
#[must_use = "pass it to ui.add()"]
pub struct CountField<'a> {
    name: String,
    count: &'a mut u32,
    range: RangeInclusive<u32>,
    text: Option<String>,
    say: Say,
}

impl<'a> CountField<'a> {
    /// `count` within `range`, called `name` by assistive tools.
    pub fn new(name: impl Into<String>, count: &'a mut u32, range: RangeInclusive<u32>) -> Self {
        Self {
            name: name.into(),
            count,
            range,
            text: None,
            say: Say::default(),
        }
    }

    /// Shows `text` in place of the number while it is `Some`: "all".
    pub fn text(mut self, text: Option<impl Into<String>>) -> Self {
        self.text = text.map(Into::into);
        self
    }

    says!();
}

impl Widget for CountField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let width = 2.0 * (STEP_BUTTON + COUNT_GAP) + COUNT_WIDTH;
        let (id, rect) = ui.allocate_space(vec2(width, STEP_BUTTON));
        let less = Rect::from_min_size(rect.min, Vec2::splat(STEP_BUTTON));
        let more = Rect::from_min_size(
            rect.right_top() - vec2(STEP_BUTTON, 0.0),
            Vec2::splat(STEP_BUTTON),
        );
        let number = rect.shrink2(vec2(STEP_BUTTON + COUNT_GAP, 0.0));
        let part = self
            .say
            .place(ui, number, id, Sense::focusable_noninteractive());
        let before = *self.count;
        let (low, high) = (*self.range.start(), *self.range.end());
        let ends = [!part.on || before <= low, !part.on || before >= high];
        let mut steps = if part.on { arrow_steps(ui, &part.r) } else { 0 };
        if step_button(ui, less, id.with("less"), (Step::Less, &self.name), ends[0]) {
            steps -= 1;
        }
        if step_button(ui, more, id.with("more"), (Step::More, &self.name), ends[1]) {
            steps += 1;
        }
        // `max` then `min`: a range that holds nothing must not panic.
        *self.count = before.saturating_add_signed(steps).max(low).min(high);
        let text = self.text.unwrap_or_else(|| self.count.to_string());
        part.painter.text(
            number.center(),
            Align2::CENTER_CENTER,
            text,
            look.mono_font(look.label_font().size),
            look.ink,
        );
        look.focus_ring(&part.painter, number, look.tokens.radius.s, &part.r);
        let mut r = part.r;
        if *self.count != before {
            r.mark_changed();
        }
        r.widget_info(|| WidgetInfo::slider(part.on, f64::from(*self.count), &self.name));
        self.say.on(r, &self.name)
    }
}
