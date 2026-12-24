//! Asking for a window's frame and pairing its pixels with its widgets.
//!
//! The pixels come back a frame or two after they were asked for, and the backend decides which frame it is. So
//! every frame between the asking and the answer is read: the widgets are those of the newest one, and what must
//! be blanked is blanked where any of them had it.

use std::sync::Arc;

use egui::{Context, Event, FullOutput, RawInput, Ui, UserData, ViewportCommand, ViewportId};

use crate::PictureError;
use crate::shot::{Pass, Seen, Shot};

/// How long a window has to draw its frame, in seconds of egui's clock.
pub const WAIT_SECS: f64 = 3.0;

/// How many pictures may be on their way at once.
pub const ASKED_MAX: usize = 8;

/// A picture asked for with [`take`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

struct Asked {
    ticket: Ticket,
    window: ViewportId,
    since: f64,
    sent: bool,
    seen: Seen,
    shot: Option<Shot>,
}

/// The plugin: reads the passes of the windows a picture was asked of, and nothing while none is.
#[derive(Default)]
struct Camera {
    next: u64,
    asked: Vec<Asked>,
    /// Whether the accessibility tree is on because of a picture, and goes off again after it.
    switched_on: bool,
    /// The pass that just ended, until its accessibility tree comes with the output.
    ended: Option<(ViewportId, Pass)>,
}

/// Asks for the next frame of `window`. Call [`answer`] every frame until it gives the picture or a reason.
///
/// Nothing is focused, raised or moved, and a hidden window stays hidden: then the answer is
/// [`PictureError::Late`].
pub fn take(ctx: &Context, window: ViewportId) -> Result<Ticket, PictureError> {
    let now = ctx.input(|i| i.time);
    if ctx.with_plugin(|_: &mut Camera| ()).is_none() {
        ctx.add_plugin(Camera::default());
    }
    let ticket = ctx
        .with_plugin(|camera: &mut Camera| {
            // nobody came for these
            camera.asked.retain(|a| now - a.since <= 2.0 * WAIT_SECS);
            if camera.asked.len() >= ASKED_MAX {
                return None;
            }
            camera.next += 1;
            let ticket = Ticket(camera.next);
            camera.asked.push(Asked {
                ticket,
                window,
                since: now,
                sent: false,
                seen: Seen::default(),
                shot: None,
            });
            Some(ticket)
        })
        .flatten();
    ctx.request_repaint_of(window);
    ticket.ok_or(PictureError::Busy)
}

/// The picture of `ticket`, or why there is none; `None` while it is on its way. An answer is given once.
pub fn answer(ctx: &Context, ticket: Ticket) -> Option<Result<Shot, PictureError>> {
    let now = ctx.input(|i| i.time);
    let (window, answer) = ctx
        .with_plugin(|camera: &mut Camera| {
            let at = camera.asked.iter().position(|a| a.ticket == ticket)?;
            let asked = &mut camera.asked[at];
            let window = asked.window;
            let answer = match asked.shot.take() {
                Some(shot) => Some(Ok(shot)),
                None => (now - asked.since > WAIT_SECS).then_some(Err(PictureError::Late)),
            };
            if answer.is_some() {
                camera.asked.remove(at);
            }
            Some((window, answer))
        })
        .flatten()
        .unwrap_or((ViewportId::ROOT, Some(Err(PictureError::Late))));
    if answer.is_none() {
        ctx.request_repaint_of(window);
    }
    // while on its way, to ask again; after it, for the pass that switches the tree off
    ctx.request_repaint();
    answer
}

impl Camera {
    fn waits(&self) -> bool {
        self.asked.iter().any(|a| a.shot.is_none())
    }
}

impl egui::Plugin for Camera {
    fn debug_name(&self) -> &'static str {
        "ve_picture::Camera"
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        self.ended = None;
        let ctx = ui.ctx().clone();
        if !self.waits() {
            if std::mem::take(&mut self.switched_on) {
                ctx.disable_accesskit();
            }
            return;
        }
        let window = ctx.viewport_id();
        if !self.asked.iter().any(|a| a.window == window) {
            return;
        }
        if ctx.accesskit_node_builder(ui.unique_id(), |_| ()).is_none() {
            // from the next pass on
            ctx.enable_accesskit();
            self.switched_on = true;
            ctx.request_repaint();
            return;
        }
        self.ended = Some((window, Pass::read(&ctx)));
        for asked in &mut self.asked {
            if asked.window == window && !asked.sent {
                asked.sent = true;
                let ticket = UserData::new(asked.ticket);
                ctx.send_viewport_cmd_to(window, ViewportCommand::Screenshot(ticket));
            }
        }
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        let Some((window, mut pass)) = self.ended.take() else {
            return;
        };
        let ground = pass.ground(ctx, &mut output.shapes);
        let update = &mut output.platform_output.accesskit_update;
        let tree = if self.switched_on {
            update.take()
        } else {
            update.clone()
        };
        let Some(tree) = tree else { return };
        let page = Arc::new(pass.page(&tree));
        for asked in &mut self.asked {
            if asked.window == window && asked.sent && asked.shot.is_none() {
                asked.seen.add(&page, ground.clone());
            }
        }
    }

    fn input_hook(&mut self, _ctx: &Context, input: &mut RawInput) {
        if self.asked.is_empty() {
            return;
        }
        input.events.retain(|event| {
            let Event::Screenshot {
                user_data, image, ..
            } = event
            else {
                return true;
            };
            let ticket = user_data
                .data
                .as_ref()
                .and_then(|d| d.downcast_ref::<Ticket>());
            let Some(ticket) = ticket else { return true };
            if let Some(asked) = self.asked.iter_mut().find(|a| a.ticket == *ticket) {
                asked.shot = std::mem::take(&mut asked.seen).shot(asked.window, image);
            }
            false
        });
    }
}
