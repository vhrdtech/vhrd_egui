//! The warm gate: while a return warms (OS-9), the parts of the app are drawn one by one while the frame stays under
//! its budget, at least one new part a frame; the rest keep their frame and show a muted "Coming back…" body.
//! The gate lives in the egui context, so a part asks it through [`part`] wherever it is drawn.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};

use egui::{Id, Ui};
use ve_basics::perf::Clock;
use ve_theme::UiExt;

/// What a waiting part shows.
pub const COMING_BACK: &str = "Coming back…";
/// Its tooltip.
const COMING_BACK_WHY: &str = "Drawn once a frame has room: the app is coming back from being hidden or swapped out, \
     and its parts are drawn one by one so the window answers at once";

/// The gate's state, one per egui context.
struct Gate {
    clock: Arc<dyn Clock>,
    /// The return warms: parts not warm yet wait for room.
    warming: bool,
    /// When this frame began, on the clock.
    frame_start_ns: u64,
    /// The frame's budget; `None`: every part is drawn.
    budget_ns: Option<u64>,
    /// The parts drawn since the warming started: drawn every frame from then on.
    warm: HashSet<Id>,
    /// A part not warm before was drawn this frame.
    took_new: bool,
    /// Parts that waited this frame.
    held_back: usize,
    /// A part asked this frame.
    asked: bool,
}

/// The handle kept in the egui context and by the guard; clones share the gate.
#[derive(Clone)]
pub(crate) struct Warm(Arc<Mutex<Gate>>);

impl Warm {
    /// A gate on `clock`, drawing everything until a warming starts.
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        Self(Arc::new(Mutex::new(Gate {
            clock,
            warming: false,
            frame_start_ns: 0,
            budget_ns: None,
            warm: HashSet::new(),
            took_new: false,
            held_back: 0,
            asked: false,
        })))
    }

    fn lock(&self) -> MutexGuard<'_, Gate> {
        self.0
            .lock()
            .expect("the warm gate's lock is held for a few loads, never across a panic")
    }

    /// Put the gate into `ctx`, where [`part`] finds it.
    pub(crate) fn install(&self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(gate_id(), self.clone()));
    }

    /// Put the gate into `ctx` as [`Self::install`] does; returns the gate that was there.
    pub(crate) fn swap_in(&self, ctx: &egui::Context) -> Option<Self> {
        crate::scope::swap_temp(ctx, gate_id(), self.clone())
    }

    /// Put `gate` back into `ctx`, or take this one out where there was none.
    pub(crate) fn restore(ctx: &egui::Context, gate: Option<Self>) {
        ctx.data_mut(|d| match gate {
            Some(gate) => {
                d.insert_temp(gate_id(), gate);
            }
            None => {
                d.remove::<Self>(gate_id());
            }
        });
    }

    /// The clock the frame's time is read on.
    pub(crate) fn set_clock(&self, clock: Arc<dyn Clock>) {
        self.lock().clock = clock;
    }

    /// Now, on the gate's clock.
    pub(crate) fn now_ns(&self) -> u64 {
        self.lock().clock.now_ns()
    }

    /// The parts that waited in the last frame drawn; `None` when no part asked since the last call.
    pub(crate) fn take_held_back(&self) -> Option<usize> {
        let mut g = self.lock();
        let asked = std::mem::take(&mut g.asked);
        let held = std::mem::take(&mut g.held_back);
        asked.then_some(held)
    }

    /// A frame begins at `now_ns`, `warming` with `budget` (`None`: no limit) or full.
    pub(crate) fn begin(&self, now_ns: u64, warming: bool, budget: Option<std::time::Duration>) {
        let mut g = self.lock();
        g.frame_start_ns = now_ns;
        g.took_new = false;
        g.held_back = 0;
        g.asked = false;
        if !warming || !g.warming {
            g.warm.clear();
        }
        g.warming = warming;
        g.budget_ns = budget.map(|b| u64::try_from(b.as_nanos()).unwrap_or(u64::MAX));
    }

    /// The parts warm so far in this warming.
    pub(crate) fn warm_parts(&self) -> usize {
        self.lock().warm.len()
    }

    /// Whether the part `id` is drawn this frame.
    fn admit(&self, id: Id) -> bool {
        let mut g = self.lock();
        g.asked = true;
        if !g.warming || g.warm.contains(&id) {
            return true;
        }
        // One new part a frame whatever the time, so a warming moves on also while the warm parts fill the budget.
        let elapsed_ns = g.clock.now_ns().saturating_sub(g.frame_start_ns);
        let room = !g.took_new || g.budget_ns.is_none_or(|b| elapsed_ns < b);
        if room {
            g.took_new = true;
            g.warm.insert(id);
        } else {
            g.held_back += 1;
        }
        room
    }
}

fn gate_id() -> Id {
    Id::unique("ve_shell::resume::warm")
}

/// Draw the part `id` with `add`, unless the app is coming back and this frame has no room left for a part not
/// drawn since: then the part shows a muted "Coming back…" in its place and the next frame tries again. Parts
/// are the units a frame holds back, so the chrome around them (a widget's frame, its header) stays drawn.
///
/// Without a [`super::ResumeGuard`] or the shell in the context, `add` runs.
pub fn part<R>(ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let gate = ui.ctx().data(|d| d.get_temp::<Warm>(gate_id()));
    if gate.is_none_or(|g| g.admit(id)) {
        return Some(add(ui));
    }
    coming_back(ui);
    ui.ctx().request_repaint();
    None
}

/// The muted body of a part that waits.
fn coming_back(ui: &mut Ui) {
    ui.centered_and_justified(|ui| {
        ui.muted_label(COMING_BACK).on_hover_text(COMING_BACK_WHY);
    });
}
