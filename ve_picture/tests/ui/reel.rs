//! Every frame of a window, and none of a window at rest.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use egui::{Color32, Rect, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use ve_picture::{
    Blank, PictureError, REEL_FRAMES_MAX, REELS_MAX, Reel, ReelFrame, What, end_reel, next_frame,
    reel,
};

use crate::{PIXELS_MAX, pixel};

/// The time between two frames of the test's window.
const STEP: f64 = 1.0 / 60.0;

/// A bar that is as long as `at` says, and a password at `password`.
#[derive(Default)]
struct Moving {
    at: f32,
    password: Option<f32>,
    secret: &'static str,
    /// The passes that were drawn.
    drawn: usize,
}

fn window(state: Moving) -> Harness<'static, Moving> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a step of the test's clock"
    )]
    let step = STEP as f32;
    let mut h = Harness::builder()
        .with_size(vec2(300.0, 100.0))
        .with_step_dt(step)
        .build_ui_state(
            |ui, m: &mut Moving| {
                m.drawn += 1;
                let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(m.at, 20.0));
                ui.painter().rect_filled(bar, 0.0, Color32::RED);
                if let Some(x) = m.password {
                    let mut secret = m.secret.to_owned();
                    let field = egui::TextEdit::singleline(&mut secret).password(true);
                    ui.put(Rect::from_min_size(pos2(x, 40.0), vec2(120.0, 24.0)), field);
                }
            },
            state,
        );
    h.run();
    h
}

fn film(h: &Harness<'_, Moving>, rate: f64) -> Reel {
    reel(&h.ctx, ViewportId::ROOT, rate, || ()).expect("room for a reel")
}

fn all(h: &Harness<'_, Moving>, reel: Reel) -> Vec<ReelFrame> {
    std::iter::from_fn(|| next_frame(&h.ctx, reel)).collect()
}

/// How long the bar is on a frame.
#[expect(clippy::cast_precision_loss, reason = "pixels of a small window")]
fn bar(frame: &ReelFrame) -> f32 {
    let picture = frame
        .shot
        .picture(What::Window, 1.0, PIXELS_MAX)
        .expect("a window");
    let red = |x: &usize| pixel(&picture, pos2(*x as f32, 5.0)) == Color32::RED;
    (0..300).take_while(red).count() as f32
}

#[test]
fn every_frame_of_a_window_that_moves_is_there_once() {
    let mut h = window(Moving::default());
    let reel = film(&h, 60.0);
    let mut frames = Vec::new();
    for at in 1_u8..=40 {
        h.state_mut().at = f32::from(at) * 5.0;
        h.step();
        frames.extend(all(&h, reel));
    }
    h.step();
    frames.extend(all(&h, reel));
    let bars: Vec<f32> = frames.iter().map(bar).collect();
    assert!(
        bars.len() >= 38,
        "the first pass switches the tree on: {bars:?}"
    );
    assert!(
        bars.windows(2).all(|two| two[1] - two[0] == 5.0),
        "none twice, none left out: {bars:?}"
    );
    assert_eq!(bars.last(), Some(&200.0), "the last one is there");
    let even = |two: &[ReelFrame]| (two[1].at - two[0].at - STEP).abs() < 1e-3;
    assert!(
        frames.windows(2).all(even),
        "each has the time it was drawn"
    );
    assert!(frames.iter().all(|frame| frame.missed == 0));
}

#[test]
fn a_window_at_rest_gives_one_frame_and_is_left_alone() {
    let mut h = window(Moving {
        at: 50.0,
        ..Moving::default()
    });
    let reel = film(&h, 60.0);
    let mut frames = Vec::new();
    h.state_mut().drawn = 0;
    let start = h.ctx.input(|i| i.time);
    // as a backend does: a pass is drawn when one is asked for, and the time until then goes by
    while h.ctx.input(|i| i.time) < start + 10.0 {
        let delay = h.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        h.input_mut().time = Some(h.ctx.input(|i| i.time) + delay.as_secs_f64().clamp(STEP, 1.0));
        h.step();
        frames.extend(all(&h, reel));
    }
    assert_eq!(frames.len(), 1, "ten seconds of the same picture");
    assert!(
        h.state().drawn <= 45,
        "{} passes in ten seconds",
        h.state().drawn
    );
    h.state_mut().at = 80.0;
    h.step();
    h.step();
    h.step();
    let after = all(&h, reel);
    assert_eq!(
        after.iter().map(bar).collect::<Vec<_>>(),
        [80.0],
        "the next change is there at once"
    );
}

#[test]
fn the_rate_is_kept_and_the_last_change_is_not_lost() {
    let mut h = window(Moving::default());
    let reel = film(&h, 20.0);
    let mut frames = Vec::new();
    for at in 1_u8..=60 {
        h.state_mut().at = f32::from(at) * 4.0;
        h.step();
        frames.extend(all(&h, reel));
    }
    assert!(
        (18..=22).contains(&frames.len()),
        "{} frames of a second at 20",
        frames.len()
    );
    // nothing moves any more
    for _ in 0..10 {
        h.step();
        frames.extend(all(&h, reel));
    }
    assert_eq!(frames.last().map(bar), Some(240.0));
}

#[test]
fn a_password_that_moves_is_on_no_frame() {
    let film_of = |secret: &'static str| {
        let mut h = window(Moving {
            password: Some(0.0),
            secret,
            ..Moving::default()
        });
        let reel = film(&h, 60.0);
        let mut pictures = Vec::new();
        for at in 1_u8..=30 {
            h.state_mut().password = Some(f32::from(at) * 6.0);
            h.step();
            for frame in all(&h, reel) {
                let picture =
                    frame
                        .shot
                        .picture_without(Blank::NOTHING, What::Window, 1.0, PIXELS_MAX);
                pictures.push(picture.expect("a window").image);
            }
        }
        pictures
    };
    let (one, other) = (film_of("a"), film_of("a longer one"));
    assert!(one.len() >= 27, "{} frames", one.len());
    // the length of a password shows
    assert!(one == other, "the frames tell the two passwords apart");
}

#[test]
fn a_reel_that_nobody_reads_holds_few_frames_and_goes_on() {
    let mut h = window(Moving::default());
    let woken = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&woken);
    let reel = reel(&h.ctx, ViewportId::ROOT, 60.0, move || {
        count.fetch_add(1, Ordering::Relaxed);
    })
    .expect("room for a reel");
    for at in 1_u8..=50 {
        h.state_mut().at = f32::from(at) * 5.0;
        h.step();
    }
    assert_eq!(
        woken.load(Ordering::Relaxed),
        REEL_FRAMES_MAX,
        "one signal a frame"
    );
    assert_eq!(all(&h, reel).len(), REEL_FRAMES_MAX);
    h.step();
    h.step();
    let next = all(&h, reel);
    let [next] = next.as_slice() else {
        panic!("{} frames", next.len())
    };
    assert_eq!(bar(next), 250.0, "what the window shows by now");
    assert!(next.missed > 40, "{} are told as left out", next.missed);
}

#[test]
fn a_reel_ends_and_makes_room() {
    let h = window(Moving::default());
    let reels: Vec<Reel> = (0..REELS_MAX).map(|_| film(&h, 60.0)).collect();
    let more = reel(&h.ctx, ViewportId::ROOT, 60.0, || ());
    assert_eq!(more, Err(PictureError::Busy));
    end_reel(&h.ctx, reels[0]);
    assert!(next_frame(&h.ctx, reels[0]).is_none());
    film(&h, 60.0);
}

#[test]
fn a_frame_goes_to_another_thread() {
    const fn sendable<T: Send>() {}
    const { sendable::<ReelFrame>() };
}
