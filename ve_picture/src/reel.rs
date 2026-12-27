//! A reel: every frame a window draws, for a film of it.
//!
//! The backend answers a frame with an event, and the event makes the window draw again. So a window at rest would be
//! filmed for ever, each picture the cause of the next. A reel therefore compares: once two pictures in a row are
//! the same, a pass that brings a picture is not filmed, and one second later the reel looks again. A pass that
//! brings none was drawn for another reason and is filmed at once.
//!
//! The window's thread only collects. The pictures are compared, and their widgets read, by [`next_frame`] on the
//! thread that calls it.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use egui::{ColorImage, Context, Event, RawInput, UserData, ViewportCommand, ViewportId};

use crate::blank::Sheet;
use crate::camera::with_camera;
use crate::shot::{Leaf, Seen};
use crate::{PictureError, Shot, WAIT_SECS};

/// The most frames of a reel that nobody read yet, those on their way from the GPU among them.
pub const REEL_FRAMES_MAX: usize = 4;

/// The most reels at once.
pub const REELS_MAX: usize = 4;

/// How long a window at rest is not looked at.
const REST: Duration = Duration::from_secs(1);

/// The frames of a window from [`reel`] on, until [`end_reel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reel(u64);

/// A frame of a [`Reel`].
#[derive(Clone)]
pub struct ReelFrame {
    /// When it was drawn, in seconds of egui's clock.
    pub at: f64,
    /// Its pixels and widgets. [`Shot::picture_without`] blanks and cuts it, on any thread.
    pub shot: Shot,
    /// The frames before it that were left out because [`REEL_FRAMES_MAX`] waited to be read.
    pub missed: u64,
}

/// What a screenshot of a reel carries, to know it again.
#[derive(Clone, Copy, PartialEq, Eq)]
struct FrameOf {
    reel: Reel,
    number: u64,
}

/// A frame on its way from the GPU.
struct Flying {
    number: u64,
    at: f64,
    missed: u64,
    seen: Seen,
}

/// A frame whose pixels came; whether it shows something new is not known yet.
struct Came {
    frame: Flying,
    image: Arc<ColorImage>,
}

struct Running {
    reel: Reel,
    window: ViewportId,
    /// The shortest time between two frames, in seconds.
    every: f64,
    /// When the next frame may be taken.
    next: f64,
    number: u64,
    flying: Vec<Flying>,
    ready: VecDeque<Came>,
    /// The picture given last.
    last: Option<Arc<ColorImage>>,
    /// Whether the last two pictures were the same.
    rests: bool,
    /// The newest frame when the window last drew for a reason of its own. One up to it says nothing about a rest.
    stirred: u64,
    /// Whether a pass was left out for want of room, and none filmed since.
    is_behind: bool,
    /// Whether this pass brings one of its pictures.
    is_answer: bool,
    missed: u64,
    /// Those left out before pictures that showed nothing new.
    missed_same: u64,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// All reels of a context.
#[derive(Default)]
pub(crate) struct Reels {
    next: u64,
    running: Vec<Running>,
}

/// Films `window` from its next frame on: at most `rate_max` frames a second, and none while its picture stays the same.
///
/// `wake` is called when a picture came; [`next_frame`] may still find that it shows nothing new. It runs while the
/// window draws: it only signals, such as to a channel, and never calls egui. Read with [`next_frame`], from any
/// thread, and end it with [`end_reel`].
///
/// # Errors
///
/// [`PictureError::Busy`] when [`REELS_MAX`] run already.
pub fn reel(
    ctx: &Context,
    window: ViewportId,
    rate_max: f64,
    wake: impl Fn() + Send + Sync + 'static,
) -> Result<Reel, PictureError> {
    let rate = if rate_max.is_finite() { rate_max } else { 60.0 };
    let reel = with_camera(ctx, |camera| {
        let reels = &mut camera.reels;
        if reels.running.len() >= REELS_MAX {
            return None;
        }
        reels.next += 1;
        let reel = Reel(reels.next);
        reels.running.push(Running {
            reel,
            window,
            every: 1.0 / rate.max(0.1),
            next: 0.0,
            number: 0,
            flying: Vec::new(),
            ready: VecDeque::new(),
            last: None,
            rests: false,
            stirred: 0,
            is_behind: false,
            is_answer: false,
            missed: 0,
            missed_same: 0,
            wake: Arc::new(wake),
        });
        Some(reel)
    });
    ctx.request_repaint_of(window);
    reel.ok_or(PictureError::Busy)
}

/// The oldest frame of `reel` that was not read yet; `None` when there is none, or the reel has ended.
///
/// It compares the picture with the one before and reads the widgets: call it on the thread that works on the film, not
/// on the window's. One thread reads a reel.
pub fn next_frame(ctx: &Context, reel: Reel) -> Option<ReelFrame> {
    loop {
        let (came, last, window, is_behind) = with_camera(ctx, |camera| {
            let running = camera.reels.of(reel)?;
            let came = running.ready.pop_front()?;
            let is_behind = std::mem::take(&mut running.is_behind);
            Some((came, running.last.clone(), running.window, is_behind))
        })?;
        if is_behind {
            // what the window shows by now was left out: there is room for it again
            ctx.request_repaint_of(window);
        }
        let Came { frame, image } = came;
        let is_same = last.as_ref() == Some(&image);
        // the picture before goes when no lock is held: the window's thread may wait for it
        let (_before, missed) = with_camera(ctx, |camera| {
            let running = camera.reels.of(reel)?;
            Some(running.compared(&frame, &image, is_same))
        })?;
        if is_same {
            continue;
        }
        if let Some(shot) = frame.seen.shot(window, &image) {
            return Some(ReelFrame {
                at: frame.at,
                shot,
                missed,
            });
        }
    }
}

/// Ends `reel`; frames that were not read are gone.
pub fn end_reel(ctx: &Context, reel: Reel) {
    with_camera(ctx, |camera| {
        camera.reels.running.retain(|r| r.reel != reel);
        Some(())
    });
    // for the pass that switches the accessibility tree off
    ctx.request_repaint();
}

impl Reels {
    fn of(&mut self, reel: Reel) -> Option<&mut Running> {
        self.running.iter_mut().find(|r| r.reel == reel)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.running.is_empty()
    }

    pub(crate) fn films(&self, window: ViewportId) -> bool {
        self.running.iter().any(|r| r.window == window)
    }

    /// Takes the pictures of reels out of the `input` of a pass.
    pub(crate) fn take_pictures(&mut self, input: &mut RawInput) {
        for running in &mut self.running {
            if running.window == input.viewport_id {
                running.is_answer = false;
            }
        }
        input.events.retain(|event| {
            let Event::Screenshot {
                user_data, image, ..
            } = event
            else {
                return true;
            };
            let data = user_data.data.as_ref();
            let Some(of) = data.and_then(|d| d.downcast_ref::<FrameOf>()) else {
                return true;
            };
            if let Some(running) = self.of(of.reel) {
                running.take(of.number, image);
            }
            false
        });
    }

    /// Adds the widgets of a pass of `window` at `now` to its frames, and gives what to ask the backend for.
    pub(crate) fn pass(
        &mut self,
        ctx: &Context,
        window: ViewportId,
        now: f64,
        leaf: &Arc<Leaf>,
        ground: Option<&Vec<Sheet>>,
    ) -> Vec<ViewportCommand> {
        let mut asked = Vec::new();
        for running in self.running.iter_mut().filter(|r| r.window == window) {
            asked.extend(running.film(ctx, now));
            for frame in &mut running.flying {
                frame.seen.add(leaf, ground.cloned());
            }
        }
        asked
    }
}

impl Running {
    /// Whether this pass is filmed, and with it what to ask the backend for.
    fn film(&mut self, ctx: &Context, now: f64) -> Option<ViewportCommand> {
        // the backend lost those, as when the window was hidden
        self.flying.retain(|frame| now - frame.at <= WAIT_SECS);
        if !self.is_answer {
            self.stirred = self.number;
            self.rests = false;
        }
        if self.rests {
            ctx.request_repaint_after_for(REST, self.window);
            return None;
        }
        if self.flying.len() + self.ready.len() >= REEL_FRAMES_MAX {
            self.missed += 1;
            self.is_behind = true;
            return None;
        }
        // a frame that comes a little early is on time
        let early = self.next - now;
        if early > 0.1 * self.every {
            // this may be the last thing that moves for long
            let wait = Duration::from_secs_f64(early.min(self.every));
            ctx.request_repaint_after_for(wait, self.window);
            return None;
        }
        self.next = (self.next + self.every).max(now);
        self.number += 1;
        self.is_behind = false;
        self.flying.push(Flying {
            number: self.number,
            at: now,
            missed: std::mem::take(&mut self.missed),
            seen: Seen::default(),
        });
        let of = FrameOf {
            reel: self.reel,
            number: self.number,
        };
        Some(ViewportCommand::Screenshot(UserData::new(of)))
    }

    /// Takes the pixels of frame `number`.
    fn take(&mut self, number: u64, image: &Arc<ColorImage>) {
        self.is_answer = true;
        let Some(at) = self.flying.iter().position(|f| f.number == number) else {
            return;
        };
        self.ready.push_back(Came {
            frame: self.flying.remove(at),
            image: Arc::clone(image),
        });
        (self.wake)();
    }

    /// Notes whether the picture of `frame` is the one before it; the one no longer needed, and how many frames were
    /// left out before this one.
    fn compared(
        &mut self,
        frame: &Flying,
        image: &Arc<ColorImage>,
        is_same: bool,
    ) -> (Option<Arc<ColorImage>>, u64) {
        self.missed_same += frame.missed;
        if is_same {
            self.rests |= frame.number > self.stirred;
            return (None, self.missed_same);
        }
        self.rests = false;
        let before = self.last.replace(Arc::clone(image));
        (before, std::mem::take(&mut self.missed_same))
    }
}
