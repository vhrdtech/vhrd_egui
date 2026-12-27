//! A window that films itself and checks each frame (PIC-6): one read half, in the wrong order of colours or with the
//! rows of another size does not have the window's colour in all four corners.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::sync_channel;

use eframe::egui::{Color32, Context, LayerId};
use ve_picture::{Blank, REEL_FRAMES_MAX, What};

use crate::Counts;

const GROUND: Color32 = Color32::from_rgb(200, 90, 20);

/// egui's shader dithers by a level.
fn is_ground(pixel: Color32) -> bool {
    let pairs = pixel.to_array().into_iter().zip(GROUND.to_array());
    pairs.into_iter().all(|(a, b)| a.abs_diff(b) <= 1)
}

/// Paints the window's ground.
pub(crate) fn paint(ctx: &Context) {
    let painter = ctx.layer_painter(LayerId::background());
    painter.rect_filled(ctx.viewport_rect(), 0.0, GROUND);
}

/// Films the window of `ctx` until it closes.
pub(crate) fn start(ctx: &Context, counts: &Arc<Counts>) {
    let (wake, woken) = sync_channel(REEL_FRAMES_MAX);
    // full: the reader has a signal to come to
    let wake = move || wake.try_send(()).unwrap_or_default();
    let reel = ve_picture::reel(ctx, ctx.viewport_id(), 60.0, wake).expect("room for a reel");
    let (ctx, counts) = (ctx.clone(), Arc::clone(counts));
    std::thread::spawn(move || {
        while woken.recv().is_ok() {
            while let Some(frame) = ve_picture::next_frame(&ctx, reel) {
                let shot = &frame.shot;
                let picture = shot.picture_without(Blank::NOTHING, What::Window, 1.0, usize::MAX);
                let corners = picture.map(|picture| {
                    let [right, bottom] = picture.size().map(|side| side - 1);
                    let corners = [(0, 0), (right, 0), (0, bottom), (right, bottom)];
                    corners.map(|at| picture.image[at])
                });
                let is_whole = corners.is_some_and(|corners| corners.into_iter().all(is_ground));
                if !is_whole {
                    log::warn!("a film's frame of {} has {corners:?}", shot.rect());
                }
                counts.wrong.fetch_add(u64::from(!is_whole), Relaxed);
                counts.filmed.fetch_add(1, Relaxed);
            }
        }
    });
}
