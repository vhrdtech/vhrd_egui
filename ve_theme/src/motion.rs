//! Motion tokens and the animation helpers every animated piece shares (THM-23).
//!
//! [`Motion`] holds the durations and the easing ([`Tokens::motion`](crate::Tokens)); the helpers read the
//! effective values for a `Ui` through [`Motion::of_ui`]:
//!
//! - [`fade`]: 0 → 1 over the hover time, for hover and focus feedback.
//! - [`toggle`]: 0 → 1 over the toggle time, for switches, check marks and chips.
//! - [`Glide`]: a value, point or rectangle that runs from where it is to a new target over the panel time:
//!   a selection marker, a segmented pill, a tab underline.
//! - [`duration`]: any other duration with the same slow-down and reduced motion.
//!
//! Reduced motion: egui has no flag of its own, so `Style::animation_time` 0 means no motion. Every transition
//! then lasts 0 s and shows its end state at once; [`reduced`] tells a loop to show a still busy form.
//!
//! Slow motion: [`set_slow`] multiplies every duration for tuning (the Debug window's [`slow_switch`]).
//!
//! The helpers ask for a repaint only while something moves. Time comes from egui's input, never the OS
//! clock, so this runs in the browser and in kittest's stepped time alike.

use egui::{Context, Id, Pos2, Rect, Response, Ui, emath::easing};

/// The slow-down the Debug window's switch sets.
pub const SLOW_FACTOR: f32 = 4.0;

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
    /// Something moving in a panel: a selection marker, a pill, folding.
    pub panel_secs: f32,
    /// One period of a loop that runs while busy: spinner, running bar, skeleton sweep.
    pub loop_secs: f32,
    /// The curve every transition follows.
    pub easing: Easing,
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

impl Motion {
    /// The brand set: hover 0.12 s, toggle 0.14 s, panel 0.18 s, loop 1.6 s, out-cubic.
    pub const fn new() -> Self {
        Self {
            hover_secs: 0.12,
            toggle_secs: 0.14,
            panel_secs: 0.18,
            loop_secs: 1.6,
            easing: Easing::CubicOut,
        }
    }

    /// Every duration, the loop's included, multiplied by `factor` (4: the Debug window's slow motion).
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
            loop_secs: self.loop_secs * factor,
            easing: self.easing,
        }
    }

    /// No transitions: hover, toggle and panel take 0 s. The loop keeps its period, so a phase computed from it
    /// stays defined; a loop checks [`reduced`] to show its still form.
    #[must_use]
    pub const fn still(self) -> Self {
        Self {
            hover_secs: 0.0,
            toggle_secs: 0.0,
            panel_secs: 0.0,
            loop_secs: self.loop_secs,
            easing: self.easing,
        }
    }

    /// The motion in effect for `ui`: its theme's tokens, slowed by [`slow_factor`], [`Motion::still`] under
    /// reduced motion.
    pub fn of_ui(ui: &Ui) -> Self {
        let m = crate::Tokens::of_ui(ui).motion.slow(slow_factor(ui.ctx()));
        if reduced(ui) { m.still() } else { m }
    }
}

/// Reduced motion is on: `Style::animation_time` is 0.
pub fn reduced(ui: &Ui) -> bool {
    ui.style().animation_time <= 0.0
}

/// `secs` as it plays in `ui`: slowed by [`slow_factor`], 0 under reduced motion.
pub fn duration(ui: &Ui, secs: f32) -> f32 {
    if reduced(ui) {
        0.0
    } else {
        secs * slow_factor(ui.ctx())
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
        .checkbox(&mut on, format!("Slow motion ×{SLOW_FACTOR}"))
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

/// Where a glide is, kept in egui memory by its id.
#[derive(Clone, Copy, Debug)]
struct GlideState {
    from: [f32; 4],
    to: [f32; 4],
    start: f64,
}

impl GlideState {
    /// Linear progress at `now` for a glide of `secs`.
    fn progress(&self, now: f64, secs: f32) -> f32 {
        if secs <= 0.0 {
            return 1.0;
        }
        (((now - self.start) / f64::from(secs)) as f32).clamp(0.0, 1.0)
    }

    fn at(&self, now: f64, secs: f32, easing: Easing) -> [f32; 4] {
        let t = easing.apply(self.progress(now, secs));
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * t)
    }
}

/// A value, point or rectangle that runs from where it is to a new target (THM-23).
///
/// The first call shows the target. When the target changes, the glide starts from where it is shown now, so a
/// change mid-way never jumps. Default time: the panel time ([`Motion::panel_secs`]).
///
/// ```ignore
/// let marker = Glide::new(id).rect(ui, picked_row_rect);
/// ui.painter().rect_filled(marker, 3.0, t.colors.selection);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    id: Id,
    secs: Option<f32>,
    jump: bool,
}

impl Glide {
    /// A glide kept under `id`; the same id must be used every frame.
    pub fn new(id: impl Into<Id>) -> Self {
        Self {
            id: id.into(),
            secs: None,
            jump: false,
        }
    }

    /// Glide over `secs` instead of the panel time; slow motion and reduced motion still apply.
    #[must_use]
    pub fn secs(mut self, secs: f32) -> Self {
        self.secs = Some(secs);
        self
    }

    /// Jump to a new target instead of gliding when `jump` is true (a move too far, or to a place out of sight).
    #[must_use]
    pub fn jump(mut self, jump: bool) -> Self {
        self.jump = jump;
        self
    }

    /// A glide of one number.
    pub fn value(self, ui: &Ui, target: f32) -> f32 {
        self.run(ui, [target, 0.0, 0.0, 0.0])[0]
    }

    /// A glide of a point.
    pub fn pos(self, ui: &Ui, target: Pos2) -> Pos2 {
        let [x, y, ..] = self.run(ui, [target.x, target.y, 0.0, 0.0]);
        Pos2::new(x, y)
    }

    /// A glide of a rectangle: its corners move together, so it may move and resize at once.
    pub fn rect(self, ui: &Ui, target: Rect) -> Rect {
        let [x0, y0, x1, y1] =
            self.run(ui, [target.min.x, target.min.y, target.max.x, target.max.y]);
        Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
    }

    /// Still on its way to the target.
    pub fn is_moving(self, ui: &Ui) -> bool {
        let secs = self.effective_secs(ui);
        let now = ui.input(|i| i.time);
        ui.data(|d| d.get_temp::<GlideState>(self.id))
            .is_some_and(|s| s.from != s.to && s.progress(now, secs) < 1.0)
    }

    fn effective_secs(self, ui: &Ui) -> f32 {
        match self.secs {
            Some(secs) => duration(ui, secs),
            None => Motion::of_ui(ui).panel_secs,
        }
    }

    fn run(self, ui: &Ui, target: [f32; 4]) -> [f32; 4] {
        let m = Motion::of_ui(ui);
        let secs = self.effective_secs(ui);
        let now = ui.input(|i| i.time);
        let state = match ui.data(|d| d.get_temp::<GlideState>(self.id)) {
            Some(s) if s.to == target => s,
            Some(s) if !self.jump => GlideState {
                from: s.at(now, secs, m.easing),
                to: target,
                start: now,
            },
            _ => GlideState {
                from: target,
                to: target,
                start: now,
            },
        };
        ui.data_mut(|d| d.insert_temp(self.id, state));
        if state.from != state.to && state.progress(now, secs) < 1.0 {
            ui.ctx().request_repaint();
        }
        state.at(now, secs, m.easing)
    }
}

/// The gallery's motion section: the tokens, [`fade`], [`toggle`] and a [`Glide`] marker to try them.
#[derive(Clone, Debug)]
pub struct MotionDemo {
    on: bool,
    picked: usize,
}

impl Default for MotionDemo {
    fn default() -> Self {
        Self {
            on: true,
            picked: 0,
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
                "hover {} s · toggle {} s · panel {} s · loop {} s · {}",
                base.hover_secs,
                base.toggle_secs,
                base.panel_secs,
                base.loop_secs,
                base.easing.name()
            ),
        );
        let row = t.chrome.text_field;
        ui.horizontal(|ui| {
            ui.toggle_value(&mut self.on, "Animate")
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
        // Glide: a plate that slides to the picked cell over the panel time.
        let cell = vec2(56.0, row);
        let (strip, _) =
            ui.allocate_exact_size(vec2(cell.x * CELLS.len() as f32, row), Sense::hover());
        let rect_of =
            |i: usize| Rect::from_min_size(strip.min + vec2(cell.x * i as f32, 0.0), cell);
        let marker = Glide::new(ui.id().with("motion-glide")).rect(ui, rect_of(self.picked));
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
                m.panel_secs
            ))
            .clicked()
            {
                self.picked = i;
            }
        }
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

    #[test]
    fn brand_set_and_slow() {
        let m = Motion::new();
        assert_eq!(crate::Tokens::dark().motion, m);
        assert_eq!(crate::Tokens::light().motion, m);
        assert_eq!(
            (m.hover_secs, m.toggle_secs, m.panel_secs, m.loop_secs),
            (0.12, 0.14, 0.18, 1.6)
        );
        let s = m.slow(4.0);
        assert!((s.panel_secs - 0.72).abs() < 1e-6);
        assert!((s.loop_secs - 6.4).abs() < 1e-6);
        let still = m.still();
        assert_eq!(
            (still.hover_secs, still.toggle_secs, still.panel_secs),
            (0.0, 0.0, 0.0)
        );
        assert_eq!(still.loop_secs, 1.6);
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
        assert_eq!(frame(&ctx, 0.0, |ui| g.value(ui, 10.0)), 10.0);
        assert_eq!(
            frame(&ctx, 0.0, |ui| g.value(ui, 20.0)),
            10.0,
            "starts where it is"
        );
        let mid = frame(&ctx, 0.09, |ui| g.value(ui, 20.0));
        assert!(
            mid > 15.0 && mid < 20.0,
            "out-cubic past half-way at half time: {mid}"
        );
        assert!(frame(&ctx, 0.09, |ui| g.is_moving(ui)));
        // A new target mid-way starts from where the glide is shown.
        let back = frame(&ctx, 0.09, |ui| g.value(ui, 0.0));
        assert!((back - mid).abs() < 1e-4, "no jump on a change mid-way");
        assert_eq!(frame(&ctx, 0.09 + 0.18, |ui| g.value(ui, 0.0)), 0.0);
        assert!(!frame(&ctx, 0.3, |ui| g.is_moving(ui)));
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
        frame(&ctx, 0.0, |ui| r.rect(ui, rb));
        let slowed = frame(&ctx, 0.2, |ui| r.rect(ui, rb));
        assert!(slowed.min.x < rb.min.x, "×4: still on its way after 0.2 s");
        assert!(
            (slowed.width() - 56.0).abs() < 1e-3,
            "a move keeps the size"
        );

        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        assert_eq!(
            frame(&ctx, 0.2, |ui| r.rect(ui, ra)),
            ra,
            "reduced motion jumps"
        );
    }
}
