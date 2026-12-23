//! Waking the window from background work without keeping its [`egui::Context`] alive (BAS-20).
//!
//! egui has no weak context. A thread that holds a clone can be its last owner: then it frees the renderer
//! while the process exits, and the app crashes in the graphics driver on closing. So the two ends are apart:
//!
//! - [`RepaintOwner`], the UI's end, owns the context. Keep it beside the app and drop it on the UI thread.
//!   Every `ve_shell` or `ve_app` shell keeps one; a host without a shell keeps its own.
//! - [`Repainter`], the thread's end, finds the context through the owner. Once the last owner is gone it does
//!   nothing.
//!
//! All owners and repainters of one context share one slot, so a [`Repainter`] works whichever owner is there.
//! One used while the app draws without any owner logs a warning, and the wake is made up for when an owner comes.
//!
//! ```
//! use ve_basics::{Repainter, RepaintOwner};
//!
//! struct App {
//!     repaint: RepaintOwner,
//! }
//!
//! let ctx = egui::Context::default();
//! let app = App { repaint: RepaintOwner::new(&ctx) };
//! let repainter: Repainter = app.repaint.repainter();
//! let worker = std::thread::spawn(move || {
//!     // ... work, hand over the result, then:
//!     repainter.repaint();
//! });
//! # worker.join().unwrap();
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use egui::{Context, ViewportId};

/// Whether a context has owners, and the context while it does.
#[derive(Debug)]
enum Held {
    /// The app runs without an owner. `asked`: a wake came meanwhile, due when an owner comes.
    Unowned { asked: bool },
    /// `owners` of [`RepaintOwner`] keep the context.
    Owned { ctx: Context, owners: usize },
    /// The last owner went and no frame came since: the app is closing.
    Ended,
}

/// What the owners and repainters of one context share.
#[derive(Debug)]
struct Slot {
    held: Mutex<Held>,
    /// The missing owner was logged.
    warned: AtomicBool,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            held: Mutex::new(Held::Unowned { asked: false }),
            warned: AtomicBool::new(false),
        }
    }
}

impl Slot {
    /// The slot of `ctx`.
    fn of(ctx: &Context) -> Arc<Self> {
        Arc::clone(&ctx.plugin_or_default::<Slots>().lock().0)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        // Each change is one assignment, so a poisoned slot is still whole.
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Keeps the slot in its context: a plugin, since egui's memory can be reset while the app runs.
#[derive(Default)]
struct Slots(Arc<Slot>);

impl egui::Plugin for Slots {
    fn debug_name(&self) -> &'static str {
        "ve_basics::repaint"
    }

    fn on_begin_pass(&mut self, _ui: &mut egui::Ui) {
        let mut held = self.0.held();
        if matches!(*held, Held::Ended) {
            // The app draws on without an owner, so it is not closing.
            *held = Held::Unowned { asked: false };
        }
    }
}

/// The UI's end: while one lives, the [`Repainter`]s of its context wake the window.
///
/// Keep it in the app and drop it on the UI thread, outside egui's own closures such as `ctx.data_mut(..)`. Never
/// store it in the context itself, which then would keep itself alive.
#[derive(Debug)]
#[must_use = "the repainters of the context wake it only while this lives"]
pub struct RepaintOwner {
    slot: Arc<Slot>,
}

impl RepaintOwner {
    /// An owner of `ctx`, beside those it has.
    pub fn new(ctx: &Context) -> Self {
        let slot = Slot::of(ctx);
        let mut asked = false;
        {
            let mut held = slot.held();
            match &mut *held {
                Held::Owned { owners, .. } => *owners += 1,
                other => {
                    asked = matches!(other, Held::Unowned { asked: true });
                    *other = Held::Owned {
                        ctx: ctx.clone(),
                        owners: 1,
                    };
                }
            }
        }
        if asked {
            ctx.request_repaint();
        }
        Self { slot }
    }

    /// A thread's end of this context.
    pub fn repainter(&self) -> Repainter {
        Repainter {
            slot: Arc::clone(&self.slot),
        }
    }
}

impl Drop for RepaintOwner {
    fn drop(&mut self) {
        let last = {
            let mut held = self.slot.held();
            match &mut *held {
                Held::Owned { owners, .. } if *owners > 1 => {
                    *owners -= 1;
                    None
                }
                _ => Some(std::mem::replace(&mut *held, Held::Ended)),
            }
        };
        // Outside the lock: the context may end here, and with it whatever the app put into it.
        drop(last);
    }
}

/// A handle that requests a repaint of the app; clone it into background tasks (threads, tokio tasks) that
/// change what the UI shows. Cheap to clone, `Send + Sync`, needs no runtime.
///
/// It never keeps the [`Context`] alive. It wakes the window while a [`RepaintOwner`] of the context lives: every
/// shell has one, a host without a shell keeps its own.
#[derive(Clone, Debug)]
pub struct Repainter {
    slot: Arc<Slot>,
}

impl Repainter {
    /// A repainter for `ctx`; it finds the context's [`RepaintOwner`], also one made later.
    pub fn new(ctx: Context) -> Self {
        Self {
            slot: Slot::of(&ctx),
        }
    }

    /// Repaint as soon as possible.
    pub fn repaint(&self) {
        self.with_context(Context::request_repaint);
    }

    /// Repaint the window of `viewport` as soon as possible.
    pub fn repaint_of(&self, viewport: ViewportId) {
        self.with_context(|ctx| ctx.request_repaint_of(viewport));
    }

    /// Repaint within `after`, for polling at a steady rate without a busy loop.
    pub fn repaint_after(&self, after: Duration) {
        self.with_context(|ctx| ctx.request_repaint_after(after));
    }

    /// Whether a [`RepaintOwner`] of the context lives now; `false` means a repaint would not come. For a test of
    /// a host without a shell.
    pub fn has_owner(&self) -> bool {
        matches!(*self.slot.held(), Held::Owned { .. })
    }

    /// Runs `f` on the context, `None` without an owner. The owner's drop waits for `f`: keep it short, never keep a
    /// clone of the context, and use no owner or repainter of the same context in it.
    pub fn with_context<R>(&self, f: impl FnOnce(&Context) -> R) -> Option<R> {
        let mut held = self.slot.held();
        match &mut *held {
            // Under the lock, so this thread never owns the context.
            Held::Owned { ctx, .. } => return Some(f(ctx)),
            Held::Ended => return None,
            Held::Unowned { asked } => *asked = true,
        }
        drop(held);
        if !self.slot.warned.swap(true, Ordering::Relaxed) {
            log::warn!(
                "ve_basics: a Repainter woke a window whose context has no RepaintOwner, so no frame comes: keep \
                 `ve_basics::RepaintOwner::new(&ctx)` in the app (a ve_shell or ve_app shell has one)"
            );
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &Context) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear(); // nothing paints them
    }

    /// A context that settled: egui has no repaint of its own pending. With it, the wakes it was asked for.
    fn settled() -> (Context, Arc<Mutex<Vec<ViewportId>>>) {
        let ctx = Context::default();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        ctx.set_request_repaint_callback(move |info| {
            log.lock().expect("log").push(info.viewport_id);
        });
        for _ in 0..3 {
            frame(&ctx);
        }
        seen.lock().expect("log").clear();
        (ctx, seen)
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a native test of the thread's side; never built for wasm"
    )]
    fn a_thread_never_keeps_the_context() {
        let ctx = Context::default();
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));

        let owner = RepaintOwner::new(&ctx);
        let repainter = owner.repainter();
        let (closed, wait) = std::sync::mpsc::channel::<()>();
        let worker = std::thread::spawn(move || {
            repainter.repaint();
            wait.recv().expect("told");
            repainter.repaint();
            repainter.has_owner()
        });
        drop(ctx);
        assert!(context.upgrade().is_some(), "the owner keeps it");
        drop(owner);
        assert!(context.upgrade().is_none(), "the thread does not");
        closed.send(()).expect("the thread waits");
        assert!(!worker.join().expect("a wake after the end does nothing"));
    }

    #[test]
    fn a_repainter_wakes_through_any_owner() {
        let (ctx, seen) = settled();
        let repainter = Repainter::new(ctx.clone());
        let first = RepaintOwner::new(&ctx);
        let second = RepaintOwner::new(&ctx);
        drop(first);
        assert!(repainter.has_owner());
        let child = ViewportId::from_hash_of("child");
        repainter.repaint_of(child);
        assert_eq!(*seen.lock().expect("log"), [child]);
        drop(second);
        assert!(!repainter.has_owner());
    }

    #[test]
    fn a_wake_without_an_owner_is_reported_and_made_up_for() {
        let (ctx, seen) = settled();
        let repainter = Repainter::new(ctx.clone());
        repainter.repaint();
        assert!(repainter.slot.warned.load(Ordering::Relaxed));
        assert!(seen.lock().expect("log").is_empty());
        let _owner = RepaintOwner::new(&ctx);
        assert_eq!(*seen.lock().expect("log"), [ViewportId::ROOT]);
    }

    #[test]
    fn only_an_app_that_draws_on_reports_a_missing_owner() {
        let (ctx, _seen) = settled();
        let repainter = Repainter::new(ctx.clone());
        drop(RepaintOwner::new(&ctx));
        repainter.repaint();
        assert!(
            !repainter.slot.warned.load(Ordering::Relaxed),
            "it is closing"
        );
        frame(&ctx);
        repainter.repaint();
        assert!(repainter.slot.warned.load(Ordering::Relaxed));
    }

    #[test]
    fn an_owner_outlives_a_reset_of_the_memory() {
        let (ctx, _seen) = settled();
        let _owner = RepaintOwner::new(&ctx);
        ctx.memory_mut(|m| *m = egui::Memory::default());
        assert!(Repainter::new(ctx).has_owner());
    }
}
