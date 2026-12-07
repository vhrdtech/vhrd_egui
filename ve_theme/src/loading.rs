//! Loading indicators (THM-30): one loader for each kind of wait.
//!
//! | Loader | Waits for |
//! |---|---|
//! | [`Spinner`] | something of unknown length: a ring whose head leaves a fading tail |
//! | [`TypingDots`] | an answer (an agent, a device): three dots that rise and light in turn |
//! | [`RunningBar`] | a transfer without a total: a segment running along a track |
//! | [`SkeletonRows`] | a list or a table: placeholder rows with a light sweeping across |
//! | [`ProgressRing`] | a known share: a filling ring, the percent inside in tabular digits |
//!
//! All of them take their phase from egui's clock over [`Motion::loop_secs`], so two loaders on screen run in
//! step, and the Debug window's slow motion slows them together. Under reduced motion
//! (`Style::animation_time` 0), or with `.animated(false)`, each shows a still form that is still busy: a
//! three-quarter ring, three dots, a dotted track, grey rows without a sweep. A loader that animates asks for a
//! repaint every frame: show one only for a real wait and drop it the moment the wait ends.
//!
//! Every loader takes `.waiting_for("the device list")`: the tooltip and the accessible label say what it waits
//! for. Sizes are the design note's, on the 4 pt grid; colours come from [`Tokens`].
//!
//! ```
//! # egui::__run_test_ui(|ui| {
//! use ve_theme::loading::{ProgressRing, Spinner};
//! ui.add(Spinner::new().waiting_for("the device list"));
//! ui.add(ProgressRing::new(0.42).waiting_for("the firmware upload"));
//! # });
//! ```

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::{
    Color32, CornerRadius, Pos2, Rect, Response, Sense, Ui, Widget, WidgetInfo, WidgetType, pos2,
    vec2,
};

use crate::motion::{self, Motion};
use crate::paint::{self, Gradient};
use crate::{Tokens, UiExt};

/// The spinner's size inline, in an icon's box, points.
pub const SPINNER_PT: f32 = 16.0;
/// The spinner in a 24 pt row, points.
pub const SPINNER_SMALL_PT: f32 = 12.0;
/// The spinner's stroke, points.
pub const SPINNER_STROKE_PT: f32 = 1.5;
/// The spinner's tail at its shortest and longest, degrees.
pub const TAIL_DEG: (f32, f32) = (110.0, 250.0);
/// The still spinner's arc, degrees: three quarters of a ring.
pub const STILL_ARC_DEG: f32 = 270.0;
/// A typing dot's diameter, points.
pub const DOT_PT: f32 = 4.0;
/// The gap between typing dots, points.
pub const DOT_GAP_PT: f32 = 3.0;
/// How far a typing dot rises, points.
pub const DOT_RISE_PT: f32 = 2.0;
/// The running bar's track height, points.
pub const BAR_PT: f32 = 4.0;
/// The running bar's segment as a share of the track: shortest and longest.
pub const SEGMENT: (f32, f32) = (0.18, 0.42);
/// A skeleton row's height, points.
pub const ROW_PT: f32 = 24.0;
/// The skeleton's two lines: (height in points, share of the row's width).
pub const SKELETON_LINES: [(f32, f32); 2] = [(8.0, 0.5), (6.0, 0.3)];
/// The skeleton sweep's width as a share of the width.
pub const SWEEP: f32 = 0.35;
/// The progress ring with its number, points.
pub const RING_PT: f32 = 32.0;
/// The progress ring without a number, beside a label, points.
pub const RING_SMALL_PT: f32 = 16.0;
/// The progress ring's stroke at its full size, points.
pub const RING_STROKE_PT: f32 = 3.0;
/// The progress ring's number, points.
pub const RING_NUMBER_PT: f32 = 10.5;

/// Where in its loop the clock is, `0.0..1.0`, the same for every loader on screen.
pub fn phase(ui: &Ui) -> f32 {
    let secs = Motion::of_ui(ui).loop_secs.max(f32::EPSILON);
    let time = ui.ctx().input(|i| i.time);
    (time / f64::from(secs)).fract() as f32
}

/// Whether a loader moves: asked to, and no reduced motion. Asks for the next frame when it does.
fn moving(ui: &Ui, animated: bool) -> bool {
    let on = animated && !motion::reduced(ui);
    if on {
        ui.ctx().request_repaint();
    }
    on
}

/// Allocates the box, labels it for accessibility and gives it its tooltip.
fn place(
    ui: &mut Ui,
    size: egui::Vec2,
    kind: &str,
    waiting_for: &Option<String>,
    value: Option<f32>,
) -> Response {
    let (_, response) = ui.allocate_exact_size(size, Sense::hover());
    let label = match waiting_for {
        Some(what) => format!("{kind}: waiting for {what}"),
        None => kind.to_owned(),
    };
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(WidgetType::ProgressIndicator, true, &label);
        info.value = value.map(|v| f64::from(v) * 100.0);
        info
    });
    let tip = match waiting_for {
        Some(what) => format!("Waiting for {what}"),
        None => "Busy".to_owned(),
    };
    response.on_hover_text(tip)
}

/// Mixes `a` towards `b` by `t`.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// A ring whose bright head leaves a fading tail, the tail breathing between 110° and 250°: a wait of unknown
/// length, over a dim track, the head round. 16 pt inline, 12 pt in a 24 pt row, stroke 1.5 pt. Still: a
/// three-quarter ring.
#[derive(Clone, Debug)]
pub struct Spinner {
    size: f32,
    animated: bool,
    waiting_for: Option<String>,
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Spinner {
    /// The inline spinner, [`SPINNER_PT`].
    pub fn new() -> Self {
        Self {
            size: SPINNER_PT,
            animated: true,
            waiting_for: None,
        }
    }

    /// The spinner for a 24 pt row, [`SPINNER_SMALL_PT`].
    pub fn small() -> Self {
        Self {
            size: SPINNER_SMALL_PT,
            ..Self::new()
        }
    }

    /// Another diameter, points.
    #[must_use]
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// `false` shows the still form whatever the motion setting.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// What the spinner waits for: its tooltip and accessible label.
    #[must_use]
    pub fn waiting_for(mut self, what: impl Into<String>) -> Self {
        self.waiting_for = Some(what.into());
        self
    }
}

impl Widget for Spinner {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let moving = moving(ui, self.animated);
        let phase = phase(ui);
        let response = place(
            ui,
            vec2(self.size, self.size),
            "Spinner",
            &self.waiting_for,
            None,
        );
        if !ui.is_rect_visible(response.rect) {
            return response;
        }
        let stroke = SPINNER_STROKE_PT.min(self.size / 4.0);
        let radius = (self.size - stroke) / 2.0;
        let (head, tail) = if moving {
            let breath = 0.5 - 0.5 * (phase * TAU).cos();
            let tail = TAIL_DEG.0 + (TAIL_DEG.1 - TAIL_DEG.0) * breath;
            // two turns a loop would be dizzy: one turn, head leading
            (phase * TAU - FRAC_PI_2, tail.to_radians())
        } else {
            (
                -FRAC_PI_2 + STILL_ARC_DEG.to_radians(),
                STILL_ARC_DEG.to_radians(),
            )
        };
        let primary = t.colors.primary;
        let centre = response.rect.center();
        // a dim track under the whole turn, the tail over it
        paint::arc(ui.painter(), centre, radius, (0.0, TAU), stroke, |_| {
            t.colors.line
        });
        paint::arc(
            ui.painter(),
            centre,
            radius,
            (head - tail, head),
            stroke,
            |spot| {
                // clear at the tail, full at the head
                let a = spot.along.powf(1.5);
                mix(primary.gamma_multiply(0.0), primary, a)
            },
        );
        round_cap(ui.painter(), centre, radius, head, stroke, primary);
        response
    }
}

/// A round end on an arc at `angle`: a disc as wide as the stroke.
fn round_cap(
    painter: &egui::Painter,
    centre: Pos2,
    radius: f32,
    angle: f32,
    stroke: f32,
    color: Color32,
) {
    let at = centre + radius * egui::vec2(angle.cos(), angle.sin());
    painter.circle_filled(at, stroke / 2.0, color);
}

/// Three dots that rise and light in turn: waiting for an answer. Dots 4 pt, gap 3 pt, box 18 × 8 pt. Still:
/// three level, muted dots.
#[derive(Clone, Debug)]
pub struct TypingDots {
    animated: bool,
    waiting_for: Option<String>,
}

impl Default for TypingDots {
    fn default() -> Self {
        Self::new()
    }
}

impl TypingDots {
    /// Three dots in turn.
    pub fn new() -> Self {
        Self {
            animated: true,
            waiting_for: None,
        }
    }

    /// `false` shows the still form whatever the motion setting.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// What the dots wait for (an answer): tooltip and accessible label.
    #[must_use]
    pub fn waiting_for(mut self, what: impl Into<String>) -> Self {
        self.waiting_for = Some(what.into());
        self
    }
}

impl Widget for TypingDots {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let moving = moving(ui, self.animated);
        let phase = phase(ui);
        let width = 3.0 * DOT_PT + 2.0 * DOT_GAP_PT;
        let height = DOT_PT + 2.0 * DOT_RISE_PT;
        let response = place(ui, vec2(width, height), "Typing", &self.waiting_for, None);
        if !ui.is_rect_visible(response.rect) {
            return response;
        }
        for i in 0..3 {
            // each dot's bump is a third of the loop, the next dot starts a third later
            let local = (phase - i as f32 / 3.0).rem_euclid(1.0) * 3.0;
            let bump = if moving && local < 1.0 {
                (local * PI).sin()
            } else {
                0.0
            };
            let x = response.rect.left() + DOT_PT / 2.0 + i as f32 * (DOT_PT + DOT_GAP_PT);
            let y = response.rect.bottom() - DOT_PT / 2.0 - DOT_RISE_PT * bump;
            let color = mix(t.colors.text_muted, t.colors.primary, bump);
            ui.painter().circle_filled(pos2(x, y), DOT_PT / 2.0, color);
        }
        response
    }
}

/// A segment running along a track, stretching mid-run: a transfer of unknown size. Track 4 pt high, segment
/// 18 % to 42 % of the track. Still: a dotted track. The bottom bar's job strip takes it for a job without a
/// total (CHR-5).
#[derive(Clone, Debug)]
pub struct RunningBar {
    width: Option<f32>,
    animated: bool,
    waiting_for: Option<String>,
}

impl Default for RunningBar {
    fn default() -> Self {
        Self::new()
    }
}

impl RunningBar {
    /// A bar as wide as the space left.
    pub fn new() -> Self {
        Self {
            width: None,
            animated: true,
            waiting_for: None,
        }
    }

    /// A fixed width, points.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// `false` shows the still form whatever the motion setting.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// What the bar waits for (the transfer): tooltip and accessible label.
    #[must_use]
    pub fn waiting_for(mut self, what: impl Into<String>) -> Self {
        self.waiting_for = Some(what.into());
        self
    }
}

impl Widget for RunningBar {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let moving = moving(ui, self.animated);
        let phase = phase(ui);
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let response = place(
            ui,
            vec2(width, BAR_PT),
            "Running bar",
            &self.waiting_for,
            None,
        );
        if !ui.is_rect_visible(response.rect) {
            return response;
        }
        let track = response.rect;
        let radius = CornerRadius::same((BAR_PT / 2.0) as u8);
        let c = t.colors;
        if moving {
            ui.painter().rect_filled(track, radius, c.line);
            let len = (SEGMENT.0 + (SEGMENT.1 - SEGMENT.0) * (phase * PI).sin()) * track.width();
            // enters from the left edge, leaves past the right one
            let head = (track.width() + len) * phase;
            let (x0, x1) = ((head - len).max(0.0), head.min(track.width()));
            if x1 > x0 {
                let seg = Rect::from_min_max(
                    pos2(track.left() + x0, track.top()),
                    pos2(track.left() + x1, track.bottom()),
                );
                let ramp =
                    Gradient::even(&[c.primary.gamma_multiply(0.45), c.primary, c.primary_2]);
                // the colour follows the whole segment, even where the track clips it
                let from = pos2(track.left() + head - len, track.center().y);
                let to = pos2(track.left() + head, track.center().y);
                let color = paint::linear(ramp, from, to);
                let clip = ui.painter().with_clip_rect(track);
                paint::fill(&clip, seg, radius, color);
            }
        } else {
            // dots 2 pt apart on a 6 pt pitch: busy, but not going anywhere
            let pitch = 6.0;
            let n = (track.width() / pitch).floor().max(1.0) as usize;
            for i in 0..n {
                let x = track.left() + pitch / 2.0 + i as f32 * pitch;
                ui.painter()
                    .circle_filled(pos2(x, track.center().y), BAR_PT / 4.0, c.primary);
            }
        }
        response
    }
}

/// Placeholder rows with a light sweeping across them: a list or a table while it loads. Rows of 24 pt: a
/// 24 × 24 pt thumbnail (3 pt radius), two pill lines 8 pt and 6 pt high at 50 % and 30 % of the width; the sweep
/// band is 35 % of the width. Still: grey rows without the sweep.
#[derive(Clone, Debug)]
pub struct SkeletonRows {
    rows: usize,
    width: Option<f32>,
    animated: bool,
    waiting_for: Option<String>,
}

impl SkeletonRows {
    /// `rows` placeholder rows.
    pub fn new(rows: usize) -> Self {
        Self {
            rows,
            width: None,
            animated: true,
            waiting_for: None,
        }
    }

    /// A fixed width, points; by default the space left.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// `false` shows the still form whatever the motion setting.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// What the rows wait for (the list): tooltip and accessible label.
    #[must_use]
    pub fn waiting_for(mut self, what: impl Into<String>) -> Self {
        self.waiting_for = Some(what.into());
        self
    }
}

impl Widget for SkeletonRows {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let moving = moving(ui, self.animated);
        let phase = phase(ui);
        let gap = t.space.s;
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let rows = self.rows.max(1) as f32;
        let height = rows * ROW_PT + (rows - 1.0) * gap;
        let response = place(
            ui,
            vec2(width, height),
            "Loading list",
            &self.waiting_for,
            None,
        );
        if !ui.is_rect_visible(response.rect) {
            return response;
        }
        let area = response.rect;
        let base = t.colors.line;
        let light = t.colors.line_strong;
        // the band runs from before the left edge to past the right one
        let band = SWEEP * area.width();
        let centre = area.left() - band / 2.0 + (area.width() + band) * phase;
        let color = move |p: Pos2| {
            if !moving {
                return base;
            }
            let k = 1.0 - ((p.x - centre) / (band / 2.0)).abs();
            let k = k.clamp(0.0, 1.0);
            mix(base, light, k * k * (3.0 - 2.0 * k))
        };
        let thumb_radius = f32::from(t.radius.m);
        for row in 0..self.rows.max(1) {
            let top = area.top() + row as f32 * (ROW_PT + gap);
            let thumb = Rect::from_min_size(pos2(area.left(), top), vec2(ROW_PT, ROW_PT));
            paint::fill(ui.painter(), thumb, thumb_radius, color);
            let text_left = thumb.right() + t.space.s;
            let text_width = (area.right() - text_left).max(0.0);
            let total: f32 = SKELETON_LINES.iter().map(|l| l.0).sum();
            let mut y = top + (ROW_PT - total - t.space.xs) / 2.0;
            for (h, share) in SKELETON_LINES {
                let line = Rect::from_min_size(pos2(text_left, y), vec2(text_width * share, h));
                // pills, as the playground's lines
                paint::fill(ui.painter(), line, h / 2.0, color);
                y += h + t.space.xs;
            }
        }
        response
    }
}

/// A known share as a filling ring from `primary` to `primary_2` with round ends, the percent inside in tabular
/// digits with a smaller `%`: 32 pt with the number (10.5 pt, stroke 3 pt), 16 pt without it beside a label. Needs no motion, so reduced motion changes nothing.
#[derive(Clone, Debug)]
pub struct ProgressRing {
    value: f32,
    number: bool,
    waiting_for: Option<String>,
}

impl ProgressRing {
    /// A ring `value` full, `0.0..=1.0` (clamped; NaN counts as 0).
    pub fn new(value: f32) -> Self {
        Self {
            value: if value.is_nan() {
                0.0
            } else {
                value.clamp(0.0, 1.0)
            },
            number: true,
            waiting_for: None,
        }
    }

    /// The small ring without the number, to sit beside a label.
    #[must_use]
    pub fn small(mut self) -> Self {
        self.number = false;
        self
    }

    /// What the ring waits for (the upload): tooltip and accessible label.
    #[must_use]
    pub fn waiting_for(mut self, what: impl Into<String>) -> Self {
        self.waiting_for = Some(what.into());
        self
    }
}

impl Widget for ProgressRing {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = ui.tokens();
        let c = t.colors;
        let size = if self.number { RING_PT } else { RING_SMALL_PT };
        let response = place(
            ui,
            vec2(size, size),
            "Progress",
            &self.waiting_for,
            Some(self.value),
        );
        if !ui.is_rect_visible(response.rect) {
            return response;
        }
        let stroke = if self.number {
            RING_STROKE_PT
        } else {
            RING_STROKE_PT * 0.5
        };
        let radius = (size - stroke) / 2.0;
        let centre = response.rect.center();
        paint::arc(ui.painter(), centre, radius, (0.0, TAU), stroke, |_| c.line);
        if self.value > 0.0 {
            let start = -FRAC_PI_2;
            let end = start + self.value * TAU;
            let ramp = Gradient::even(&[c.primary, c.primary_2]);
            paint::arc(ui.painter(), centre, radius, (start, end), stroke, |spot| {
                use paint::ColorRamp;
                ramp.at(spot.along)
            });
            round_cap(ui.painter(), centre, radius, start, stroke, c.primary);
            round_cap(ui.painter(), centre, radius, end, stroke, c.primary_2);
        }
        if self.number {
            let text = format!("{}", (self.value * 100.0).round() as u32);
            #[cfg(feature = "fonts")]
            let font = crate::number_font(ui.ctx(), RING_NUMBER_PT);
            #[cfg(not(feature = "fonts"))]
            let font = egui::FontId::monospace(RING_NUMBER_PT);
            // the number and a smaller % after it, centred together
            let painter = ui.painter();
            let number = painter.layout_no_wrap(text, font, c.text);
            let percent = painter.layout_no_wrap(
                "%".to_owned(),
                egui::FontId::proportional(RING_NUMBER_PT * 0.7),
                c.text_muted,
            );
            let width = number.size().x + percent.size().x;
            let left = centre.x - width / 2.0;
            let number_top = centre.y - number.size().y / 2.0;
            let percent_at = pos2(
                left + number.size().x,
                number_top + number.size().y - percent.size().y - 1.0,
            );
            painter.galley(pos2(left, number_top), number, c.text);
            painter.galley(percent_at, percent, c.text_muted);
        }
        response
    }
}

/// The gallery's loaders: each beside its caption, a switch that runs them (off, they show the still forms; on,
/// every one repaints each frame), and a progress ring that follows the sweep.
pub fn demo(ui: &mut Ui) {
    let t = Tokens::of_ui(ui);
    let id = ui.id().with("ve_theme::loading::demo");
    let mut run = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if ui
        .checkbox(&mut run, "Run the loaders")
        .on_hover_text("Off: the still forms. On: every loader repaints each frame, all in step")
        .changed()
    {
        ui.data_mut(|d| d.insert_temp(id, run));
    }
    let share = if run { phase(ui) } else { 0.42 };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(t.space.l, t.space.s);
        ui.add(Spinner::new().animated(run).waiting_for("the device list"));
        ui.add(Spinner::small().animated(run).waiting_for("a row"));
        ui.add(
            TypingDots::new()
                .animated(run)
                .waiting_for("the agent's answer"),
        );
        ui.add(ProgressRing::new(share).waiting_for("the firmware upload"));
        ui.add(
            ProgressRing::new(share)
                .small()
                .waiting_for("the firmware upload"),
        );
    });
    ui.add(
        RunningBar::new()
            .animated(run)
            .waiting_for("a transfer of unknown size"),
    );
    ui.add_space(t.space.s);
    ui.add(
        SkeletonRows::new(3)
            .animated(run)
            .waiting_for("the node list"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_the_design_notes() {
        assert_eq!(3.0 * DOT_PT + 2.0 * DOT_GAP_PT, 18.0);
        assert_eq!(DOT_PT + 2.0 * DOT_RISE_PT, 8.0);
        assert!(SEGMENT.0 < SEGMENT.1);
        assert_eq!(SKELETON_LINES[0].1, 0.5);
    }

    #[test]
    fn progress_ring_clamps_its_value() {
        assert_eq!(ProgressRing::new(1.7).value, 1.0);
        assert_eq!(ProgressRing::new(-1.0).value, 0.0);
        assert_eq!(ProgressRing::new(f32::NAN).value, 0.0);
    }
}
