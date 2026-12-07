//! The frame's transitions on the theme's motion tokens (THM-39): folding, the landing glow and the pluck hop
//! ease with the brand curve and take as long as the tokens say, four times as long in slow motion.

use ve_demo::pages::frame as playground;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use playground::{Demo, Opts, Playground, Scale};
use ve_frame::{FrameAction, FrameState};
use ve_theme::motion;

/// The step between frames, seconds.
const DT: f32 = 0.02;

/// One widget, animations on, slowed ×4 when `slow`.
fn harness(slow: bool) -> Harness<'static, Playground> {
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 700.0))
        .with_step_dt(DT)
        // a slowed glow runs 120 frames
        .with_max_steps(400)
        .build_ui_state(
            |ui, pg: &mut Playground| pg.ui(ui),
            Playground::with([Demo::new(Opts::ALL, Scale::Big)]),
        );
    // kittest starts with animations off (reduced motion); an app has them on
    h.ctx.all_styles_mut(|s| s.animation_time = 1.0 / 12.0);
    if slow {
        motion::set_slow(&h.ctx, motion::SLOW_FACTOR);
    }
    h.run();
    h
}

fn frame(h: &Harness<'_, Playground>) -> FrameState {
    h.state().dock.iter().next().expect("one widget").frame
}

/// Steps `steps` frames and returns what `read` gave on the way, strictly between 0 and 1: the frames a
/// transition was under way.
fn on_the_way(
    h: &mut Harness<'_, Playground>,
    steps: usize,
    read: impl Fn(&FrameState) -> (f32, f32),
) -> (Vec<f32>, Vec<f32>) {
    let inside = |v: f32| v > 0.0 && v < 1.0;
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for _ in 0..steps {
        h.step();
        let (x, y) = read(&frame(h));
        a.extend(Some(x).filter(|&v| inside(v)));
        b.extend(Some(y).filter(|&v| inside(v)));
    }
    (a, b)
}

/// The transition eases (half-way in time it is well past half-way) and lasts `secs` with no slow-down,
/// four times as long slowed.
fn check(name: &str, secs: f32, normal: &[f32], slowed: &[f32]) {
    let frames = (secs / DT).round() as usize;
    assert!(
        normal.len().abs_diff(frames) <= 2,
        "{name}: {} frames on the way, {frames} expected: {normal:?}",
        normal.len()
    );
    let half = normal[normal.len() / 2];
    assert!(
        half < 0.3,
        "{name}: out-cubic is near 1/8 left half-way, linear 1/2: {half} in {normal:?}"
    );
    let slow_frames = frames * motion::SLOW_FACTOR as usize;
    assert!(
        slowed.len().abs_diff(slow_frames) <= 3,
        "{name}: slowed, {} frames on the way, {slow_frames} expected",
        slowed.len()
    );
}

/// The pluck hop and the landing glow of a pop-out.
fn pop_out(slow: bool) -> (Vec<f32>, Vec<f32>) {
    let mut h = harness(slow);
    let id = h.state().dock.iter().next().expect("one widget").id;
    h.state_mut().apply(id, FrameAction::PopOut);
    // the slowed glow: 0.6 s x 4 at 0.02 s a frame is 120 frames
    on_the_way(&mut h, 160, |f| (f.pluck(), f.glow()))
}

#[test]
fn a_pop_out_hops_and_glows_eased_and_slows_in_slow_motion() {
    let (pluck, glow) = pop_out(false);
    let (pluck_slow, glow_slow) = pop_out(true);
    check("pluck", ve_frame::PLUCK_SECS, &pluck, &pluck_slow);
    check("glow", ve_frame::GLOW_SECS, &glow, &glow_slow);
}

/// A floating window folding to its header.
fn fold(slow: bool) -> Vec<f32> {
    let mut h = harness(slow);
    let id = h.state().dock.iter().next().expect("one widget").id;
    h.state_mut().apply(id, FrameAction::PopOut);
    h.run();
    h.get_by_label("collapse").click();
    on_the_way(&mut h, 60, |f| (f.openness(), 0.0)).0
}

#[test]
fn folding_eases_over_the_panel_time_and_slows_in_slow_motion() {
    let secs = ve_theme::Tokens::dark().motion.panel_secs;
    check("fold", secs, &fold(false), &fold(true));
}
