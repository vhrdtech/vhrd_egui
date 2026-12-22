//! The last seconds of a value, up to now at the right end.

use std::ops::RangeInclusive;

use egui::accesskit::Role;
use egui::{Align2, Color32, Mesh, Rect, Response, Sense, Shape, Stroke, Ui, Widget, pos2, vec2};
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
            limit: None,
            bands: &[],
            size: vec2(CONTROL_WIDTH, HEIGHT),
        }
    }

    shared_builders!();

    /// The `samples` of a value of `kind`, the newest last and evenly spaced; `top` is the value at the lane's top.
    pub fn trace(mut self, kind: Kind, samples: &'a [f32], top: f32) -> Self {
        self.trace = Some((kind, samples, top));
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
            paint_trace(ui, rect, (samples, top), ink);
        }
        for band in self.bands {
            self.paint_band(ui, look, rect, band);
        }
        if let (Some(limit), Some((_, _, top))) = (self.limit, self.trace) {
            let y = rect.bottom() - (limit / top).clamp(0.0, 1.0) * rect.height();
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

/// The trace and the area under it.
fn paint_trace(ui: &Ui, rect: Rect, (samples, top): (&[f32], f32), ink: Color32) {
    if samples.len() < 2 || top <= 0.0 {
        baseline(ui, rect, ink);
        return;
    }
    let step = rect.width() / (samples.len() - 1) as f32;
    let points: Vec<_> = samples
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let share = if v.is_finite() {
                (v / top).clamp(0.0, 1.0)
            } else {
                0.0
            };
            pos2(
                rect.left() + i as f32 * step,
                rect.bottom() - share * rect.height(),
            )
        })
        .collect();
    let area = ink.gamma_multiply(AREA);
    let mut mesh = Mesh::default();
    for (i, p) in (0_u32..).zip(&points) {
        mesh.colored_vertex(*p, area);
        mesh.colored_vertex(pos2(p.x, rect.bottom()), area);
        if i > 0 {
            let at = 2 * i;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
    ui.painter().add(Shape::line(points, Stroke::new(1.2, ink)));
}
