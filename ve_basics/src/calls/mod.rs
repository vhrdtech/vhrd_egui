//! Calls polled from frames: futures that `ui()` runs a step each frame without blocking, with a waker that asks
//! egui for a frame when one can go on (BAS-17).
//!
//! An immediate-mode panel cannot `.await`. It keeps the futures of what it asked for in a [`Calls`], polls them
//! once per frame and takes what the finished ones gave. A call that waits on something wakes the viewport that
//! polled it, so the next frame polls it again; nothing repaints while nothing moves.
//!
//! The futures need no runtime: whatever the caller's call needs to make progress (a tokio task, a device's
//! reader, a channel from a worker) wakes it through the [`waker`]. No thread starts here, so it also builds for the
//! web; the futures are `Send`, as the widgets that hold them are.
//!
//! [`Feed`] puts the two halves of a panel together: its reads, started by a [`Trigger`] ([`Refresh`], a timer on
//! egui's clock, or the app's own), and the commands it sends, whose answers make the next read due.
//!
//! ```
//! use std::time::Duration;
//! use ve_basics::calls::Feed;
//!
//! enum Done {
//!     Read(Vec<String>),
//!     Sent(Result<(), String>),
//! }
//!
//! struct DevicesPanel {
//!     feed: Feed<Done>,
//!     devices: Vec<String>,
//!     failed: Option<String>,
//! }
//!
//! impl DevicesPanel {
//!     fn ui(&mut self, ui: &mut egui::Ui) {
//!         // In a real app, the reads and commands are the app's async API.
//!         for done in self.feed.poll(ui.ctx(), || async { Done::Read(vec!["usb 1-2".to_owned()]) }) {
//!             match done {
//!                 Done::Read(devices) => self.devices = devices,
//!                 Done::Sent(result) => self.failed = result.err(),
//!             }
//!         }
//!         for device in &self.devices {
//!             ui.label(device);
//!         }
//!         if ui.button("Rescan").on_hover_text("Ask the hub to scan the USB bus again").clicked() {
//!             if let Err(full) = self.feed.send(async { Done::Sent(Ok(())) }) {
//!                 self.failed = Some(format!("Rescan was not sent: {full}"));
//!             }
//!         }
//!     }
//! }
//!
//! let mut panel = DevicesPanel { feed: Feed::new(Duration::from_secs(1)), devices: Vec::new(), failed: None };
//! # egui::__run_test_ui(|ui| panel.ui(ui));
//! # assert_eq!(panel.devices, ["usb 1-2"]);
//! ```

mod feed;
mod refresh;

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

pub use feed::{Feed, Trigger};
pub use refresh::Refresh;

/// Most calls a [`Calls`] holds at once by default; one more is refused with [`Full`].
pub const CALLS_MAX: usize = 16;

/// A call on its way, with what it gives once done.
type Waiting<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A call was refused: `max` calls wait already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full {
    /// How many calls may wait at once.
    pub max: usize,
}

impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} calls wait for their answers already", self.max)
    }
}

impl std::error::Error for Full {}

/// The calls waiting for their answers, polled once per frame.
pub struct Calls<T> {
    waiting: Vec<Waiting<T>>,
    max: usize,
}

impl<T> Default for Calls<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for Calls<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Calls")
            .field("waiting", &self.waiting.len())
            .field("max", &self.max)
            .finish()
    }
}

impl<T> Calls<T> {
    /// No calls yet; at most [`CALLS_MAX`] wait at once.
    pub fn new() -> Self {
        Self::with_max(CALLS_MAX)
    }

    /// No calls yet; at most `max` wait at once.
    pub fn with_max(max: usize) -> Self {
        Self {
            waiting: Vec::new(),
            max,
        }
    }

    /// Takes `call`; it runs as [`Self::poll`] polls it.
    ///
    /// # Errors
    ///
    /// [`Full`] when as many calls wait as may; `call` is dropped without being polled.
    pub fn start(&mut self, call: impl Future<Output = T> + Send + 'static) -> Result<(), Full> {
        if self.is_full() {
            return Err(Full { max: self.max });
        }
        self.waiting.push(Box::pin(call));
        Ok(())
    }

    /// Runs every waiting call as far as it goes now and returns what the finished ones gave, in the order they
    /// were started. One that waits wakes the viewport of `ctx` that polled it when it can go on.
    pub fn poll(&mut self, ctx: &egui::Context) -> Vec<T> {
        if self.waiting.is_empty() {
            return Vec::new();
        }
        let waker = waker(ctx);
        let mut cx = Context::from_waker(&waker);
        let mut done = Vec::new();
        self.waiting
            .retain_mut(|call| match call.as_mut().poll(&mut cx) {
                Poll::Ready(value) => {
                    done.push(value);
                    false
                }
                Poll::Pending => true,
            });
        done
    }

    /// How many calls wait.
    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    /// Whether no call waits.
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// Whether one more call would be refused; say why beside the control that would send it.
    pub fn is_full(&self) -> bool {
        self.waiting.len() >= self.max
    }
}

/// A waker that asks `ctx` for a frame of the viewport current now: the one being drawn when called in a frame.
///
/// For a future polled from frames, and for anything else that takes a [`Waker`] to tell the UI of a change.
pub fn waker(ctx: &egui::Context) -> Waker {
    Waker::from(Arc::new(Repaint {
        ctx: ctx.clone(),
        viewport: ctx.viewport_id(),
    }))
}

/// Wakes the UI: the next frame of `viewport` polls the calls again.
struct Repaint {
    ctx: egui::Context,
    viewport: egui::ViewportId,
}

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.ctx.request_repaint_of(self.viewport);
    }
}

/// The time on the window's clock, egui's input time, as a [`Duration`](std::time::Duration) since the app started.
///
/// A negative or not-a-number time counts as the start, one too large for a `Duration` as its end.
pub(crate) fn window_time(ctx: &egui::Context) -> std::time::Duration {
    let secs = ctx.input(|i| i.time);
    std::time::Duration::try_from_secs_f64(secs).unwrap_or(if secs > 0.0 {
        std::time::Duration::MAX
    } else {
        std::time::Duration::ZERO
    })
}

#[cfg(test)]
mod tests;
