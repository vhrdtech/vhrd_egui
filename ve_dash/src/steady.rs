//! Steady widths: a piece of UI that remembers the widest it has been and
//! keeps that room, so live values changing width don't shove their
//! neighbours back and forth every frame. For text that is no number: a number is a [`crate::Reading`], whose digits
//! and unit have a column each.

use egui::{AsIdSalt, Id, InnerResponse, Ui};
use ve_theme::motion::Glide;

/// Lay out `add_contents` at least as wide as it has been under `id_salt`
/// (scoped to `ui.id()`): it grows at once and the spare room sits on the side the layout grows toward (right
/// of a left-to-right row, left of a right-to-left one). It does not shrink with every shorter value, only
/// compacts now and then: after [`COMPACT_AFTER`] seconds without growth it glides down to the widest the
/// content needed in that time (with the theme's easing, slowed in slow motion), and never while the
/// content's width is still changing. Remembered in egui temp memory for the session.
///
/// ```ignore
/// steady_width(ui, "phase", |ui| ui.label(phase.word()));
/// ```
pub fn steady_width<R>(
    ui: &mut Ui,
    id_salt: impl AsIdSalt,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let id = ui.scope_id().with("ve_dash::steady_width").with(id_salt);
    let widest = remembered(ui, id);
    // The inner scope measures what the content needs, the outer one adds the learned room.
    let mut need = 0.0;
    let inner = ui.scope(|ui| {
        ui.set_min_width(widest);
        let content = ui.scope(add_contents);
        need = content.response.rect.width();
        content.inner
    });
    remember(ui, id, need);
    InnerResponse::new(inner.inner, inner.response)
}

/// Seconds without growth after which a steady width tries to compact.
pub const COMPACT_AFTER: f64 = 180.0;
/// A content width that changed within this many seconds is "still changing": no compaction yet.
const SETTLE: f64 = 5.0;
/// Seconds the shrinking glide takes, before slow motion (`ve_theme::motion`).
const GLIDE_SECS: f32 = 0.4;

/// What is learned about one steady piece.
#[derive(Clone, Copy, Default)]
struct Learned {
    /// The width handed out (follows `target`: at once up, gliding down).
    shown: f32,
    /// The widest the content needed since `epoch`.
    peak: f32,
    /// The content's width in the last frame, and when it last differed noticeably.
    last: f32,
    changed_at: f64,
    /// When the width last grew or compacted: the compaction clock.
    epoch: f64,
}

impl Learned {
    /// One frame with the content needing `need` at time `now`; returns the width to hand out next.
    fn step(&mut self, need: f32, now: f64) -> f32 {
        if (need - self.last).abs() > 0.25 {
            self.changed_at = now;
        }
        self.last = need;
        self.peak = self.peak.max(need);
        if need > self.shown + 0.25 {
            // Growth is immediate and restarts the clock.
            self.shown = need;
            self.peak = 0.0; // the growth itself is the old news the next compaction should look past
            self.epoch = now;
        } else if now - self.epoch >= COMPACT_AFTER && now - self.changed_at >= SETTLE {
            // Compact toward what the content needed in this whole time; try again after another round.
            if self.peak < self.shown - 0.5 {
                self.shown = self.peak;
            }
            self.epoch = now;
            self.peak = need;
        }
        self.shown
    }
}

/// Where the generation of the learned widths is kept.
fn generation_id() -> Id {
    Id::unique("ve_dash::steady_generation")
}

/// The current generation: bumped by [`reset_steady`], mixed into every key so older widths are not found.
fn generation(ui: &Ui) -> u32 {
    ui.data(|d| d.get_temp::<u32>(generation_id())).unwrap_or(0)
}

/// Forget every learned width (steady widths, columns, chips): they settle again on what is drawn next. Call
/// it when the text changes wholesale, e.g. when the language switches, so the widths follow the new words
/// instead of keeping the widest the old ones needed.
///
/// ```ignore
/// i18n::toggle();
/// ve_dash::reset_steady(ui.ctx());
/// ```
pub fn reset_steady(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        let g = d.get_temp::<u32>(generation_id()).unwrap_or(0);
        d.insert_temp(generation_id(), g.wrapping_add(1));
    });
    ctx.request_repaint();
}

/// The key of what is learned under `id`, new after each [`reset_steady`].
pub(crate) fn learned_id(ui: &Ui, id: Id) -> Id {
    id.with(generation(ui)).with("learned")
}

/// The width to keep for `id`, 0 when none yet. A compaction glides down to the new width with the theme's
/// easing, so neighbours move smoothly; growth is immediate.
pub(crate) fn remembered(ui: &Ui, id: Id) -> f32 {
    let key = learned_id(ui, id);
    match ui.data(|d| d.get_temp::<Learned>(key)) {
        Some(l) => Glide::new(key.with("glide"))
            .secs(GLIDE_SECS)
            .value(ui, l.shown),
        None => 0.0,
    }
}

/// Report what the piece under `id` needs this frame (`width`, its natural width). A growth asks egui for
/// another pass at once, so the pieces laid out earlier in this frame get the new width too instead of lagging
/// a frame.
pub(crate) fn remember(ui: &Ui, id: Id, width: f32) {
    let key = learned_id(ui, id);
    let now = ui.input(|i| i.time);
    let mut l = ui.data(|d| d.get_temp::<Learned>(key)).unwrap_or_default();
    let before = l.shown;
    l.step(width, now);
    ui.data_mut(|d| d.insert_temp(key, l));
    if l.shown > before + 0.25 {
        Glide::new(key.with("glide")).jump(true).value(ui, l.shown);
        ui.ctx().request_discard("ve_dash steady width grew");
    }
}

/// Measured-width variant of [`steady_width`] for layouts that need the width *before* drawing (to decide
/// what fits): records `measured` under `id_salt` and returns the widest ever recorded under it.
///
/// ```ignore
/// let w = steady_of(ui, "phase", ui.painter().layout_no_wrap(text, font, color).size().x);
/// ```
pub fn steady_of(ui: &Ui, id_salt: impl AsIdSalt, measured: f32) -> f32 {
    let id = ui.scope_id().with("ve_dash::steady_of").with(id_salt);
    remember(ui, id, measured);
    remembered(ui, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_at_once_and_keeps_until_compaction_is_due() {
        let mut l = Learned::default();
        assert_eq!(l.step(100.0, 0.0), 100.0);
        assert_eq!(l.step(40.0, 1.0), 100.0, "a shorter value keeps the room");
        assert_eq!(l.step(40.0, COMPACT_AFTER - 1.0), 100.0, "not yet due");
    }

    #[test]
    fn compacts_to_the_recent_peak_after_a_quiet_spell() {
        let mut l = Learned::default();
        l.step(100.0, 0.0);
        l.step(60.0, 10.0);
        l.step(50.0, 100.0);
        l.step(50.0, COMPACT_AFTER + 10.0);
        let w = l.step(50.0, COMPACT_AFTER + 20.0);
        assert_eq!(
            w, 60.0,
            "toward the widest since growth, not the current one"
        );
        // Another quiet round now settles on what is needed now.
        l.step(50.0, 2.0 * COMPACT_AFTER + 30.0);
        assert_eq!(l.step(50.0, 2.0 * COMPACT_AFTER + 40.0), 50.0);
    }

    #[test]
    fn never_compacts_while_the_content_is_still_changing() {
        let mut l = Learned::default();
        l.step(100.0, 0.0);
        let t = COMPACT_AFTER + 1.0;
        l.step(30.0, t - 1.0);
        // The width changed a second ago: wait.
        assert_eq!(l.step(31.0, t), 100.0);
        // Settled for a while: now it compacts.
        assert!(l.step(31.0, t + SETTLE + 1.0) < 100.0);
    }

    /// The step between frames, seconds: [`ve_theme::motion::GLIDE_STEP_MAX_SECS`], so the first frame after
    /// the jump in time moves as far as the others.
    const DT: f64 = 1.0 / 30.0;

    /// `steady_of` in one frame at `time` with the content `measured` wide.
    fn frame(ctx: &egui::Context, time: f64, measured: f32) -> f32 {
        let input = egui::RawInput {
            time: Some(time),
            predicted_dt: DT as f32,
            ..Default::default()
        };
        let mut w = 0.0;
        let mut out = ctx.run_ui(input, |ui| w = steady_of(ui, "w", measured));
        out.textures_delta.clear();
        w
    }

    /// The widths handed out while a compaction from 100 to 40 is under way, strictly between the two.
    fn compaction(ctx: &egui::Context) -> Vec<f32> {
        assert_eq!(frame(ctx, 0.0, 100.0), 100.0, "growth is immediate");
        assert_eq!(frame(ctx, DT, 40.0), 100.0, "and keeps its room");
        // The first round still saw 100 since the growth; the second compacts to 40.
        let round = COMPACT_AFTER + SETTLE + 1.0;
        assert_eq!(frame(ctx, round, 40.0), 100.0, "the first round keeps 100");
        let due = 2.0 * round;
        let way: Vec<f32> = (0..120)
            .map(|n| frame(ctx, due + f64::from(n) * DT, 40.0))
            .collect();
        assert_eq!(way.last(), Some(&40.0), "compacted: {way:?}");
        way.into_iter()
            .filter(|w| *w > 40.0 && *w < 100.0)
            .collect()
    }

    /// The compaction glides with the theme's easing over its time, four times as long in slow motion
    /// (THM-39).
    #[test]
    fn the_compaction_eases_and_slows_in_slow_motion() {
        let way = compaction(&egui::Context::default());
        let frames = (f64::from(GLIDE_SECS) / DT).round() as usize;
        assert!(
            way.len().abs_diff(frames) <= 1,
            "{} frames on the way, {frames} expected: {way:?}",
            way.len()
        );
        let half = way[way.len() / 2];
        assert!(
            half < 60.0,
            "half-way in time out-cubic is near 47, linear 70: {half} in {way:?}"
        );
        let ctx = egui::Context::default();
        ve_theme::motion::set_slow(&ctx, ve_theme::motion::SLOW_FACTOR);
        let slowed = compaction(&ctx);
        assert!(
            slowed.len().abs_diff(4 * frames) <= 2,
            "x4: {} frames on the way, {} expected",
            slowed.len(),
            4 * frames
        );
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        assert!(compaction(&ctx).is_empty(), "reduced motion: at once");
    }

    #[test]
    fn growth_after_compaction_is_immediate() {
        let mut l = Learned::default();
        l.step(100.0, 0.0);
        l.step(30.0, 10.0);
        l.step(30.0, COMPACT_AFTER + 20.0);
        assert!(l.step(30.0, COMPACT_AFTER + 30.0) < 100.0);
        assert_eq!(l.step(80.0, COMPACT_AFTER + 31.0), 80.0);
    }
}
