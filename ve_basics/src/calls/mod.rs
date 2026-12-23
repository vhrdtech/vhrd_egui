//! A panel's calls as promises: the work runs on a runtime, never in a frame; a frame only looks whether the
//! answer is there, and the answer asks for a frame (BAS-17).
//!
//! An immediate-mode panel cannot `.await`. It holds an [`im_promise::Promise`] for each call: the app's API client
//! makes it on an [`im_promise::Runtime`] (tokio natively, the browser's event loop on the web), the runtime runs
//! the call, retries it after a transient error when its spec says so, and wakes egui when the answer arrives
//! ([`im_promise::Wake::from_fn`] with a [`Repainter`], which never keeps the context alive).
//! Dropping a promise cancels its call.
//!
//! [`Feed`] puts the two halves of a panel together: its reads, started by a [`Trigger`] ([`Refresh`], a timer on
//! egui's clock, or the app's own), and the commands it sends, whose answers make the next read due. [`status`]
//! draws one promise in the house style: a spinner once it takes long, its progress, its retries, a failure with
//! Retry.
//!
//! ```
//! use std::time::Duration;
//! use ve_basics::calls::{Feed, status};
//! use ve_basics::calls::im_promise::{self, Promise, Runtime, Spec};
//!
//! enum Done {
//!     Read(Vec<String>),
//!     Sent,
//! }
//!
//! struct DevicesPanel {
//!     runtime: Runtime,
//!     feed: Feed<Done, std::io::Error>,
//!     devices: Vec<String>,
//!     failed: Option<String>,
//! }
//!
//! impl DevicesPanel {
//!     fn ui(&mut self, ui: &mut egui::Ui) {
//!         // An app's API client makes these promises.
//!         let runtime = self.runtime.clone();
//!         let read = move || {
//!             Promise::call(&runtime, Spec::read("devices"), || async {
//!                 Ok(Done::Read(vec!["usb 1-2".to_owned()]))
//!             })
//!         };
//!         for done in self.feed.poll(ui.ctx(), read) {
//!             match done {
//!                 Ok(Done::Read(devices)) => self.devices = devices,
//!                 Ok(Done::Sent) => self.failed = None,
//!                 Err(failure) => self.failed = Some(failure.to_string()),
//!             }
//!         }
//!         if let Some(reading) = self.feed.reading_mut() {
//!             status(ui, reading, "Reading the devices");
//!         }
//!         for device in &self.devices {
//!             ui.label(device);
//!         }
//!         let rescan = ui
//!             .add_enabled(!self.feed.is_full(), egui::Button::new("Rescan"))
//!             .on_hover_text("Ask the hub to scan the USB bus again")
//!             .on_disabled_hover_text("A rescan waits for its answer already");
//!         if rescan.clicked() {
//!             let runtime = self.runtime.clone();
//!             let sent = self.feed.send(move || {
//!                 Promise::call(&runtime, Spec::command("rescan"), || async { Ok(Done::Sent) })
//!             });
//!             if let Err(full) = sent {
//!                 self.failed = Some(format!("Rescan was not sent: {full}"));
//!             }
//!         }
//!     }
//! }
//!
//! # let (runtime, manual) = Runtime::manual(im_promise::Wake::None, im_promise::Settings::default());
//! let mut panel = DevicesPanel { runtime, feed: Feed::new(Duration::from_secs(1)), devices: Vec::new(), failed: None };
//! # egui::__run_test_ui(|ui| panel.ui(ui));
//! # manual.settle();
//! # egui::__run_test_ui(|ui| panel.ui(ui));
//! # assert_eq!(panel.devices, ["usb 1-2"]);
//! ```

mod feed;
mod refresh;
mod status;

use std::fmt;
use std::sync::Arc;
use std::task::{Wake, Waker};

use crate::Repainter;

pub use feed::{Feed, Trigger};
pub use im_promise;
pub use refresh::Refresh;
pub use status::{StatusStyle, status, status_with};

/// Most commands a [`Feed`] holds at once by default; one more is refused with [`Full`].
pub const COMMANDS_MAX: usize = 16;

/// A command was refused: `max` commands wait already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full {
    /// How many commands may wait at once.
    pub max: usize,
}

impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} commands wait for their answers already", self.max)
    }
}

impl std::error::Error for Full {}

/// A waker that asks `ctx` for a frame of the viewport current now: the one being drawn when called in a frame.
///
/// It never keeps `ctx` alive and wakes it while a [`RepaintOwner`](crate::RepaintOwner) of it lives, as every shell
/// has one.
///
/// For anything that takes a [`Waker`] to tell the UI of a change, such as a channel a panel looks into each frame.
pub fn waker(ctx: &egui::Context) -> Waker {
    Waker::from(Arc::new(Repaint {
        repainter: Repainter::new(ctx.clone()),
        viewport: ctx.viewport_id(),
    }))
}

/// Wakes the UI: asks for the next frame of `viewport`.
struct Repaint {
    repainter: Repainter,
    viewport: egui::ViewportId,
}

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.repainter.repaint_of(self.viewport);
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
