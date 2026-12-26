//! The OS windows of a dock when each runs by itself (FRM-26): a [`Dock`] per window, and what they share.
//!
//! [`Dock::share`] splits a dock: it keeps the main window's widgets and leaves the others for their windows. Each of
//! those takes a dock of its own ([`DockWindows::dock`]), on its own thread and egui context. A widget that moves is
//! taken out of one dock and left here for the other, connections and caches included; no window waits for another.
//!
//! What a host does per pass, in every window:
//! 1. [`Dock::receive`] at the start: the widgets that arrived;
//! 2. draw, and hand the picks to [`Dock::apply`]: on [`crate::Applied::Opened`] open that window;
//! 3. [`Dock::publish`] at the end: what the others may know of the widgets here.
//!
//! A window with nothing left in it calls [`Dock::leave`] and closes.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::dock::{Dock, Slot, SlotId};
use crate::remote::{Machine, Parcel, Remote};
use crate::state::{FrameState, Placement, ViewportSlot};

/// A widget of a shared dock, as the other windows know it.
#[derive(Clone, Debug, PartialEq)]
pub struct Resident {
    pub id: SlotId,
    pub placement: Placement,
    pub title: String,
    /// Whether the widget would close when asked to, else it is busy.
    pub is_closeable: bool,
}

/// Wakes the window whose dock was left something.
type Wake = Arc<dyn Fn() + Send + Sync>;

/// What waits for one window, and what it told of itself.
struct Post<W> {
    arrived: Vec<Slot<W>>,
    residents: Vec<Resident>,
    /// The widget the window is for alone.
    alone: Option<SlotId>,
    /// The widget to bring to the front there.
    front: Option<SlotId>,
    /// Every widget is wanted back in the main window.
    is_recalled: bool,
    wake: Option<Wake>,
}

impl<W> Default for Post<W> {
    fn default() -> Self {
        Self {
            arrived: Vec::new(),
            residents: Vec::new(),
            alone: None,
            front: None,
            is_recalled: false,
            wake: None,
        }
    }
}

/// A copy on its way to another machine; the main window has the way there.
enum Dispatch {
    Asked { machine: String, parcel: Parcel },
    Answered(Result<(), String>),
}

struct Shared<W> {
    scope: String,
    next_id: u64,
    /// The main window's from the start, another's from the first widget sent there until it leaves.
    posts: BTreeMap<ViewportSlot, Post<W>>,
    /// At most one per widget.
    dispatches: BTreeMap<SlotId, Dispatch>,
    machines: Option<Vec<Machine>>,
    is_closed: bool,
}

impl<W> Shared<W> {
    /// Leaves `slot` for the window it names, a new one under that number when there is none; with `opens` for a new one
    /// in any case.
    fn leave_for(&mut self, mut slot: Slot<W>, opens: bool) -> Sent {
        let place = &mut slot.frame.placement;
        // Another window may have taken the number since the pick.
        if opens && self.posts.contains_key(&place.viewport) {
            place.viewport = self.fresh();
        }
        let is_new = !self.posts.contains_key(&place.viewport);
        let viewport = place.viewport;
        let post = self.posts.entry(viewport).or_default();
        if place.alone {
            post.alone = Some(slot.id);
        }
        post.arrived.push(slot);
        Sent {
            viewport,
            is_new,
            wake: post.wake.clone(),
        }
    }

    fn fresh(&self) -> ViewportSlot {
        ViewportSlot(self.posts.keys().last().map_or(0, |v| v.0) + 1)
    }
}

/// Where a widget went.
pub(crate) struct Sent {
    pub(crate) viewport: ViewportSlot,
    /// The window is to be opened.
    pub(crate) is_new: bool,
    wake: Option<Wake>,
}

impl Sent {
    /// Outside the lock: the wake is the host's code.
    fn wake(self) -> Self {
        if let Some(wake) = &self.wake {
            wake();
        }
        self
    }
}

/// What the windows of one dock share. Every method takes a short lock and waits for no window.
pub struct DockWindows<W>(Arc<Mutex<Shared<W>>>);

impl<W> Clone for DockWindows<W> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<W> std::fmt::Debug for DockWindows<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let shared = self.lock();
        f.debug_struct("DockWindows")
            .field("scope", &shared.scope)
            .field("windows", &shared.posts.keys())
            .field("is_closed", &shared.is_closed)
            .finish_non_exhaustive()
    }
}

impl<W> DockWindows<W> {
    pub(crate) fn new(scope: String, next_id: u64) -> Self {
        Self(Arc::new(Mutex::new(Shared {
            scope,
            next_id,
            posts: BTreeMap::from([(ViewportSlot::MAIN, Post::default())]),
            dispatches: BTreeMap::new(),
            machines: None,
            is_closed: false,
        })))
    }

    /// Leaves each of `slots` for the window it names, under that number. Returns the windows that are new.
    pub(crate) fn spread(&self, slots: Vec<Slot<W>>) -> Vec<ViewportSlot> {
        let (mut opened, mut wakes) = (Vec::new(), Vec::new());
        {
            let mut shared = self.lock();
            for slot in slots {
                let viewport = slot.frame.placement.viewport;
                shared.posts.entry(viewport).or_insert_with(|| {
                    opened.push(viewport);
                    Post::default()
                });
                wakes.extend(shared.leave_for(slot, false).wake);
            }
        }
        for wake in wakes {
            wake();
        }
        opened.sort();
        opened
    }

    /// Under the lock a host's code only reads ([`Self::in_transit`]), so a poisoned one still holds whole data.
    fn lock(&self) -> MutexGuard<'_, Shared<W>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The dock of the window `viewport`, empty until its first [`Dock::receive`]. One per window.
    pub fn dock(&self, viewport: ViewportSlot) -> Dock<W> {
        Dock::of_window(self.clone(), viewport, self.lock().scope.clone())
    }

    /// Every window with widgets or widgets on the way, the main one first.
    pub fn viewports(&self) -> Vec<ViewportSlot> {
        self.lock().posts.keys().copied().collect()
    }

    /// The widget the window `viewport` is for alone ([`Placement::alone`]).
    pub fn alone_in(&self, viewport: ViewportSlot) -> Option<SlotId> {
        self.lock().posts.get(&viewport)?.alone
    }

    /// The widgets of every window but `here`, as those last told ([`Dock::publish`]).
    pub fn elsewhere(&self, here: ViewportSlot) -> Vec<Resident> {
        let shared = self.lock();
        let others = shared.posts.iter().filter(|(v, _)| **v != here);
        others.flat_map(|(_, p)| p.residents.clone()).collect()
    }

    /// Reads the widgets on the way to a window: in no dock now, so a save adds them.
    pub fn in_transit<R>(&self, mut read: impl FnMut(&Slot<W>) -> R) -> Vec<R> {
        let shared = self.lock();
        let slots = shared.posts.values().flat_map(|p| &p.arrived);
        slots.map(&mut read).collect()
    }

    /// Sets how the window `viewport` is woken when something is left for it.
    pub fn set_wake(&self, viewport: ViewportSlot, wake: impl Fn() + Send + Sync + 'static) {
        if let Some(post) = self.lock().posts.get_mut(&viewport) {
            post.wake = Some(Arc::new(wake));
        }
    }

    /// Asks the window of the widget `id` to bring it to the front ([`Dock::take_front`]). Returns that window.
    pub fn bring_to_front(&self, id: SlotId) -> Option<ViewportSlot> {
        let (viewport, wake) = {
            let mut shared = self.lock();
            let (viewport, post) = shared.posts.iter_mut().find(|(_, p)| {
                p.residents.iter().any(|r| r.id == id) || p.arrived.iter().any(|s| s.id == id)
            })?;
            post.front = Some(id);
            (*viewport, post.wake.clone())
        };
        if let Some(wake) = wake {
            wake();
        }
        Some(viewport)
    }

    /// Closes every window but the main one, with the widgets in them and on the way: the dock is given up.
    pub fn close(&self) {
        let (dropped, wakes) = {
            let mut shared = self.lock();
            shared.is_closed = true;
            let posts = shared.posts.values_mut();
            let taken: Vec<_> = posts
                .map(|p| {
                    p.residents.clear();
                    (std::mem::take(&mut p.arrived), p.wake.clone())
                })
                .collect();
            taken.into_iter().unzip::<_, _, Vec<_>, Vec<_>>()
        };
        drop(dropped);
        for wake in wakes.into_iter().flatten() {
            wake();
        }
    }

    /// Whether [`Self::close`] was called: a window then drops its widgets and closes.
    pub fn is_closed(&self) -> bool {
        self.lock().is_closed
    }

    /// Takes back what was left for a window that ended without [`Dock::leave`]: it goes to the main grid.
    pub fn reclaim(&self, viewport: ViewportSlot) {
        if viewport.is_main() {
            return;
        }
        let mut shared = self.lock();
        let Some(post) = shared.posts.remove(&viewport) else {
            return;
        };
        for mut slot in post.arrived {
            slot.frame.placement = Placement::default();
            shared.leave_for(slot, false);
        }
    }

    /// Asks the main window to send a copy of the widget `id` to `machine`. The answer comes to the widget's window
    /// ([`Dock::take_answers`]); until then a second ask for the same widget is dropped.
    pub fn dispatch(&self, id: SlotId, machine: String, parcel: Parcel) {
        let wake = {
            let mut shared = self.lock();
            shared
                .dispatches
                .entry(id)
                .or_insert(Dispatch::Asked { machine, parcel });
            let main = shared.posts.get(&ViewportSlot::MAIN);
            main.and_then(|p| p.wake.clone())
        };
        if let Some(wake) = wake {
            wake();
        }
    }

    /// The main window's part of [`Self::dispatch`], each pass: tells the other windows the machines, and sends what
    /// they asked to send.
    pub fn serve_remote(&self, mut remote: Option<&mut (dyn Remote + 'static)>) {
        let machines = remote.as_deref().map(Remote::machines);
        let asked: Vec<_> = {
            let mut shared = self.lock();
            shared.machines = machines;
            let all = std::mem::take(&mut shared.dispatches);
            let (asked, answered) = all
                .into_iter()
                .partition(|(_, d)| matches!(d, Dispatch::Asked { .. }));
            shared.dispatches = answered;
            asked.into_iter().collect()
        };
        for (id, dispatch) in asked {
            let Dispatch::Asked { machine, parcel } = dispatch else {
                continue;
            };
            let answer = match remote.as_deref_mut() {
                Some(remote) => remote.send(&machine, parcel),
                None => Err(crate::NO_REMOTE.to_owned()),
            };
            let wake = {
                let mut shared = self.lock();
                shared.dispatches.insert(id, Dispatch::Answered(answer));
                let post = shared
                    .posts
                    .values()
                    .find(|p| p.residents.iter().any(|r| r.id == id));
                post.and_then(|p| p.wake.clone())
            };
            if let Some(wake) = wake {
                wake();
            }
        }
    }

    /// Leaves `widget` in the window of the widget `beside`, in its grid. Returns the new widget's id; gives `widget` back
    /// when `beside` is in no other window's grid.
    pub fn add_beside(&self, beside: SlotId, widget: W) -> Result<SlotId, W> {
        let sent = {
            let mut shared = self.lock();
            let grids = shared.posts.iter().filter(|(v, _)| !v.is_main());
            let is_there =
                |r: &Resident| r.id == beside && !r.placement.floating && !r.placement.alone;
            let viewport = grids
                .filter(|(_, p)| p.residents.iter().any(is_there))
                .map(|(v, _)| *v)
                .next();
            let Some(viewport) = viewport.filter(|_| !shared.is_closed) else {
                return Err(widget);
            };
            let id = SlotId(shared.next_id);
            shared.next_id += 1;
            let mut frame = FrameState::default();
            frame.placement.viewport = viewport;
            (id, shared.leave_for(Slot::new(id, widget, frame), false))
        };
        sent.1.wake();
        Ok(sent.0)
    }

    pub(crate) fn machines(&self) -> Option<Vec<Machine>> {
        self.lock().machines.clone()
    }

    pub(crate) fn next_id(&self) -> SlotId {
        let mut shared = self.lock();
        let id = SlotId(shared.next_id);
        shared.next_id += 1;
        id
    }

    /// Leaves `slot` for the window it names, or (`opens`) for a new one. A closed dock drops it.
    pub(crate) fn send(&self, slot: Slot<W>, opens: bool) -> Option<Sent> {
        let mut shared = self.lock();
        if shared.is_closed {
            drop(shared);
            drop(slot);
            return None;
        }
        let sent = shared.leave_for(slot, opens);
        drop(shared);
        Some(sent.wake())
    }

    /// What waits for `viewport`, and whether its widgets are recalled.
    pub(crate) fn take(&self, viewport: ViewportSlot) -> (Vec<Slot<W>>, bool) {
        let mut shared = self.lock();
        match shared.posts.get_mut(&viewport) {
            Some(post) => (
                std::mem::take(&mut post.arrived),
                std::mem::take(&mut post.is_recalled),
            ),
            None => (Vec::new(), false),
        }
    }

    pub(crate) fn recall(&self, viewport: ViewportSlot) {
        let wake = {
            let mut shared = self.lock();
            let Some(post) = shared.posts.get_mut(&viewport) else {
                return;
            };
            post.is_recalled = true;
            post.wake.clone()
        };
        if let Some(wake) = wake {
            wake();
        }
    }

    pub(crate) fn take_front(&self, viewport: ViewportSlot) -> Option<SlotId> {
        self.lock().posts.get_mut(&viewport)?.front.take()
    }

    /// Whether `residents` is news.
    pub(crate) fn publish(&self, viewport: ViewportSlot, residents: Vec<Resident>) -> bool {
        let mut shared = self.lock();
        if shared.is_closed {
            return false;
        }
        match shared.posts.get_mut(&viewport) {
            Some(post) if post.residents != residents => {
                post.residents = residents;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn take_answers(&self, ids: &[SlotId]) -> Vec<(SlotId, Result<(), String>)> {
        let mut shared = self.lock();
        let mut answers = Vec::new();
        for id in ids {
            match shared.dispatches.remove(id) {
                Some(Dispatch::Answered(answer)) => answers.push((*id, answer)),
                Some(asked) => {
                    shared.dispatches.insert(*id, asked);
                }
                None => {}
            }
        }
        answers
    }

    /// Ends the window `viewport` unless something was just left for it.
    pub(crate) fn leave(&self, viewport: ViewportSlot) -> bool {
        let mut shared = self.lock();
        match shared.posts.get(&viewport) {
            Some(post) if !post.arrived.is_empty() => false,
            _ => {
                shared.posts.remove(&viewport);
                true
            }
        }
    }

    /// The frame state of the widget on its way to be alone in `viewport`.
    pub(crate) fn arriving_alone(&self, viewport: ViewportSlot) -> Option<crate::FrameState> {
        let shared = self.lock();
        let post = shared.posts.get(&viewport)?;
        let id = post.alone?;
        post.arrived.iter().find(|s| s.id == id).map(|s| s.frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Applied, FrameAction, ViewportTarget};

    const MAIN: ViewportSlot = ViewportSlot::MAIN;

    fn send_to(window: ViewportTarget) -> FrameAction {
        FrameAction::SendToViewport(window)
    }

    fn publish(dock: &mut Dock<String>) {
        dock.publish(|w| (w.clone(), true));
    }

    /// A shared dock with the widget "a", sent to a window of its own.
    fn two_windows() -> (Dock<String>, Dock<String>, SlotId) {
        let mut main = Dock::new();
        let a = main.add("a".to_owned());
        main.share();
        let Applied::Opened(viewport) = main.apply(a, send_to(ViewportTarget::New)) else {
            panic!("a new window is the host's to open");
        };
        let mut other = main.windows().expect("shared").dock(viewport);
        assert_eq!(other.receive(), [a]);
        (main, other, a)
    }

    #[test]
    fn a_widget_goes_to_another_window_and_back_under_its_id() {
        let (mut main, mut other, a) = two_windows();
        assert!(main.is_empty());
        assert_eq!(other.ids(other.here(), false), [a]);
        assert_eq!(
            other.apply(a, send_to(ViewportTarget::Existing(MAIN))),
            Applied::Moved
        );
        assert!(
            other.is_empty() && other.leave(),
            "nothing holds the window"
        );
        assert_eq!(main.receive(), [a]);
        assert_eq!(main.get(a).map(|s| s.widget.as_str()), Some("a"));
        assert_eq!(main.viewports(), [MAIN]);
    }

    #[test]
    fn a_widget_on_its_way_is_seen_by_a_save_and_holds_its_window() {
        let (mut main, mut other, a) = two_windows();
        let b = main.add("b".to_owned());
        main.apply(b, send_to(ViewportTarget::Existing(other.here())));
        let windows = main.windows().expect("shared").clone();
        assert_eq!(windows.in_transit(|s| s.id), [b]);
        other.remove(a);
        assert!(!other.leave(), "b is on its way here");
        assert_eq!(other.receive(), [b]);
        assert!(windows.in_transit(|s| s.id).is_empty());
    }

    #[test]
    fn a_send_to_a_window_that_just_left_opens_another() {
        let (mut main, mut other, a) = two_windows();
        let gone = other.here();
        let b = main.add("b".to_owned());
        other.remove(a);
        assert!(other.leave());
        let sent = main.apply(b, send_to(ViewportTarget::Existing(gone)));
        assert!(matches!(sent, Applied::Opened(_)), "{sent:?}");
    }

    #[test]
    fn the_windows_know_each_others_widgets() {
        let (main, mut other, a) = two_windows();
        publish(&mut other);
        let windows = main.windows().expect("shared");
        let known = windows.elsewhere(MAIN);
        assert_eq!(known.len(), 1);
        assert_eq!((known[0].id, known[0].title.as_str()), (a, "a"));
        assert_eq!(windows.bring_to_front(a), Some(other.here()));
        assert_eq!(other.take_front(), Some(a));
    }

    #[test]
    fn a_closed_dock_takes_the_widgets_of_all_windows_along() {
        let (mut main, mut other, a) = two_windows();
        publish(&mut other);
        let b = main.add("b".to_owned());
        main.apply(b, send_to(ViewportTarget::Existing(other.here())));
        let windows = main.windows().expect("shared").clone();
        windows.close();
        assert!(windows.is_closed() && windows.elsewhere(MAIN).is_empty());
        other.apply(a, send_to(ViewportTarget::Existing(MAIN)));
        assert!(main.receive().is_empty(), "a closed dock takes nothing");
    }

    #[test]
    fn a_window_that_ended_by_itself_gives_back_what_was_left_for_it() {
        let (mut main, other, _) = two_windows();
        let b = main.add("b".to_owned());
        main.apply(b, send_to(ViewportTarget::Existing(other.here())));
        main.windows().expect("shared").reclaim(other.here());
        assert_eq!(main.receive(), [b]);
        assert_eq!(main.ids(MAIN, false), [b]);
    }

    #[test]
    fn the_main_window_sends_to_a_machine_for_another() {
        struct Wire(Vec<Parcel>);
        impl Remote for Wire {
            fn machines(&self) -> Vec<Machine> {
                vec![Machine::new("m", "M")]
            }
            fn send(&mut self, _machine: &str, parcel: Parcel) -> Result<(), String> {
                self.0.push(parcel);
                Ok(())
            }
        }
        let (main, mut other, a) = two_windows();
        publish(&mut other);
        let windows = main.windows().expect("shared");
        let mut wire = Wire(Vec::new());
        windows.serve_remote(Some(&mut wire));
        assert_eq!(other.moves(None).machines.map(|m| m.len()), Some(1));
        let parcel = other.parcel(a, |w| Ok((w.clone(), w.clone())));
        windows.dispatch(a, "m".to_owned(), parcel.expect("packed"));
        assert!(other.take_answers().is_empty());
        windows.serve_remote(Some(&mut wire));
        assert_eq!(other.take_answers(), [(a, Ok(()))]);
        assert_eq!(wire.0.len(), 1);
    }

    #[test]
    fn a_shared_dock_splits_what_was_saved_as_one() {
        let mut dock = Dock::new();
        let a = dock.add("a".to_owned());
        let b = dock.add("b".to_owned());
        dock.apply(b, FrameAction::OwnWindow);
        let window = dock.get(b).map(|s| s.frame.placement.viewport);
        let window = window.expect("b is there");
        assert_eq!(dock.share(), [window]);
        assert_eq!(dock.iter().map(|s| s.id).collect::<Vec<_>>(), [a]);
        assert_eq!(dock.alone_in(window), Some(b));
        let mut other = dock.windows().expect("shared").dock(window);
        assert_eq!(other.receive(), [b]);
        assert!(dock.add("c".to_owned()) > b, "ids stay apart");
    }
}
