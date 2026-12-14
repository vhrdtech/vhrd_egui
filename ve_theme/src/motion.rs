//! Motion tokens and the animation helpers every animated piece shares (THM-23).
//!
//! [`Motion`] holds the durations and the easing ([`Tokens::motion`](crate::Tokens)); the helpers read the
//! effective values for a `Ui` through [`Motion::of_ui`]:
//!
//! - [`fade`]: 0 → 1 over the hover time, for hover and focus feedback.
//! - [`toggle`]: 0 → 1 over the toggle time, for switches, check marks and chips.
//! - [`slide`]: 0 → 1 over the panel time, for folding and a panel or sheet coming in.
//! - [`Glide`]: a value, point or rectangle that runs from where it is to a new target over the glide time:
//!   a selection marker, a segmented pill, a tab underline.
//! - [`duration`]: any other duration with the same slow-down and reduced motion; [`Motion::progress`] eases
//!   a transition timed from its start.
//! - [`blink`]: on and off each [`Motion::blink_secs`], for a thing that needs attention, as long as it does;
//!   [`blink_after`]: the same for [`Motion::blink_for_secs`] after something arrives, then steady on.
//!
//! Code without a `Ui` (a modal sheet, a window's layer) reads the same through [`Motion::of_ctx`],
//! [`reduced_in`], [`duration_in`], [`blink_in`] and [`blink_after_in`].
//!
//! Reduced motion: egui has no flag of its own, so `Style::animation_time` 0 means no motion. Every transition
//! then lasts 0 s and shows its end state at once; [`reduced`] tells a loop to show a still busy form; a blink
//! stays on.
//!
//! Slow motion: [`set_slow`] multiplies every duration for tuning (the Debug window's [`slow_switch`]).
//!
//! The helpers ask for a repaint only while something moves. Time comes from egui's input, never the OS
//! clock, so this runs in the browser and in kittest's stepped time alike.

use crate::UiExt;
use egui::{Context, Id, Pos2, Rect, Response, Ui, Vec2, emath::easing};
use std::time::Duration;

/// The slow-down the Debug window's switch sets.
pub const SLOW_FACTOR: f32 = 4.0;

/// The most time one frame moves a [`Glide`], seconds: a longer frame (a page built on a click) moves it as
/// far as this, so the glide never skips most of its way in one frame.
pub const GLIDE_STEP_MAX_SECS: f32 = 1.0 / 30.0;

/// An easing curve: maps the linear progress 0..=1 to the shown progress, 0 → 0 and 1 → 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    /// Constant speed.
    Linear,
    /// Fast start, soft landing: the default for every transition.
    #[default]
    CubicOut,
    /// Overshoots a little and settles back: emphasis only (a bounce on checking).
    BackOut,
}

impl Easing {
    /// The curve as egui's animation helpers take it.
    pub fn function(self) -> fn(f32) -> f32 {
        match self {
            Self::Linear => easing::linear,
            Self::CubicOut => easing::cubic_out,
            Self::BackOut => easing::back_out,
        }
    }

    /// The curve's name as the gallery and tooltips show it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::CubicOut => "out-cubic",
            Self::BackOut => "out-back",
        }
    }

    /// The shown progress for the linear progress `t`, which is taken as 0..=1.
    pub fn apply(self, t: f32) -> f32 {
        (self.function())(t.clamp(0.0, 1.0))
    }
}

/// How long things take to move, and how they ease (THM-23).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Hover and focus feedback: fills, rings, fades.
    pub hover_secs: f32,
    /// A two-state control changing: switch knob, check mark, chip.
    pub toggle_secs: f32,
    /// Something moving in a panel: folding, a panel sliding in.
    pub panel_secs: f32,
    /// A marker running to a new place: a selection plate, a segmented pill, a light after the pointer
    /// ([`Glide`]'s default).
    pub glide_secs: f32,
    /// One period of a loop that runs while busy: spinner, running bar, skeleton sweep.
    pub loop_secs: f32,
    /// Half a blink: a thing that needs attention shows this long, then hides this long ([`blink`]).
    pub blink_secs: f32,
    /// How long a thing blinks after it arrives before it stays on ([`blink_after`]).
    pub blink_for_secs: f32,
    /// The curve every transition follows.
    pub easing: Easing,
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

impl Motion {
    /// The brand set: hover 0.12 s, toggle 0.14 s, panel 0.18 s, glide 0.12 s, loop 1.6 s, blink 0.6 s for
    /// 8 s, out-cubic.
    pub const fn new() -> Self {
        Self {
            hover_secs: 0.12,
            toggle_secs: 0.14,
            panel_secs: 0.18,
            glide_secs: 0.12,
            loop_secs: 1.6,
            blink_secs: 0.6,
            blink_for_secs: 8.0,
            easing: Easing::CubicOut,
        }
    }

    /// Every duration, the loop's and the blink's included, multiplied by `factor` (4: the Debug window's slow
    /// motion).
    ///
    /// # Panics
    ///
    /// When `factor` is not a finite number above 0.
    #[must_use]
    pub fn slow(self, factor: f32) -> Self {
        assert!(factor.is_finite(), "slow-motion factor must be finite");
        assert!(factor > 0.0, "slow-motion factor must be above 0");
        Self {
            hover_secs: self.hover_secs * factor,
            toggle_secs: self.toggle_secs * factor,
            panel_secs: self.panel_secs * factor,
            glide_secs: self.glide_secs * factor,
            loop_secs: self.loop_secs * factor,
            blink_secs: self.blink_secs * factor,
            blink_for_secs: self.blink_for_secs * factor,
            easing: self.easing,
        }
    }

    /// No transitions: hover, toggle, panel and glide take 0 s. The loop and the blink keep their periods, so a
    /// phase computed from them stays defined; a loop checks [`reduced`] to show its still form, a blink stays on.
    #[must_use]
    pub const fn still(self) -> Self {
        Self {
            hover_secs: 0.0,
            toggle_secs: 0.0,
            panel_secs: 0.0,
            glide_secs: 0.0,
            loop_secs: self.loop_secs,
            blink_secs: self.blink_secs,
            blink_for_secs: self.blink_for_secs,
            easing: self.easing,
        }
    }

    /// The motion in effect for `ui`: its theme's tokens, slowed by [`slow_factor`], [`Motion::still`] under
    /// reduced motion.
    pub fn of_ui(ui: &Ui) -> Self {
        let m = crate::Tokens::of_ui(ui).motion.slow(slow_factor(ui.ctx()));
        if reduced(ui) { m.still() } else { m }
    }

    /// [`Motion::of_ui`] for code without a `Ui`: the tokens of `ctx`'s theme, its global style's reduced
    /// motion.
    pub fn of_ctx(ctx: &Context) -> Self {
        let m = crate::Tokens::of(ctx, ctx.theme())
            .motion
            .slow(slow_factor(ctx));
        if reduced_in(ctx) { m.still() } else { m }
    }

    /// How far a transition of `secs` is, eased, `elapsed` seconds after it started: 0 at the start, 1 from
    /// `secs` on (and at once when `secs` is 0). `secs` is the time as it plays ([`duration`]).
    pub fn progress(self, elapsed: f32, secs: f32) -> f32 {
        if secs <= 0.0 {
            return 1.0;
        }
        self.easing.apply(elapsed / secs)
    }
}

/// Reduced motion is on: `Style::animation_time` is 0.
pub fn reduced(ui: &Ui) -> bool {
    ui.style().animation_time <= 0.0
}

/// [`reduced`] for code without a `Ui`: `ctx`'s global style.
pub fn reduced_in(ctx: &Context) -> bool {
    ctx.global_style().animation_time <= 0.0
}

/// `secs` as it plays in `ui`: slowed by [`slow_factor`], 0 under reduced motion.
pub fn duration(ui: &Ui, secs: f32) -> f32 {
    if reduced(ui) {
        0.0
    } else {
        secs * slow_factor(ui.ctx())
    }
}

/// [`duration`] for code without a `Ui`: `ctx`'s global style.
pub fn duration_in(ctx: &Context, secs: f32) -> f32 {
    if reduced_in(ctx) {
        0.0
    } else {
        secs * slow_factor(ctx)
    }
}

fn slow_id() -> Id {
    Id::new("ve_theme::motion::slow")
}

/// The slow-down in effect: 1 unless [`set_slow`] set another.
pub fn slow_factor(ctx: &Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(slow_id())).unwrap_or(1.0)
}

/// Multiply every duration of the motion helpers by `factor` (1: normal speed). Kept for the session only.
///
/// # Panics
///
/// When `factor` is not a finite number above 0.
pub fn set_slow(ctx: &Context, factor: f32) {
    assert!(factor.is_finite(), "slow-motion factor must be finite");
    assert!(factor > 0.0, "slow-motion factor must be above 0");
    ctx.data_mut(|d| d.insert_temp(slow_id(), factor));
}

/// A check box that turns slow motion (×[`SLOW_FACTOR`]) on and off: the shell's Debug window has it.
pub fn slow_switch(ui: &mut Ui) -> Response {
    let ctx = ui.ctx().clone();
    let mut on = slow_factor(&ctx) > 1.0;
    let r = ui
        .check(&mut on, format!("Slow motion ×{SLOW_FACTOR}"))
        .on_hover_text(format!(
            "Every animation of the theme's motion helpers takes {SLOW_FACTOR} times as long, to watch and tune it"
        ));
    if r.changed() {
        set_slow(&ctx, if on { SLOW_FACTOR } else { 1.0 });
    }
    r
}

/// 0 → 1 while `on` turns true, back to 0 when it turns false, over the hover time with the easing. The first
/// call shows the end state.
pub fn fade(ui: &Ui, id: Id, on: bool) -> f32 {
    let m = Motion::of_ui(ui);
    ui.ctx()
        .animate_bool_with_time_and_easing(id, on, m.hover_secs, m.easing.function())
}

/// [`fade`] over the toggle time: a two-state control changing.
pub fn toggle(ui: &Ui, id: Id, on: bool) -> f32 {
    let m = Motion::of_ui(ui);
    ui.ctx()
        .animate_bool_with_time_and_easing(id, on, m.toggle_secs, m.easing.function())
}

/// [`fade`] over the panel time: folding, a panel or sheet coming in.
pub fn slide(ui: &Ui, id: Id, on: bool) -> f32 {
    let m = Motion::of_ui(ui);
    ui.ctx()
        .animate_bool_with_time_and_easing(id, on, m.panel_secs, m.easing.function())
}

/// Whether a thing that needs attention shows now: on for [`Motion::blink_secs`], off as long, again, for as long
/// as it is called. Every blink on screen keeps the same phase. It stays on under reduced motion.
///
/// It asks for a repaint at its next flip, never every frame.
///
/// ```ignore
/// let edge = if motion::blink(ui) { t.colors.warn } else { t.colors.line };
/// ```
pub fn blink(ui: &Ui) -> bool {
    run_blink(ui.ctx(), Motion::of_ui(ui), reduced(ui), None)
}

/// [`blink`] for code without a `Ui`: `ctx`'s global style.
pub fn blink_in(ctx: &Context) -> bool {
    run_blink(ctx, Motion::of_ctx(ctx), reduced_in(ctx), None)
}

/// Whether a thing that arrived at `since` shows now: it blinks as [`blink`] for [`Motion::blink_for_secs`]
/// after `since`, then stays on. `since` is egui's input time, seconds (`ui.input(|i| i.time)` when it arrived).
/// It stays on under reduced motion, and until `since` when that is still to come.
///
/// It asks for a repaint at its next flip while it blinks, never every frame.
///
/// ```ignore
/// let shown = if motion::blink_after(ui, arrived) { count } else { 0 };
/// ```
pub fn blink_after(ui: &Ui, since: f64) -> bool {
    run_blink(ui.ctx(), Motion::of_ui(ui), reduced(ui), Some(since))
}

/// [`blink_after`] for code without a `Ui`: `ctx`'s global style.
pub fn blink_after_in(ctx: &Context, since: f64) -> bool {
    run_blink(ctx, Motion::of_ctx(ctx), reduced_in(ctx), Some(since))
}

fn run_blink(ctx: &Context, m: Motion, reduced: bool, since: Option<f64>) -> bool {
    if reduced {
        return true;
    }
    let now = ctx.input(|i| i.time);
    let half = f64::from(m.blink_secs);
    let phase = match since {
        None => blink_phase(now, half, None),
        Some(since) => blink_phase(now - since, half, Some(f64::from(m.blink_for_secs))),
    };
    // A flip too far for a `Duration` (a `since` ages away) needs no repaint.
    if let Some(next) = phase
        .next_secs
        .and_then(|s| Duration::try_from_secs_f64(s).ok())
    {
        ctx.request_repaint_after(next);
    }
    phase.on
}

/// Where a blink is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BlinkPhase {
    /// It shows now.
    on: bool,
    /// Seconds until it next changes; `None` when it stays as it is.
    next_secs: Option<f64>,
}

/// The phase of a blink of `half` seconds on and `half` off, `elapsed` seconds after its start. It blinks for
/// `run` seconds and then stays on; for ever when `run` is `None`. Before its start (`elapsed` below 0) it is on
/// until the start. With `half` not above 0, or `elapsed` not a finite number, it does not blink.
fn blink_phase(elapsed: f64, half: f64, run: Option<f64>) -> BlinkPhase {
    let steady = BlinkPhase {
        on: true,
        next_secs: None,
    };
    if half.is_nan() || half <= 0.0 || !elapsed.is_finite() {
        return steady;
    }
    if elapsed < 0.0 {
        return BlinkPhase {
            on: true,
            next_secs: Some(-elapsed),
        };
    }
    let left = match run {
        Some(run) if elapsed >= run => return steady,
        Some(run) => run - elapsed,
        None => f64::INFINITY,
    };
    let into = elapsed.rem_euclid(2.0 * half);
    let on = into < half;
    let flip = if on { half - into } else { 2.0 * half - into };
    BlinkPhase {
        on,
        next_secs: Some(flip.min(left)),
    }
}

/// Where a glide is, kept in egui memory by its id.
#[derive(Clone, Copy, Debug)]
struct GlideState {
    from: [f32; 4],
    to: [f32; 4],
    /// Time run since the target changed, seconds: the sum of each frame's capped step.
    elapsed: f32,
    /// The pass it was last drawn in.
    pass: u64,
}

impl GlideState {
    /// Resting at `target`, drawn in `pass`.
    fn settled(target: [f32; 4], pass: u64) -> Self {
        Self {
            from: target,
            to: target,
            elapsed: 0.0,
            pass,
        }
    }

    /// Linear progress for a glide of `secs`.
    fn progress(&self, secs: f32) -> f32 {
        if secs <= 0.0 {
            return 1.0;
        }
        (self.elapsed / secs).clamp(0.0, 1.0)
    }

    fn at(&self, secs: f32, easing: Easing) -> [f32; 4] {
        let t = easing.apply(self.progress(secs));
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * t)
    }

    fn is_moving(&self) -> bool {
        self.from != self.to
    }
}

/// A value, point or rectangle that runs from where it is to a new target (THM-23).
///
/// The first call shows the target. When the target changes, the glide starts from where it was drawn the
/// frame before and moves on that same frame, so a change mid-way never jumps and a pick never waits a frame.
/// Each frame moves it by the frame's time, at most [`GLIDE_STEP_MAX_SECS`]. A glide that was not drawn the
/// frame before shows its target, never a run from a stale place. Default time: the glide time
/// ([`Motion::glide_secs`]).
///
/// A glide inside a control that can scroll runs [`Glide::within`] the control, so scrolling carries it.
///
/// ```ignore
/// let marker = Glide::new(id).within(strip.min).rect(ui, picked_cell_rect);
/// ui.painter().rect_filled(marker, 3.0, t.colors.selection);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    id: Id,
    secs: Option<f32>,
    jump: bool,
    origin: Vec2,
}

impl Glide {
    /// A glide kept under `id`; the same id must be used every frame.
    pub fn new(id: impl Into<Id>) -> Self {
        Self {
            id: id.into(),
            secs: None,
            jump: false,
            origin: Vec2::ZERO,
        }
    }

    /// Glide over `secs` instead of the glide time; slow motion and reduced motion still apply.
    #[must_use]
    pub fn secs(mut self, secs: f32) -> Self {
        self.secs = Some(secs);
        self
    }

    /// Jump to a new target instead of gliding when `jump` is true (a move too far, a place out of sight, a
    /// pick that follows the pointer).
    #[must_use]
    pub fn jump(mut self, jump: bool) -> Self {
        self.jump = jump;
        self
    }

    /// Glide points and rectangles relative to `origin`, the top left of the control they sit in: when the
    /// control moves (a scroll), the glide moves with it instead of staying where it was on the screen. A
    /// [`Glide::value`] is not moved; give it an offset from the control.
    #[must_use]
    pub fn within(mut self, origin: Pos2) -> Self {
        self.origin = origin.to_vec2();
        self
    }

    /// A glide of one number.
    pub fn value(self, ui: &Ui, target: f32) -> f32 {
        self.run(ui, [target, 0.0, 0.0, 0.0])[0]
    }

    /// A glide of a point.
    pub fn pos(self, ui: &Ui, target: Pos2) -> Pos2 {
        let t = target - self.origin;
        let [x, y, ..] = self.run(ui, [t.x, t.y, 0.0, 0.0]);
        Pos2::new(x, y) + self.origin
    }

    /// A glide of a rectangle: its corners move together, so it may move and resize at once.
    pub fn rect(self, ui: &Ui, target: Rect) -> Rect {
        let t = target.translate(-self.origin);
        let [x0, y0, x1, y1] = self.run(ui, [t.min.x, t.min.y, t.max.x, t.max.y]);
        Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)).translate(self.origin)
    }

    /// Still on its way to the target.
    pub fn is_moving(self, ui: &Ui) -> bool {
        ui.data(|d| d.get_temp::<GlideState>(self.id))
            .is_some_and(|s| s.is_moving())
    }

    fn effective_secs(self, ui: &Ui) -> f32 {
        match self.secs {
            Some(secs) => duration(ui, secs),
            None => Motion::of_ui(ui).glide_secs,
        }
    }

    fn run(self, ui: &Ui, target: [f32; 4]) -> [f32; 4] {
        let easing = Motion::of_ui(ui).easing;
        let secs = self.effective_secs(ui);
        let pass = ui.ctx().cumulative_pass_nr();
        let step = ui.input(|i| i.stable_dt).clamp(0.0, GLIDE_STEP_MAX_SECS);
        let mut state = match ui.data(|d| d.get_temp::<GlideState>(self.id)) {
            // Drawn the pass before, or already this pass (then it does not move again).
            Some(s) if s.pass + 1 >= pass => {
                let dt = if s.pass == pass { 0.0 } else { step };
                if s.to == target {
                    GlideState {
                        elapsed: s.elapsed + dt,
                        pass,
                        ..s
                    }
                } else if self.jump {
                    GlideState::settled(target, pass)
                } else {
                    GlideState {
                        from: s.at(secs, easing),
                        to: target,
                        elapsed: dt,
                        pass,
                    }
                }
            }
            _ => GlideState::settled(target, pass),
        };
        let shown = state.at(secs, easing);
        if state.progress(secs) >= 1.0 {
            state = GlideState::settled(state.to, pass);
        }
        ui.data_mut(|d| d.insert_temp(self.id, state));
        if state.is_moving() {
            ui.ctx().request_repaint();
        }
        shown
    }
}

/// The gallery's motion section: the tokens, [`fade`], [`toggle`], a [`Glide`] marker, a [`blink`] and a
/// [`blink_after`] to try them.
#[derive(Clone, Debug)]
pub struct MotionDemo {
    on: bool,
    picked: usize,
    /// When *Arrive* was last clicked, egui's input time.
    arrived: Option<f64>,
}

impl Default for MotionDemo {
    fn default() -> Self {
        Self {
            on: true,
            picked: 0,
            arrived: None,
        }
    }
}

/// The glide demo's cells.
const CELLS: [&str; 4] = ["CAN", "USB", "Analog", "Logic"];

impl MotionDemo {
    /// The section's body.
    pub fn ui(&mut self, ui: &mut Ui) {
        use egui::{Align2, Sense, Stroke, StrokeKind, WidgetInfo, WidgetType, vec2};
        let t = crate::Tokens::of_ui(ui);
        let base = t.motion;
        let m = Motion::of_ui(ui);
        let c = &t.colors;
        let state = if reduced(ui) {
            "reduced motion".to_owned()
        } else if slow_factor(ui.ctx()) > 1.0 {
            format!("slowed ×{}", slow_factor(ui.ctx()))
        } else {
            String::new()
        };
        ui.colored_label(
            c.text_muted,
            format!(
                "hover {} s · toggle {} s · panel {} s · loop {} s · blink {} s for {} s · {}",
                base.hover_secs,
                base.toggle_secs,
                base.panel_secs,
                base.loop_secs,
                base.blink_secs,
                base.blink_for_secs,
                base.easing.name()
            ),
        );
        let row = t.chrome.text_field;
        ui.horizontal(|ui| {
            ui.switch(&mut self.on, "Animate")
                .on_hover_text("Turns the fade swatch and the toggle knob beside it on and off");
            let on = self.on;
            let flips = |r: Response, name: &str| {
                r.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, name));
                r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
            };
            // fade: a swatch whose fill follows the hover time.
            let f = fade(ui, ui.id().with("motion-fade"), self.on);
            let (rect, r) = ui.allocate_exact_size(vec2(row, row), Sense::click());
            let fill = c.surface_raised.lerp_to_gamma(c.primary, f);
            let edge = |r: &Response| if r.hovered() { c.focus } else { c.line_strong };
            ui.painter().rect(
                rect,
                t.radius.m,
                fill,
                Stroke::new(t.stroke.thin, edge(&r)),
                StrokeKind::Inside,
            );
            let r = r.on_hover_text(format!(
                "fade: {} s, {}; click to flip Animate",
                m.hover_secs,
                m.easing.name()
            ));
            let mut flip = flips(r, "Fade swatch");
            // toggle: a knob crossing a 28 x 16 pt track over the toggle time.
            let k = toggle(ui, ui.id().with("motion-toggle"), self.on);
            let (rect, r) = ui.allocate_exact_size(vec2(28.0, 16.0), Sense::click());
            let p = ui.painter();
            p.rect(
                rect,
                rect.height() / 2.0,
                c.surface_raised.lerp_to_gamma(c.primary, k),
                Stroke::new(t.stroke.thin, edge(&r)),
                StrokeKind::Inside,
            );
            let knob = 12.0;
            let x = rect.left() + 2.0 + knob / 2.0 + (rect.width() - 4.0 - knob) * k;
            p.circle_filled(
                egui::pos2(x, rect.center().y),
                knob / 2.0,
                c.text_muted.lerp_to_gamma(c.text, k),
            );
            let r = r.on_hover_text(format!(
                "toggle: {} s, {}; click to flip Animate",
                m.toggle_secs,
                m.easing.name()
            ));
            flip |= flips(r, "Toggle knob");
            if flip {
                self.on = !self.on;
            }
            ui.add_space(t.space.m);
            slow_switch(ui);
            if !state.is_empty() {
                ui.colored_label(c.text_muted, state).on_hover_text(
                    "Reduced motion: animation time 0, end states at once; slowed: the slow-motion switch is on",
                );
            }
        });
        // Glide: a plate that slides to the picked cell over the glide time, within the strip so a scroll
        // carries it.
        let cell = vec2(56.0, row);
        let (strip, _) =
            ui.allocate_exact_size(vec2(cell.x * CELLS.len() as f32, row), Sense::hover());
        let rect_of =
            |i: usize| Rect::from_min_size(strip.min + vec2(cell.x * i as f32, 0.0), cell);
        let marker = Glide::new(ui.id().with("motion-glide"))
            .within(strip.min)
            .rect(ui, rect_of(self.picked));
        let p = ui.painter();
        p.rect_stroke(
            strip,
            t.radius.m,
            Stroke::new(t.stroke.thin, c.line),
            StrokeKind::Inside,
        );
        p.rect_filled(marker.shrink(t.space.xs), t.radius.s, c.selection);
        for (i, name) in CELLS.into_iter().enumerate() {
            let rect = rect_of(i);
            let r = ui.interact(rect, ui.id().with(("motion-cell", i)), Sense::click());
            let picked = self.picked == i;
            r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, picked, name));
            let ink = if picked || r.hovered() {
                c.text
            } else {
                c.text_muted
            };
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                name,
                egui::TextStyle::Button.resolve(ui.style()),
                ink,
            );
            if r.on_hover_text(format!(
                "Glide: the plate slides here over {} s",
                m.glide_secs
            ))
            .clicked()
            {
                self.picked = i;
            }
        }
        self.blink_ui(ui);
    }

    /// A badge that blinks while it needs attention, and one that blinks for a while after *Arrive*.
    fn blink_ui(&mut self, ui: &mut Ui) {
        use crate::Tone;
        let m = Motion::of_ui(ui);
        ui.horizontal(|ui| {
            let tone = |on: bool| if on { Tone::Warn } else { Tone::Neutral };
            ui.badge(
                "waiting",
                tone(blink(ui)),
                format!(
                    "blink: {} s on, {} s off, as long as something waits; steady under reduced motion",
                    m.blink_secs, m.blink_secs
                ),
            );
            if ui
                .button("Arrive")
                .on_hover_text("Something arrives: the badge beside it blinks for a while, then stays")
                .clicked()
            {
                self.arrived = Some(ui.input(|i| i.time));
            }
            let lit = self.arrived.is_some_and(|since| blink_after(ui, since));
            let tip = match self.arrived {
                None => "Nothing arrived yet: click Arrive".to_owned(),
                Some(_) => format!(
                    "blink after: it blinks for {} s after Arrive, then stays on",
                    m.blink_for_secs
                ),
            };
            ui.badge("arrived", tone(lit), tip);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame at `time` seconds; `f` gets the central panel's `Ui`.
    fn frame<R>(ctx: &Context, time: f64, mut f: impl FnMut(&mut Ui) -> R) -> R {
        let input = egui::RawInput {
            time: Some(time),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        let mut out = None;
        let mut output = ctx.run_ui(input, |ui| out = Some(f(ui)));
        output.textures_delta.clear();
        out.expect("the frame ran")
    }

    /// [`frame`], with the delay of the repaint it asked for: `Duration::MAX` when none.
    fn frame_and_repaint<R>(
        ctx: &Context,
        time: f64,
        mut f: impl FnMut(&mut Ui) -> R,
    ) -> (R, Duration) {
        let input = egui::RawInput {
            time: Some(time),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        let mut out = None;
        let mut output = ctx.run_ui(input, |ui| out = Some(f(ui)));
        output.textures_delta.clear();
        let delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |v| v.repaint_delay);
        (out.expect("the frame ran"), delay)
    }

    fn phase(on: bool, next_secs: Option<f64>) -> BlinkPhase {
        BlinkPhase { on, next_secs }
    }

    fn assert_phase(got: BlinkPhase, on: bool, next_secs: Option<f64>, what: &str) {
        assert_eq!(got.on, on, "{what}: on");
        match (got.next_secs, next_secs) {
            (Some(g), Some(w)) => assert!((g - w).abs() < 1e-9, "{what}: next {g} not {w}"),
            (g, w) => assert_eq!(g, w, "{what}: next"),
        }
    }

    #[test]
    fn a_steady_blink_flips_each_half_and_names_the_next_flip() {
        let half = 0.6;
        assert_phase(blink_phase(0.0, half, None), true, Some(0.6), "start");
        assert_phase(
            blink_phase(0.25, half, None),
            true,
            Some(0.35),
            "first half",
        );
        assert_phase(
            blink_phase(0.6, half, None),
            false,
            Some(0.6),
            "second half",
        );
        assert_phase(
            blink_phase(1.0, half, None),
            false,
            Some(0.2),
            "late second half",
        );
        assert_phase(blink_phase(1.2, half, None), true, Some(0.6), "a period on");
        assert_phase(
            blink_phase(600.3, half, None),
            true,
            Some(0.3),
            "much later",
        );
    }

    #[test]
    fn a_blink_after_arrival_stops_on_after_its_run() {
        let (half, run) = (0.6, Some(8.0));
        assert_phase(blink_phase(0.0, half, run), true, Some(0.6), "arrived");
        assert_phase(blink_phase(0.7, half, run), false, Some(0.5), "off");
        // 7.9 s is 0.7 s into the seventh period: off, and the run ends before the flip.
        assert_phase(
            blink_phase(7.9, half, run),
            false,
            Some(0.1),
            "the end comes first",
        );
        assert_eq!(
            blink_phase(8.0, half, run),
            phase(true, None),
            "on after the run"
        );
        assert_eq!(
            blink_phase(60.0, half, run),
            phase(true, None),
            "and stays on"
        );
    }

    #[test]
    fn a_blink_before_its_start_or_without_a_half_stays_on() {
        assert_phase(blink_phase(-2.0, 0.6, Some(8.0)), true, Some(2.0), "before");
        assert_eq!(blink_phase(1.0, 0.0, None), phase(true, None), "half 0");
        assert_eq!(
            blink_phase(1.0, f64::NAN, None),
            phase(true, None),
            "half NaN"
        );
        assert_eq!(
            blink_phase(f64::NAN, 0.6, None),
            phase(true, None),
            "elapsed NaN"
        );
        assert_eq!(
            blink_phase(f64::NEG_INFINITY, 0.6, Some(8.0)),
            phase(true, None),
            "since at infinity"
        );
    }

    #[test]
    fn blink_asks_for_a_repaint_at_the_flip_and_stays_on_when_reduced() {
        let ctx = Context::default();
        // egui repaints at once after its first frames (fonts); the blink's own delay shows after them.
        for i in 0..3 {
            frame(&ctx, f64::from(i) * 0.01, |_| ());
        }
        let (on, delay) = frame_and_repaint(&ctx, 0.25, |ui| blink(ui));
        assert!(on, "on in the first half");
        // egui starts the repaint one predicted frame (1/60 s) early, so it lands on the flip.
        let early = 0.35 - 1.0 / 60.0;
        assert!(
            (delay.as_secs_f64() - early).abs() < 1e-3,
            "repaint at the flip, not every frame: {delay:?}"
        );
        let (on, _) = frame_and_repaint(&ctx, 0.7, |ui| blink(ui));
        assert!(!on, "off in the second half");

        set_slow(&ctx, SLOW_FACTOR);
        assert!(
            frame(&ctx, 0.7, |ui| blink(ui)),
            "slowed ×4: a half is 2.4 s"
        );
        set_slow(&ctx, 1.0);

        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let (on, delay) = frame_and_repaint(&ctx, 0.7, |ui| blink(ui));
        assert!(on, "reduced motion: steady on");
        assert_eq!(delay, Duration::MAX, "and no repaint");
        assert!(blink_in(&ctx), "the same without a Ui");
    }

    #[test]
    fn blink_after_blinks_for_its_run_then_stops_asking_for_repaints() {
        let ctx = Context::default();
        let since = 10.0;
        assert!(
            frame(&ctx, 10.1, |ui| blink_after(ui, since)),
            "on as it arrives"
        );
        assert!(
            !frame(&ctx, 10.7, |ui| blink_after(ui, since)),
            "off after half a blink"
        );
        assert!(!blink_after_in(&ctx, since), "the same without a Ui");
        let (on, delay) = frame_and_repaint(&ctx, 18.5, |ui| blink_after(ui, since));
        assert!(on, "on after 8 s");
        assert_eq!(delay, Duration::MAX, "no repaint once it stays");
    }

    #[test]
    fn brand_set_and_slow() {
        let m = Motion::new();
        assert_eq!(crate::Tokens::dark().motion, m);
        assert_eq!(crate::Tokens::light().motion, m);
        assert_eq!(
            (
                m.hover_secs,
                m.toggle_secs,
                m.panel_secs,
                m.glide_secs,
                m.loop_secs
            ),
            (0.12, 0.14, 0.18, 0.12, 1.6)
        );
        let s = m.slow(4.0);
        assert!((s.panel_secs - 0.72).abs() < 1e-6);
        assert!((s.glide_secs - 0.48).abs() < 1e-6);
        assert!((s.loop_secs - 6.4).abs() < 1e-6);
        assert_eq!((m.blink_secs, m.blink_for_secs), (0.6, 8.0));
        assert!((s.blink_secs - 2.4).abs() < 1e-6);
        assert!((s.blink_for_secs - 32.0).abs() < 1e-6);
        let still = m.still();
        assert_eq!(
            (
                still.hover_secs,
                still.toggle_secs,
                still.panel_secs,
                still.glide_secs
            ),
            (0.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(still.loop_secs, 1.6);
        assert_eq!((still.blink_secs, still.blink_for_secs), (0.6, 8.0));
    }

    #[test]
    fn easings_start_at_0_and_end_at_1() {
        for e in [Easing::Linear, Easing::CubicOut, Easing::BackOut] {
            assert!(e.apply(0.0).abs() < 1e-6, "{e:?} at 0");
            assert!((e.apply(1.0) - 1.0).abs() < 1e-6, "{e:?} at 1");
        }
        assert!(Easing::CubicOut.apply(0.5) > 0.5, "out-cubic runs ahead");
        assert!(Easing::BackOut.apply(0.8) > 1.0, "out-back overshoots");
    }

    #[test]
    fn effective_motion_follows_slow_and_reduced() {
        let ctx = Context::default();
        let m = frame(&ctx, 0.0, |ui| Motion::of_ui(ui));
        assert_eq!(m, Motion::new());
        set_slow(&ctx, SLOW_FACTOR);
        let (m, d) = frame(&ctx, 0.0, |ui| (Motion::of_ui(ui), duration(ui, 0.5)));
        assert!((m.toggle_secs - 0.56).abs() < 1e-6);
        assert!((d - 2.0).abs() < 1e-6);
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let (m, d, r) = frame(&ctx, 0.0, |ui| {
            (Motion::of_ui(ui), duration(ui, 0.5), reduced(ui))
        });
        assert_eq!(m.panel_secs, 0.0);
        assert_eq!(d, 0.0);
        assert!(r);
    }

    #[test]
    fn toggle_runs_over_its_time_and_reduced_motion_jumps() {
        let ctx = Context::default();
        let id = Id::new("t");
        assert_eq!(frame(&ctx, 0.0, |ui| toggle(ui, id, false)), 0.0);
        let mid = frame(&ctx, 1.0 / 60.0, |ui| toggle(ui, id, true));
        assert!(mid > 0.0 && mid < 1.0, "mid-way: {mid}");
        assert!(ctx.has_requested_repaint(), "repaints while it moves");
        let mut v = mid;
        for i in 2..30 {
            v = frame(&ctx, f64::from(i) / 60.0, |ui| toggle(ui, id, true));
        }
        assert_eq!(v, 1.0);

        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let v = frame(&ctx, 1.0, |ui| fade(ui, id, false));
        assert_eq!(v, 0.0, "reduced motion: the end state at once");
    }

    #[test]
    fn glide_starts_at_its_target_and_runs_to_a_new_one() {
        let ctx = Context::default();
        let g = Glide::new("g");
        let dt = 1.0 / 60.0;
        assert_eq!(frame(&ctx, 0.0, |ui| g.value(ui, 10.0)), 10.0);
        let mut v = frame(&ctx, dt, |ui| g.value(ui, 20.0));
        let mut moving = false;
        for i in 2..=4 {
            (v, moving) = frame(&ctx, f64::from(i) * dt, |ui| {
                (g.value(ui, 20.0), g.is_moving(ui))
            });
        }
        // 4 frames of the 0.12 s glide: half its time, out-cubic past half-way.
        assert!(
            v > 15.0 && v < 20.0,
            "out-cubic past half-way at half time: {v}"
        );
        assert!(moving, "moving while on its way");
        assert!(ctx.has_requested_repaint(), "repaints while it moves");
        // A new target mid-way starts from where the glide was drawn.
        let back = frame(&ctx, 5.0 * dt, |ui| g.value(ui, 0.0));
        // One frame of out-cubic moves at most 1 - (1 - 1/7.2)³ ≈ 36 % of the way.
        assert!(
            back < v && back > v * 0.6,
            "one step from where it was on a change mid-way: {v} then {back}"
        );
        let mut end = back;
        for i in 6..=12 {
            end = frame(&ctx, f64::from(i) * dt, |ui| g.value(ui, 0.0));
        }
        assert_eq!(end, 0.0, "arrives after the glide time");
        assert!(!frame(&ctx, 13.0 * dt, |ui| g.is_moving(ui)), "at rest");
    }

    /// The frame after the target changes already moves, by one frame's step, from where the glide was drawn.
    #[test]
    fn glide_moves_on_the_first_frame_from_where_it_was_drawn() {
        let ctx = Context::default();
        let g = Glide::new("first");
        assert_eq!(frame(&ctx, 0.0, |ui| g.value(ui, 10.0)), 10.0);
        let first = frame(&ctx, 1.0 / 60.0, |ui| g.value(ui, 20.0));
        assert!(
            first > 10.0 && first < 15.0,
            "one step from where it was, not at the target: {first}"
        );
    }

    /// A frame that took long (a page built on a click) moves the glide one capped step, so it never skips.
    #[test]
    fn a_slow_frame_moves_the_glide_one_capped_step() {
        let ctx = Context::default();
        let g = Glide::new("slow");
        frame(&ctx, 0.0, |ui| g.value(ui, 0.0));
        let first = frame(&ctx, 1.0 / 60.0, |ui| g.value(ui, 100.0));
        let after_slow = frame(&ctx, 1.0 / 60.0 + 0.5, |ui| g.value(ui, 100.0));
        assert!(
            after_slow < 90.0,
            "a 0.5 s frame moves one step, not to the end: {first} then {after_slow}"
        );
        assert!(after_slow > first, "it still moves");
    }

    /// A glide that was not drawn the frame before shows its new target, never a run from a stale place.
    #[test]
    fn a_glide_not_drawn_last_frame_shows_its_target() {
        let ctx = Context::default();
        let g = Glide::new("stale");
        frame(&ctx, 0.0, |ui| g.value(ui, 10.0));
        frame(&ctx, 1.0 / 60.0, |_| ());
        assert_eq!(frame(&ctx, 2.0 / 60.0, |ui| g.value(ui, 20.0)), 20.0);
    }

    /// A glide within a control moves with it: a scroll of the control mid-glide moves the result by as much.
    #[test]
    fn a_glide_within_an_origin_moves_with_it() {
        let ctx = Context::default();
        let g = Glide::new("within");
        let cell = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(56.0, 24.0));
        let next = cell.translate(egui::vec2(56.0, 0.0));
        let at = |o: Pos2, r: Rect| r.translate(o.to_vec2());
        let o = Pos2::new(10.0, 100.0);
        frame(&ctx, 0.0, |ui| g.within(o).rect(ui, at(o, cell)));
        let a = frame(&ctx, 1.0 / 60.0, |ui| g.within(o).rect(ui, at(o, next)));
        let scrolled = Pos2::new(10.0, 40.0);
        let b = frame(&ctx, 1.0 / 60.0, |ui| {
            g.within(scrolled).rect(ui, at(scrolled, next))
        });
        assert!(
            (b.min.y - 40.0).abs() < 1e-3,
            "the plate stays on the control: {b:?}"
        );
        assert!(
            (b.min.x - a.min.x).abs() < 1e-3,
            "and where it was across it"
        );
    }

    #[test]
    fn glide_jumps_when_asked_slowed_or_reduced() {
        let ctx = Context::default();
        let p = Glide::new("p");
        let a = Pos2::new(0.0, 0.0);
        let b = Pos2::new(40.0, 8.0);
        frame(&ctx, 0.0, |ui| p.pos(ui, a));
        assert_eq!(frame(&ctx, 0.0, |ui| p.jump(true).pos(ui, b)), b);

        set_slow(&ctx, SLOW_FACTOR);
        let r = Glide::new("r");
        let ra = Rect::from_min_size(Pos2::ZERO, egui::vec2(56.0, 24.0));
        let rb = ra.translate(egui::vec2(56.0, 0.0));
        frame(&ctx, 0.0, |ui| r.rect(ui, ra));
        let mut slowed = ra;
        // 12 frames of 1/60 s: past the 0.12 s glide time, within its 0.48 s slowed by 4.
        for i in 1..=12 {
            slowed = frame(&ctx, f64::from(i) / 60.0, |ui| r.rect(ui, rb));
        }
        assert!(slowed.min.x < rb.min.x, "×4: still on its way after 0.2 s");
        assert!(
            (slowed.width() - 56.0).abs() < 1e-3,
            "a move keeps the size"
        );

        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        assert_eq!(
            frame(&ctx, 13.0 / 60.0, |ui| r.rect(ui, ra)),
            ra,
            "reduced motion jumps"
        );
    }
}
