//! A limit as a mark on the live value it guards.

use std::ops::RangeInclusive;

use egui::accesskit::Role;
use egui::{Align2, Color32, CornerRadius, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use exact_units::format::{Decimals, Field, SignPlace};
use ve_dash::Reading;
use ve_i18n::t;

use crate::asked::{Asked, slide};
use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_WIDTH, Font, Look};
use crate::{Kind, Number, State};

/// The bar's height; the marks reach over it.
const BAR: f32 = 12.0;
/// The room above the bar, where the mark's triangle and the state's word are.
const ABOVE: f32 = 9.0;
/// The room under it.
const BELOW: f32 = 5.0;
/// How far one arrow key moves the mark, as a share of the scale.
const STEP: f64 = 0.02;
/// How a value is written where the caller doesn't say.
const PLAIN: Field = Field::live(Decimals::Places(2)).sign(SignPlace::WhenNegative);

/// A live value over its last seconds, in the unit of the scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Live {
    /// The value now.
    pub now: Option<f64>,
    /// The lowest and the highest of the last seconds, drawn as a pale band.
    pub span: Option<(f64, f64)>,
    /// The highest since it was reset, drawn as a tick.
    pub peak: Option<f64>,
}

/// A live value on its scale with its limit as a mark that is dragged; past the limit the scale is hatched.
///
/// While no limit is set a hollow mark waits at the right end. The arrow keys move the mark in steps of 2 %.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, live: ve_device::Live, limit: &mut Option<f64>) {
/// use ve_device::{Kind, LimitBar, Number};
/// let about = "Cuts the power above this current";
/// let asked = LimitBar::new("Current limit", about, Kind::Current, 0.0..=2.5)
///     .live(live)
///     .limit(*limit)
///     .written(|a| Number::amps(Some(a)))
///     .show(ui);
/// if let Some(amps) = asked.wanted {
///     *limit = Some(amps); // or ask the device and wait for its answer
/// }
/// # }
/// ```
pub struct LimitBar<'a> {
    base: Base<'a>,
    kind: Kind,
    scale: RangeInclusive<f64>,
    live: Live,
    limit: Option<f64>,
    is_fixed: bool,
    width: f32,
    written: Box<dyn Fn(f64) -> Number + 'a>,
}

impl<'a> LimitBar<'a> {
    /// The limit `name` of a value of `kind` on `scale`; `about` says what happens past it.
    pub fn new(name: &'a str, about: &'a str, kind: Kind, scale: RangeInclusive<f64>) -> Self {
        Self {
            base: Base::new(name, about),
            kind,
            scale,
            live: Live::default(),
            limit: None,
            is_fixed: false,
            width: CONTROL_WIDTH,
            written: Box::new(|v| Reading::plain(PLAIN, Some(v), "").into()),
        }
    }

    shared_builders!();

    /// The live value.
    pub fn live(mut self, live: Live) -> Self {
        self.live = live;
        self
    }

    /// Where the limit is set; `None` while there is none.
    pub fn limit(mut self, limit: Option<f64>) -> Self {
        self.limit = limit;
        self
    }

    /// Only shows the value on its scale: no mark to drag, for a level that has no limit.
    pub fn without_limit(mut self) -> Self {
        self.is_fixed = true;
        self
    }

    /// The width; 96 points by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// How a value is written in the tooltip and for a screen reader.
    pub fn written(mut self, write: impl Fn(f64) -> Number + 'a) -> Self {
        self.written = Box::new(write);
        self
    }

    /// Draws it; the answer's `wanted` is the limit asked for, once the mark is let go.
    pub fn show(self, ui: &mut Ui) -> Asked<f64> {
        let look = Look::of(ui);
        let size = vec2(self.width, ABOVE + BAR + BELOW);
        let sense = if self.is_fixed {
            Sense::hover()
        } else {
            self.base.sense(ui, Sense::click_and_drag())
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let bar = Rect::from_min_size(rect.min + vec2(0.0, ABOVE), vec2(self.width, BAR));
        let (lo, hi) = (*self.scale.start(), *self.scale.end());
        let length = if hi > lo { hi - lo } else { 1.0 };
        let share = |v: f64| ((v - lo) / length).clamp(0.0, 1.0);
        let slide = slide(ui, &response, self.limit.map(share), STEP, |x| {
            f64::from((x - bar.left()) / bar.width())
        });
        let value = |share: f64| lo + share * length;
        if ui.is_rect_visible(rect) {
            self.paint(ui, &look, bar, slide.shown, &share);
        }
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let said = match slide.held.map(value).or(self.limit) {
            _ if self.is_fixed => self.live.now.map(&self.written),
            limit => limit.map(&self.written),
        };
        let said = match said {
            Some(number) => number.to_string(),
            None if self.is_fixed || self.base.state.is_dim() => crate::number::NOTHING.to_owned(),
            None => t!("no-limit"),
        };
        let role = if self.is_fixed {
            Role::Meter
        } else {
            Role::Slider
        };
        let mut said = Said::new(role, said);
        if !self.is_fixed {
            said = said.does(t!("limit-drag"));
        }
        let response = self.base.finish(ui, response, said);
        Asked {
            wanted: slide.wanted.map(value),
            held: slide.held.map(value),
            response,
        }
    }

    fn paint(
        &self,
        ui: &Ui,
        look: &Look,
        bar: Rect,
        mark: Option<f64>,
        share: &dyn Fn(f64) -> f64,
    ) {
        let painter = ui.painter();
        let state = &self.base.state;
        let x = |share: f64| bar.left() + share as f32 * bar.width();
        let radius = CornerRadius::same(look.t.radius.s);
        let edge = Stroke::new(look.t.stroke.thin, look.t.colors.line);
        painter.rect(bar, radius, look.well(), edge, StrokeKind::Inside);
        let is_unread = matches!(state, State::Unread(_));
        if let Some(mark) = mark.filter(|_| !is_unread) {
            let past = Rect::from_min_max(pos2(x(mark), bar.top()), bar.max);
            look.hatch(painter, past, &[]);
        }
        let ink = match state {
            State::Gone(_) | State::Unread(_) => look.dim(),
            _ => self.kind.color(&look.t),
        };
        if !is_unread {
            self.paint_live(ui, bar, ink, &|v| x(share(v)));
        }
        if self.is_fixed || is_unread {
            return;
        }
        let ink = match state {
            State::Trouble { .. } => look.t.colors.crit,
            _ if state.is_dim() => look.dim(),
            _ => look.ink(),
        };
        let at = mark.map_or(bar.right(), x);
        if mark.is_some() {
            let line = [pos2(at, bar.top() - 3.0), pos2(at, bar.bottom() + 3.0)];
            painter.line_segment(line, Stroke::new(1.6, ink));
        }
        look.mark(painter, pos2(at, bar.top() - 0.5), ink, mark.is_some());
        if let State::Warning { word, .. } = state {
            let at = pos2(bar.right(), bar.top() - 7.0);
            look.text(
                ui,
                at,
                Align2::RIGHT_CENTER,
                word,
                (Font::Tick, look.t.colors.warn),
            );
        }
    }

    fn paint_live(&self, ui: &Ui, bar: Rect, ink: Color32, x: &dyn Fn(f64) -> f32) {
        let painter = ui.painter();
        let band = |from: f32, to: f32, inset: f32| {
            Rect::from_min_max(
                pos2(from, bar.top() + inset),
                pos2(to, bar.bottom() - inset),
            )
        };
        if let Some((lo, hi)) = self.live.span {
            let rect = band(x(lo), x(hi).max(x(lo) + 1.0), 2.0);
            painter.rect_filled(rect, 0.0, ink.gamma_multiply(0.3));
        }
        if let Some(now) = self.live.now {
            painter.rect_filled(band(bar.left(), x(now), 4.0), 0.0, ink);
        }
        if let Some(peak) = self.live.peak.filter(|p| self.scale.contains(p)) {
            let line = [
                pos2(x(peak), bar.top() + 1.5),
                pos2(x(peak), bar.bottom() - 1.5),
            ];
            painter.add(Shape::line_segment(line, Stroke::new(1.4, ink)));
        }
    }
}
