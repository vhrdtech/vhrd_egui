//! A time as the dip it makes.

use std::ops::RangeInclusive;

use egui::accesskit::Role;
use egui::{Align2, Color32, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use ve_i18n::t;

use crate::asked::{Asked, slide};
use crate::base::{Base, Said, shared_builders};
use crate::look::{CONTROL_HEIGHT, CONTROL_WIDTH, Font, Look};
use crate::number::NOTHING;
use crate::{Kind, Number, State};

/// The room above the box, where the end's mark stands.
const ABOVE: f32 = 6.0;
/// The room of the names before the lines, as wide as a tick and a little air.
const BEFORE: f32 = 62.0;
/// Where the scale starts in the box: the line falls there.
const LEAD: f32 = 10.0;
/// The room after the scale's end.
const TAIL: f32 = 6.0;
/// How deep a line falls.
const DEPTH: f32 = 13.0;
/// The height of the scale's labels.
const TICKS: f32 = 14.0;
/// How far one arrow key moves the end, as a share of the scale.
const STEP: f64 = 0.02;

/// A time drawn as what it does: the line falls, stays down that long and rises again. Its end is dragged on a
/// logarithmic scale; the arrow keys move it.
///
/// ```no_run
/// # fn ui(ui: &mut egui::Ui, off_secs: f64) {
/// use ve_device::{Dip, Kind};
/// let asked = Dip::new("Off time", "How long the power stays off", off_secs, 0.01..=60.0)
///     .line(None, true)
///     .line(Some(Kind::Data), false)
///     .ticks(&[(0.01, "10 ms"), (1.0, "1 s"), (60.0, "60 s")])
///     .width(314.0)
///     .show(ui);
/// # let _ = asked.wanted;
/// # }
/// ```
pub struct Dip<'a> {
    base: Base<'a>,
    secs: f64,
    scale: RangeInclusive<f64>,
    lines: Vec<(Option<Kind>, bool)>,
    ticks: &'a [(f64, &'a str)],
    width: f32,
}

impl<'a> Dip<'a> {
    /// The time `name` of `secs` on `scale`, both in seconds; the scale starts above 0.
    pub fn new(name: &'a str, about: &'a str, secs: f64, scale: RangeInclusive<f64>) -> Self {
        Self {
            base: Base::new(name, about),
            secs,
            scale,
            lines: Vec::new(),
            ticks: &[],
            width: CONTROL_WIDTH,
        }
    }

    shared_builders!();

    /// One line of the picture, green or in the colour of `kind`; `falls` when it goes down for that time, else it
    /// runs through. Without any call there is one line that falls.
    pub fn line(mut self, kind: Option<Kind>, falls: bool) -> Self {
        self.lines.push((kind, falls));
        self
    }

    /// The labels under the scale, at their seconds.
    pub fn ticks(mut self, ticks: &'a [(f64, &'a str)]) -> Self {
        self.ticks = ticks;
        self
    }

    /// The width; 96 points by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Draws it with a name or a [`Tick`](crate::Tick) before each line, 24 points high each; `before` adds them from
    /// the top.
    pub fn show_with(self, ui: &mut Ui, before: impl FnOnce(&mut Ui)) -> Asked<f64> {
        let top = ui.cursor().top() + ABOVE;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let left = ui.cursor().left();
            let room = vec2(BEFORE, CONTROL_HEIGHT * self.lines.len().max(1) as f32);
            let names = Rect::from_min_size(pos2(left, top), room);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(names)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.spacing_mut().item_spacing.y = 0.0;
            before(&mut child);
            ui.add_space(BEFORE);
            self.show(ui)
        })
        .inner
    }

    /// Draws it; the answer's `wanted` is the time asked for in seconds, once the end is let go.
    pub fn show(mut self, ui: &mut Ui) -> Asked<f64> {
        if self.lines.is_empty() {
            self.lines.push((None, true));
        }
        let look = Look::of(ui);
        let box_height = CONTROL_HEIGHT * self.lines.len() as f32;
        let ticks = if self.ticks.is_empty() { 0.0 } else { TICKS };
        let size = vec2(self.width, ABOVE + box_height + ticks);
        let sense = self.base.sense(ui, Sense::click_and_drag());
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let plot = Rect::from_min_size(rect.min + vec2(0.0, ABOVE), vec2(self.width, box_height));
        let lo = self.scale.start().max(f64::MIN_POSITIVE);
        let ratio = (self.scale.end() / lo).max(1.0 + f64::EPSILON).ln();
        let share = |secs: f64| ((secs.max(lo) / lo).ln() / ratio).clamp(0.0, 1.0);
        let secs = |share: f64| lo * (share * ratio).exp();
        let span = self.width - LEAD - TAIL;
        let slide = slide(ui, &response, Some(share(self.secs)), STEP, |x| {
            f64::from((x - plot.left() - LEAD) / span)
        });
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if ui.is_rect_visible(rect) {
            let x = |share: f64| plot.left() + LEAD + share as f32 * span;
            for (at, label) in self.ticks {
                let at = x(share(*at));
                let half = look.width(ui, label, Font::Tick) / 2.0;
                let at = at.clamp(
                    plot.left() + half,
                    (plot.right() - half).max(plot.left() + half),
                );
                let at = pos2(at, plot.bottom() + TICKS / 2.0 + 1.0);
                look.text(
                    ui,
                    at,
                    Align2::CENTER_CENTER,
                    label,
                    (Font::Tick, look.quiet()),
                );
            }
            let grid: Vec<f32> = self.ticks.iter().map(|(at, _)| x(share(*at))).collect();
            self.paint(ui, &look, plot, (&grid, x(slide.shown.unwrap_or(0.0))));
        }
        let shown = slide.held.map_or(self.secs, secs);
        let said = match self.base.state {
            State::Unread(_) => NOTHING.to_owned(),
            _ => Number::secs(Some(shown)).to_string(),
        };
        let said = Said::new(Role::Slider, said).does(t!("dip-drag"));
        let response = self.base.finish(ui, response, said);
        Asked {
            wanted: slide.wanted.map(secs),
            held: slide.held.map(secs),
            response,
        }
    }

    /// `grid` are the places of the ticks, `end` is where the dip ends.
    fn paint(&self, ui: &Ui, look: &Look, plot: Rect, (grid, end): (&[f32], f32)) {
        let painter = ui.painter();
        let c = &look.t.colors;
        let state = &self.base.state;
        look.plate(painter, plot, look.well(), c.line);
        if matches!(state, State::NotNow(_)) {
            look.hatch(painter, plot, &[]);
        }
        if matches!(state, State::Unread(_)) {
            let ink = look.quiet();
            look.text(
                ui,
                plot.center(),
                Align2::CENTER_CENTER,
                NOTHING,
                (Font::Word, ink),
            );
            return;
        }
        let start = plot.left() + LEAD;
        for at in grid {
            let line = Stroke::new(look.t.stroke.thin, c.line.gamma_multiply(0.6));
            painter.vline(*at, plot.shrink(1.0).y_range(), line);
        }
        if let State::Busy {
            share: Some(share), ..
        } = state
        {
            let done = Rect::from_min_max(
                pos2(start, plot.top() + 1.0),
                pos2(egui::lerp(start..=end, *share), plot.bottom() - 1.0),
            );
            painter.rect_filled(done, 0.0, c.status.info.solid.gamma_multiply(0.2));
            let edge = Stroke::new(1.4, c.status.info.solid);
            painter.vline(done.right(), done.y_range(), edge);
        }
        for (index, (kind, falls)) in self.lines.iter().enumerate() {
            let ink = match kind {
                _ if state.is_dim() => look.dim(),
                Some(kind) => kind.color(&look.t),
                None => c.good,
            };
            let y = plot.top() + index as f32 * CONTROL_HEIGHT;
            paint_line(ui, (plot, y), (start, end), ink, *falls);
        }
        let ink = if state.is_dim() {
            look.dim()
        } else {
            look.ink()
        };
        let line = [pos2(end, plot.top() - 2.0), pos2(end, plot.bottom())];
        painter.line_segment(line, Stroke::new(1.2, ink));
        look.mark(painter, pos2(end, plot.top() - 0.5), ink, true);
        if let (State::Warning { word, .. } | State::Trouble { word, .. }, Some(tone)) =
            (state, look.tone(state))
        {
            let at = plot.right_bottom() + vec2(-4.0, -7.0);
            look.text(ui, at, Align2::RIGHT_CENTER, word, (Font::Tick, tone));
        }
    }
}

/// One line of the picture in the row at `y`: down from `start` to `end`, or straight through.
fn paint_line(
    ui: &Ui,
    (plot, y): (Rect, f32),
    (start, end): (f32, f32),
    ink: Color32,
    falls: bool,
) {
    let (left, right) = (plot.left() + 1.0, plot.right() - 1.0);
    let points = if falls {
        let (high, low) = (y + 5.0, y + 5.0 + DEPTH);
        vec![
            pos2(left, high),
            pos2(start, high),
            pos2(start, low),
            pos2(end, low),
            pos2(end, high),
            pos2(right, high),
        ]
    } else {
        let y = y + CONTROL_HEIGHT / 2.0;
        vec![pos2(left, y), pos2(right, y)]
    };
    let ink = if falls { ink } else { ink.gamma_multiply(0.5) };
    ui.painter().add(Shape::line(points, Stroke::new(1.6, ink)));
}
