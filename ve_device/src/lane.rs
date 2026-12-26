//! The last seconds of a value, up to now at the right end.

use std::ops::RangeInclusive;

use egui::accesskit::Role;
use egui::{
    Align2, Color32, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Widget, pos2, vec2,
};
use ve_i18n::t;

use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_WIDTH, Font, Look};
use crate::{Kind, State};

/// A lane's height.
const HEIGHT: f32 = 18.0;
/// The area under a trace: this much of its colour.
const AREA: f32 = 0.14;
/// The ground of a band: this much of its colour.
const BAND: f32 = 0.18;

/// What a [`Band`], a contact or a piece of copper says, which sets its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandTone {
    /// On, live.
    On,
    /// Off or free: a thin line.
    Off,
    /// Work under way.
    Busy,
    /// It did not work.
    Trouble,
    /// In use by something of this kind.
    Kind(Kind),
}

impl BandTone {
    /// Its colour; nothing that is off has one.
    pub(crate) fn color(self, look: &Look) -> Option<Color32> {
        let c = &look.t.colors;
        match self {
            Self::On => Some(c.good),
            Self::Busy => Some(c.status.info.solid),
            Self::Trouble => Some(c.crit),
            Self::Kind(kind) => Some(kind.color(&look.t)),
            Self::Off => None,
        }
    }
}

/// A stretch of a lane with one state and its word.
#[derive(Clone, Debug, PartialEq)]
pub struct Band<'a> {
    /// From where to where, as shares of the lane: 0 is its left end, 1 is now.
    pub span: RangeInclusive<f32>,
    /// The state.
    pub tone: BandTone,
    /// Its word, shown where it fits.
    pub word: &'a str,
}

/// The last seconds of a value: its trace, or the states it went through. Now is the right end.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, amps: &[f32]) {
/// use ve_device::{Kind, Lane};
/// ui.add(Lane::new("Current", "The last 8 s").trace(Kind::Current, amps, 0.1).limit(0.08));
/// # }
/// ```
#[must_use = "add it with ui.add"]
pub struct Lane<'a> {
    base: Base<'a>,
    trace: Option<(Kind, &'a [f32], f32)>,
    bottom: f32,
    limit: Option<f32>,
    bands: &'a [Band<'a>],
    size: egui::Vec2,
}

impl<'a> Lane<'a> {
    /// The lane of the value `name`; `about` says how far back it goes.
    pub fn new(name: &'a str, about: &'a str) -> Self {
        Self {
            base: Base::new(name, about),
            trace: None,
            bottom: 0.0,
            limit: None,
            bands: &[],
            size: vec2(CONTROL_WIDTH, HEIGHT),
        }
    }

    shared_builders!();

    /// The `samples` of a value of `kind`, the newest last and evenly spaced; `top` is the value at the lane's top.
    /// Where a sample is not a number (`f32::NAN`) nothing is drawn: there was no value yet, or it is lost.
    pub fn trace(mut self, kind: Kind, samples: &'a [f32], top: f32) -> Self {
        self.trace = Some((kind, samples, top));
        self
    }

    /// The value at the lane's lower edge, 0 by default: below zero for a value that can turn round, such as a current
    /// that flows back. A line at zero then shows, and the area under the trace starts there.
    ///
    /// The span is the app's: pass the same one while the samples move, and nothing jumps.
    ///
    /// ```no_run
    /// # fn ui(ui: &mut egui::Ui, amps: &[f32]) {
    /// use ve_device::{Kind, Lane};
    /// ui.add(Lane::new("Current", "The last 8 s").trace(Kind::Current, amps, 0.5).bottom(-0.5));
    /// # }
    /// ```
    pub fn bottom(mut self, bottom: f32) -> Self {
        self.bottom = bottom;
        self
    }

    /// A dashed line at this value.
    pub fn limit(mut self, limit: f32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// The states it went through; over a trace they mark stretches of it along the lower edge.
    pub fn bands(mut self, bands: &'a [Band<'a>]) -> Self {
        self.bands = bands;
        self
    }

    /// The size; 96 by 18 points by default.
    pub fn size(mut self, size: egui::Vec2) -> Self {
        self.size = size;
        self
    }

    fn axis(&self, rect: Rect, top: f32) -> Axis {
        Axis {
            rect,
            bottom: self.bottom,
            top,
        }
    }

    pub(crate) fn paint(&self, ui: &Ui, look: &Look, rect: Rect) {
        let is_gone = matches!(self.base.state, State::Gone(_));
        if let State::Unread(_) | State::NotNow(_) = self.base.state {
            baseline(ui, rect, look.t.colors.line_strong);
            if self.base.name.is_empty() {
                return; // a lane in a line or a strip: what is missing stands beside it
            }
            let word = if matches!(self.base.state, State::Unread(_)) {
                t!("lane-unread")
            } else {
                t!("lane-not-recorded")
            };
            let ink = look.quiet();
            look.text_within(ui, rect, Align2::CENTER_CENTER, &word, (Font::Note, ink));
            return;
        }
        if let Some((kind, samples, top)) = self.trace {
            let ink = if is_gone {
                look.dim()
            } else {
                kind.color(&look.t)
            };
            let axis = self.axis(rect, top);
            if axis.has_both_signs() {
                // fainter than the trace, also when that has lost its colour
                let ink = if is_gone {
                    look.t.colors.line
                } else {
                    look.quiet()
                };
                let zero = axis.y(0.0);
                ui.painter()
                    .hline(rect.x_range(), zero, Stroke::new(1.0, ink));
            }
            paint_trace(ui, &axis, samples, ink);
        }
        for band in self.bands {
            self.paint_band(ui, look, rect, band);
        }
        if let (Some(limit), Some((_, _, top))) = (self.limit, self.trace) {
            let axis = self.axis(rect, top);
            let y = axis.y(limit);
            let ink = if is_gone {
                look.dim()
            } else {
                look.tone(&self.base.state).unwrap_or(look.soft())
            };
            let line = [pos2(rect.left(), y), pos2(rect.right(), y)];
            let dashes = Shape::dashed_line(&line, Stroke::new(1.0, ink), 3.0, 3.0);
            ui.painter().extend(dashes);
        }
    }

    fn paint_band(&self, ui: &Ui, look: &Look, rect: Rect, band: &Band<'_>) {
        let is_live = !matches!(self.base.state, State::Gone(_));
        let x = |share: f32| egui::lerp(rect.x_range(), share.clamp(0.0, 1.0));
        let span =
            Rect::from_x_y_ranges(x(*band.span.start())..=x(*band.span.end()), rect.y_range());
        let tone = band.tone.color(look);
        let line = tone.filter(|_| is_live).unwrap_or(look.dim());
        let is_marked = tone.is_some();
        if is_marked {
            // over a trace only the lower edge: the ground is the trace's
            if self.trace.is_none() {
                ui.painter()
                    .rect_filled(span, 0.0, line.gamma_multiply(BAND));
            }
            look.lower_edge(ui.painter(), span, line);
        } else {
            baseline(ui, span, line);
        }
        if look.width(ui, band.word, Font::Tick) + 8.0 > span.width() {
            return;
        }
        let over_trace = self.trace.is_some();
        let ink = match tone {
            Some(tone) if over_trace => tone,
            Some(_) if is_live => look.ink(),
            _ => look.quiet(),
        };
        let lift = if over_trace { -4.0 } else { 0.0 };
        let at = pos2(
            span.left() + if over_trace { 2.0 } else { 5.0 },
            span.center().y + lift,
        );
        look.text(ui, at, Align2::LEFT_CENTER, band.word, (Font::Tick, ink));
    }
}

impl Widget for Lane<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(self.size, Sense::hover());
        if ui.is_rect_visible(rect) {
            self.paint(ui, &Look::of(ui), rect);
        }
        let now = self.bands.last().map_or("", |b| b.word);
        let said = Said::new(Role::Image, self.base.state.word().unwrap_or(now));
        self.base.finish(ui, response, said)
    }
}

fn baseline(ui: &Ui, rect: Rect, ink: Color32) {
    let y = rect.bottom() - 0.5;
    let line = [pos2(rect.left(), y), pos2(rect.right(), y)];
    ui.painter().line_segment(line, Stroke::new(1.0, ink));
}

/// The span of a lane's values on its height.
struct Axis {
    rect: Rect,
    bottom: f32,
    top: f32,
}

impl Axis {
    fn has_both_signs(&self) -> bool {
        self.bottom < 0.0 && self.top > 0.0
    }

    /// Where `value` is; one outside the span is at its edge.
    fn y(&self, value: f32) -> f32 {
        let share = (value - self.bottom) / (self.top - self.bottom);
        self.rect.bottom() - share.clamp(0.0, 1.0) * self.rect.height()
    }
}

/// The trace and the area between it and zero.
fn paint_trace(ui: &Ui, axis: &Axis, samples: &[f32], ink: Color32) {
    let rect = axis.rect;
    if samples.len() < 2 || axis.top <= axis.bottom {
        baseline(ui, rect, ink);
        return;
    }
    let step = rect.width() / (samples.len() - 1) as f32;
    let points: Vec<_> = samples
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let at = pos2(rect.left() + i as f32 * step, axis.y(*v));
            v.is_finite().then_some(at)
        })
        .collect();
    for run in points.split(Option::is_none) {
        paint_run(
            ui,
            run.iter().flatten().copied().collect(),
            axis.y(0.0),
            ink,
        );
    }
}

/// A stretch of a trace without a gap, and the area between it and `zero`.
fn paint_run(ui: &Ui, points: Vec<Pos2>, zero: f32, ink: Color32) {
    if points.len() < 2 {
        return;
    }
    let area = ink.gamma_multiply(AREA);
    let mut mesh = Mesh::default();
    for (i, p) in (0_u32..).zip(with_crossings(&points, zero)) {
        mesh.colored_vertex(p, area);
        mesh.colored_vertex(pos2(p.x, zero), area);
        if i > 0 {
            let at = 2 * i;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
    ui.painter().add(Shape::line(points, Stroke::new(1.2, ink)));
}

/// `points` with one more wherever the line between two crosses `zero`, so the area turns over there.
fn with_crossings(points: &[Pos2], zero: f32) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(points.len());
    for p in points {
        if let Some(&Pos2 { x, y }) = out.last()
            && (y - zero) * (p.y - zero) < 0.0
        {
            out.push(pos2(egui::remap(zero, y..=p.y, x..=p.x), zero));
        }
        out.push(*p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(bottom: f32, top: f32) -> Axis {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 20.0));
        Axis { rect, bottom, top }
    }

    #[test]
    fn zero_is_inside_only_when_the_span_holds_both_signs() {
        assert!(axis(-0.5, 0.5).has_both_signs());
        assert_eq!(axis(-0.5, 0.5).y(0.0), 10.0);
        for (bottom, top) in [(0.0, 1.0), (4.5, 5.5), (-2.0, 0.0)] {
            assert!(!axis(bottom, top).has_both_signs(), "{bottom} to {top}");
        }
        assert_eq!(axis(4.5, 5.5).y(0.0), 20.0);
        assert_eq!(axis(-2.0, 0.0).y(0.0), 0.0);
    }

    #[test]
    fn a_value_outside_the_span_stays_at_its_edge() {
        assert_eq!(axis(-0.5, 0.5).y(-9.0), 20.0);
        assert_eq!(axis(-0.5, 0.5).y(9.0), 0.0);
        assert_eq!(axis(0.0, 1.0).y(-9.0), 20.0);
    }

    #[test]
    fn the_area_turns_over_where_the_trace_crosses_zero() {
        let points = [pos2(0.0, 5.0), pos2(10.0, 15.0), pos2(20.0, 15.0)];
        let crossed = [points[0], pos2(5.0, 10.0), points[1], points[2]];
        assert_eq!(with_crossings(&points, 10.0), crossed);
        assert_eq!(with_crossings(&points, 20.0), points);
    }
}
