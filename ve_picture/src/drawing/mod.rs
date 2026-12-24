//! One armed drawing for all windows of the app: it takes the person's next drag before the widgets see it.
//!
//! The state is one for the app ([`Drawing`]), the plugin of each context feeds it with that context's input
//! (`pen.rs`), and `state.rs` decides what an event means.

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use egui::{Context, Id};

use crate::{Outline, Tool};

mod pen;
mod state;

use pen::Pen;
use state::{Armed, State};

/// How long none of the app's windows may have the focus before an armed tool is given back, in seconds of egui's
/// clock. Going from one window of the app to another leaves such a gap.
pub const FOCUS_GRACE_SECS: f64 = 0.3;

/// A tool to arm, for [`arm_tool`].
#[derive(Clone, Debug)]
pub struct Arm {
    tool: Tool,
    hint: String,
    by: Option<Id>,
    before: Before,
}

impl Arm {
    /// `hint` stands at the top of each window until the person draws.
    pub fn new(tool: Tool, hint: impl Into<String>) -> Self {
        Self {
            tool,
            hint: hint.into(),
            by: None,
            before: Before(None),
        }
    }

    /// What in the app armed it, such as a timeline of which the tool is; told again in [`Ended`].
    #[must_use]
    pub fn by(mut self, by: Id) -> Self {
        self.by = Some(by);
        self
    }

    /// What the app had picked before, of the app's own type: [`GivenBack::before`] returns it.
    #[must_use]
    pub fn before(mut self, before: impl Any + Send + Sync) -> Self {
        self.before = Before(Some(Arc::new(before)));
        self
    }
}

/// What the app had before, of its own type.
#[derive(Clone)]
struct Before(Option<Arc<dyn Any + Send + Sync>>);

impl fmt::Debug for Before {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_some() { "Some(..)" } else { "None" })
    }
}

/// How an armed tool ended.
#[derive(Clone, Debug)]
pub enum Ended {
    /// The person drew. Told in the context of the window it was drawn in.
    Drawn(Drawn),
    /// The person did not draw. Told in the context the tool was armed in.
    GivenBack(GivenBack),
}

/// A finished drawing: its tool, window and path are in the outline.
#[derive(Clone, Debug)]
pub struct Drawn {
    /// What was drawn.
    pub outline: Outline,
    /// What armed the tool ([`Arm::by`]).
    pub by: Option<Id>,
}

/// A tool given back without a drawing.
#[derive(Clone, Debug)]
pub struct GivenBack {
    /// The tool.
    pub tool: Tool,
    /// What armed it ([`Arm::by`]).
    pub by: Option<Id>,
    /// Why it was given back.
    pub why: Reason,
    before: Before,
}

impl GivenBack {
    /// What the app had before ([`Arm::before`]); `None` when it told nothing or something of another type.
    pub fn before<T: Any + Clone>(&self) -> Option<T> {
        self.before.0.as_ref()?.downcast_ref::<T>().cloned()
    }
}

/// Why a tool was given back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The person pressed Esc.
    Escape,
    /// The person clicked without a drag.
    Click,
    /// The app lost the focus, or the window that was drawn in lost it or closed.
    Focus,
    /// The app asked for it ([`give_tool_back`]).
    App,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

/// The armed drawing of an app, shared by its windows; cheap to clone, any thread may hold one.
///
/// Windows on one [`Context`] share it by themselves. An app with a context per window makes one and joins each
/// context to it: then a tool armed in one window takes a drag in any of them.
#[derive(Clone, Default)]
pub struct Drawing(Arc<Mutex<State>>);

impl Drawing {
    /// Joins the windows of `ctx`, until that context ends. `wake` asks for a frame of them from any thread; it must
    /// not keep the context alive.
    pub fn join(&self, ctx: &Context, wake: impl Fn() + Send + Sync + 'static) {
        let seat = Seat::new(self.clone(), Some(Arc::new(wake)));
        let old = with_pen(ctx, |pen| std::mem::replace(&mut pen.seat, seat));
        // it may wake the windows it shared the old drawing with
        drop(old);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing of the app runs under this lock, so a panic leaves whole data.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Drawing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Drawing").finish_non_exhaustive()
    }
}

/// A context's place in a [`Drawing`]; dropped with the context.
struct Seat {
    drawing: Drawing,
    number: u64,
}

impl Seat {
    fn new(drawing: Drawing, wake: Option<Wake>) -> Self {
        let number = drawing.state().join(wake);
        Self { drawing, number }
    }

    /// Asks the other contexts for a frame. Never under the lock: a wake is the app's code.
    fn wake_others(&self) {
        let wakes = self.drawing.state().wakes_but(self.number);
        for wake in wakes {
            wake();
        }
    }
}

impl Default for Seat {
    fn default() -> Self {
        Self::new(Drawing::default(), None)
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let is_changed = self.drawing.state().leave(self.number);
        if is_changed {
            self.wake_others();
        }
    }
}

/// Arms a tool: it takes the next drag in any window of the app, before the widgets under it see it, and draws once.
/// Nothing is pressed meanwhile, an open menu stays open and the keyboard focus stays where it is.
///
/// Esc, a click without a drag or the loss of the focus gives it back. [`tool_ended`] tells either. A tool armed
/// in place of another keeps what the app had before the first.
pub fn arm_tool(ctx: &Context, arm: Arm) {
    with_pen(ctx, |pen| {
        let number = pen.seat.number;
        pen.seat.drawing.state().arm(number, arm);
    });
    repaint_all(ctx);
}

/// The tool that is armed, or drawing, now.
pub fn armed_tool(ctx: &Context) -> Option<Tool> {
    look(ctx, |pen| {
        pen.seat.drawing.state().armed.as_ref().map(Armed::tool)
    })
}

/// Gives the armed tool back for the app, with [`Reason::App`]; `None` when none is armed.
pub fn give_tool_back(ctx: &Context) -> Option<GivenBack> {
    let given = look(ctx, |pen| pen.seat.drawing.state().take_back(Reason::App))?;
    repaint_all(ctx);
    Some(given)
}

/// How the armed tool ended, once. Ask every frame of every window, also after a tool that another part armed.
///
/// The line is off the screen already, so [`crate::take`] right after it gives the window without it.
pub fn tool_ended(ctx: &Context) -> Option<Ended> {
    look(ctx, |pen| {
        pen.seat.drawing.state().take_ended(pen.seat.number)
    })
}

/// Runs `with` on the pen of `ctx`, which gets one if it has none.
fn with_pen<T>(ctx: &Context, with: impl FnOnce(&mut Pen) -> T) -> T {
    with(&mut ctx.plugin_or_default::<Pen>().lock())
}

/// Runs `with` on the pen of `ctx`; one without a pen has nothing armed.
fn look<T>(ctx: &Context, with: impl FnOnce(&mut Pen) -> Option<T>) -> Option<T> {
    ctx.with_plugin(with).flatten()
}

fn repaint_all(ctx: &Context) {
    let windows = ctx.input(|i| i.raw.viewports.clone());
    pen::repaint(ctx, windows.keys());
    with_pen(ctx, |pen| pen.seat.wake_others());
}
