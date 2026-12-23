//! A worker publishes a snapshot, `ui()` takes it each frame (BAS-12).
//!
//! The UI thread must come back fast, also after the PC swapped the app out (UX guide §9, "comes back fast"). So
//! the work happens elsewhere: a worker owns the big data, prepares the compact view the screen needs and
//! [`publish`](Publisher::publish)es it; `ui()` [`take`](Reader::take)s the latest one and only draws it. Neither
//! side waits for the other: the lock is held to swap or clone one [`Arc`], never while a view is built or drawn.
//!
//! The helper starts no thread, so it also builds for the web. The worker is the caller's: a thread natively, a
//! task or a message handler in a browser.
//!
//! ```
//! use ve_basics::snapshot;
//!
//! /// What the panel shows, prepared by the worker: not the log it was made from.
//! struct LogView {
//!     total: usize,
//!     last_errors: Vec<String>,
//! }
//!
//! let ctx = egui::Context::default();
//! let (out, view) = snapshot::channel::<LogView>(&ctx);
//!
//! let worker = std::thread::spawn(move || {
//!     let log = ["ok", "error: no device", "ok"]; // big and slow in a real app
//!     let last_errors = log.iter().filter(|l| l.starts_with("error")).map(|l| l.to_string()).collect();
//!     out.publish(LogView { total: log.len(), last_errors }); // wakes the UI
//! });
//! # worker.join().unwrap();
//!
//! // Each frame, in ui():
//! # egui::__run_test_ui(|ui| {
//! match view.take(ui.ctx()) {
//!     Some(v) => ui.label(format!("{} lines, {} errors", v.total, v.last_errors.len())),
//!     None if view.is_closed() => ui.label("The log reader stopped before its first result."),
//!     None => ui.label("Reading the log…"),
//! };
//! # });
//! assert_eq!(view.take(&ctx).map(|v| v.total), Some(3));
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::{RepaintOwner, Repainter};

/// A worker's end and a UI's end of one snapshot, empty until the first [`Publisher::publish`]. `ctx` is woken
/// by each publish.
pub fn channel<T>(ctx: &egui::Context) -> (Publisher<T>, Reader<T>) {
    let shared = Arc::new(Shared {
        slot: Mutex::new(Slot {
            value: None,
            viewport: egui::ViewportId::ROOT,
        }),
        publisher_gone: AtomicBool::new(false),
    });
    let owner = RepaintOwner::new(ctx);
    let publisher = Publisher {
        shared: Arc::clone(&shared),
        repainter: owner.repainter(),
    };
    let reader = Reader {
        shared,
        _owner: owner,
    };
    (publisher, reader)
}

struct Shared<T> {
    slot: Mutex<Slot<T>>,
    publisher_gone: AtomicBool,
}

struct Slot<T> {
    value: Option<Arc<T>>,
    /// Where the reader last drew, so a window of its own is the one woken.
    viewport: egui::ViewportId,
}

impl<T> Shared<T> {
    fn slot(&self) -> MutexGuard<'_, Slot<T>> {
        // Nothing that can panic runs under the lock, so a poisoned slot is still whole.
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The worker's end of [`channel`]. Dropping it, also by a panic's unwinding, wakes the UI and sets
/// [`Reader::is_closed`].
pub struct Publisher<T> {
    shared: Arc<Shared<T>>,
    repainter: Repainter,
}

impl<T> Publisher<T> {
    /// Replace the snapshot and wake the UI. Returns `false` once the [`Reader`] is gone: the worker can stop.
    ///
    /// The replaced snapshot is freed here, on the worker, unless a frame still holds it. Each call asks for a
    /// frame: publish when the view changed, at the rate the screen should follow, not at the rate data arrives.
    pub fn publish(&self, value: impl Into<Arc<T>>) -> bool {
        if self.is_closed() {
            return false;
        }
        let value = value.into();
        let (replaced, viewport) = {
            let mut slot = self.shared.slot();
            (slot.value.replace(value), slot.viewport)
        };
        drop(replaced);
        self.repainter.repaint_of(viewport);
        true
    }

    /// Whether the [`Reader`] is gone, for a worker with nothing to publish right now.
    pub fn is_closed(&self) -> bool {
        Arc::strong_count(&self.shared) == 1
    }
}

impl<T> Drop for Publisher<T> {
    fn drop(&mut self) {
        self.shared.publisher_gone.store(true, Ordering::Release);
        if self.is_closed() {
            return; // nobody is left to look
        }
        let viewport = self.shared.slot().viewport;
        self.repainter.repaint_of(viewport);
    }
}

/// The UI's end of [`channel`]; it owns the context for the worker's wakes, so drop it on the UI thread.
pub struct Reader<T> {
    shared: Arc<Shared<T>>,
    _owner: RepaintOwner,
}

impl<T> Reader<T> {
    /// The latest snapshot, `None` before the first one. Call it each frame and drop the [`Arc`] with the frame:
    /// then the worker frees old snapshots, not the UI thread. Later publishes wake the viewport of `ctx`.
    pub fn take(&self, ctx: &egui::Context) -> Option<Arc<T>> {
        let viewport = ctx.viewport_id();
        let mut slot = self.shared.slot();
        slot.viewport = viewport;
        slot.value.clone()
    }

    /// Whether the [`Publisher`] is gone: no newer snapshot will come. Say so on screen when the worker was meant
    /// to keep running.
    pub fn is_closed(&self) -> bool {
        self.shared.publisher_gone.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The viewports `ctx` was asked to repaint, in order.
    fn wakes(ctx: &egui::Context) -> Arc<Mutex<Vec<egui::ViewportId>>> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        ctx.set_request_repaint_callback(move |info| {
            log.lock().expect("log").push(info.viewport_id);
        });
        seen
    }

    fn frame(ctx: &egui::Context, input: egui::RawInput, mut body: impl FnMut()) {
        let mut out = ctx.run_ui(input, |_| body());
        out.textures_delta.clear(); // nothing paints them
    }

    #[test]
    fn take_gives_the_latest_snapshot_again_and_again() {
        let ctx = egui::Context::default();
        let (out, view) = channel::<u32>(&ctx);
        assert_eq!(view.take(&ctx), None);
        assert!(out.publish(1));
        assert!(out.publish(2));
        assert_eq!(view.take(&ctx).as_deref(), Some(&2));
        assert_eq!(view.take(&ctx).as_deref(), Some(&2));
    }

    #[test]
    fn publish_takes_an_arc_without_copying_it() {
        let ctx = egui::Context::default();
        let (out, view) = channel::<Vec<u8>>(&ctx);
        let rows = Arc::new(vec![1, 2, 3]);
        out.publish(Arc::clone(&rows));
        assert!(Arc::ptr_eq(&view.take(&ctx).expect("published"), &rows));
    }

    #[test]
    fn a_replaced_snapshot_is_freed_by_the_publisher() {
        let ctx = egui::Context::default();
        let (out, view) = channel::<u32>(&ctx);
        out.publish(1);
        let first = Arc::downgrade(&view.take(&ctx).expect("published"));
        out.publish(2);
        assert!(first.upgrade().is_none(), "nothing keeps the old one");
    }

    #[test]
    fn publish_wakes_the_viewport_that_last_took() {
        let ctx = egui::Context::default();
        let seen = wakes(&ctx);
        let (out, _view) = channel::<u32>(&ctx);
        out.publish(1);
        assert_eq!(
            seen.lock().expect("log").last(),
            Some(&egui::ViewportId::ROOT)
        );

        let (out, view) = channel::<u32>(&ctx);
        let child = egui::ViewportId::from_hash_of("child");
        // Enough frames in the child window that egui has no repaint of its own pending there.
        for _ in 0..3 {
            let mut input = egui::RawInput {
                viewport_id: child,
                ..Default::default()
            };
            input.viewports.insert(child, Default::default());
            frame(&ctx, input, || {
                view.take(&ctx);
            });
        }
        seen.lock().expect("log").clear();
        out.publish(2);
        assert_eq!(*seen.lock().expect("log"), vec![child]);
    }

    #[test]
    fn a_dropped_publisher_closes_the_reader_and_wakes_it() {
        let ctx = egui::Context::default();
        let seen = wakes(&ctx);
        let (out, view) = channel::<u32>(&ctx);
        out.publish(7);
        assert!(!view.is_closed());
        // egui calls the wake once per pending repaint: run the frames the publish asked for.
        for _ in 0..3 {
            frame(&ctx, Default::default(), || {});
        }
        seen.lock().expect("log").clear();
        drop(out);
        assert!(view.is_closed());
        assert_eq!(view.take(&ctx).as_deref(), Some(&7), "the last one stays");
        assert_eq!(seen.lock().expect("log").len(), 1);
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a native test of the worker side; never built for wasm"
    )]
    fn a_panicking_worker_closes_the_reader() {
        let ctx = egui::Context::default();
        let (out, view) = channel::<u32>(&ctx);
        let worker = std::thread::spawn(move || {
            out.publish(1);
            panic!("the worker fails on purpose");
        });
        assert!(worker.join().is_err());
        assert!(view.is_closed());
        assert_eq!(view.take(&ctx).as_deref(), Some(&1));
    }

    #[test]
    fn the_publisher_never_keeps_the_context() {
        let ctx = egui::Context::default();
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
        let (out, view) = channel::<u32>(&ctx);
        out.publish(1);
        drop((ctx, view));
        assert!(context.upgrade().is_none());
        assert!(!out.publish(2));
    }

    #[test]
    fn a_dropped_reader_stops_the_publisher() {
        let ctx = egui::Context::default();
        let (out, view) = channel::<u32>(&ctx);
        assert!(!out.is_closed());
        drop(view);
        assert!(out.is_closed());
        assert!(!out.publish(1));
    }
}
