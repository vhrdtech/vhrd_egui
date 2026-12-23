//! The reader: an event queue of its own on the display winit opened, with the seat's pointer and its pinch, read
//! by a thread that the [`Reader`]'s drop stops.

use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use rustix::event::{EventfdFlags, PollFd, PollFlags};
use ve_basics::{RepaintOwner, Repainter};
use wayland_backend::client::{Backend, WaylandError};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy as _, QueueHandle, WEnum};
use wayland_protocols::wp::pointer_gestures::zv1::client::{
    zwp_pointer_gesture_pinch_v1, zwp_pointer_gestures_v1,
};

use crate::Steps;

/// The thread reading one window's pinches; dropped, it stops and is joined.
pub(crate) struct Reader {
    /// Written once to stop the thread.
    stop: Arc<OwnedFd>,
    /// The thread; taken by the drop.
    thread: Option<JoinHandle<()>>,
    /// Owns the context the thread wakes, so the thread never does.
    _owner: RepaintOwner,
}

impl Reader {
    /// Starts reading the pinches over `window` into `steps`, each step waking `ctx`; none off Wayland or where the
    /// thread did not start.
    pub(crate) fn start(
        ctx: &egui::Context,
        window: &(impl HasDisplayHandle + HasWindowHandle),
        steps: Arc<Mutex<Steps>>,
    ) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let surface = handle.surface.as_ptr().addr();
        // SAFETY: the display is winit's. eframe and ve_native keep winit's event loop, which owns it, in a
        // thread-local of the main thread until that thread ends, and drop what a window runs before; that owns the
        // `Pinch` and so this `Reader`, whose drop joins the thread (`Pinch::start` asks for it).
        #[expect(
            unsafe_code,
            reason = "winit's display is shared by its raw pointer, the one way a second queue reaches it"
        )]
        unsafe {
            Self::on_display(display.display.as_ptr(), surface, steps, ctx)
        }
    }

    /// Starts reading the pinches over the `wl_surface` at the address `surface`, on the libwayland display `display`
    /// (a `wl_display`), on a queue of its own.
    ///
    /// # Safety
    ///
    /// `display` stays open until the `Reader` is dropped; the thread, joined by the drop, is the only user of the
    /// backend made on it, and a backend made from a foreign display never closes it.
    #[expect(
        unsafe_code,
        reason = "a backend on a foreign display is made from its raw pointer"
    )]
    unsafe fn on_display(
        display: *mut std::ffi::c_void,
        surface: usize,
        steps: Arc<Mutex<Steps>>,
        ctx: &egui::Context,
    ) -> Option<Self> {
        // SAFETY: as the caller promises
        let backend = unsafe { Backend::from_foreign_display(display.cast()) };
        let conn = Connection::from_backend(backend);
        let stop = Arc::new(rustix::event::eventfd(0, EventfdFlags::CLOEXEC).ok()?);
        let stop_seen = Arc::clone(&stop);
        let owner = RepaintOwner::new(ctx);
        let repainter = owner.repainter();
        let thread = std::thread::Builder::new()
            .name("ve_pinch".into())
            .spawn(move || {
                if let Err(why) = read(
                    &conn,
                    &stop_seen,
                    State::new(surface, steps, repainter),
                ) {
                    log::warn!("ve_pinch: no trackpad pinch: {why}");
                }
            })
            .ok()?;
        Some(Self {
            stop,
            thread: Some(thread),
            _owner: owner,
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // a failed write leaves the thread waiting on the socket; the join would then hang, so it is skipped
        if rustix::io::write(&*self.stop, &1u64.to_ne_bytes()).is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _joined = thread.join();
        }
    }
}

/// Binds the seat and the pointer gestures on a queue of its own on `conn`, then reads it until `stop` is written.
fn read(conn: &Connection, stop: &OwnedFd, mut state: State) -> Result<(), String> {
    let (globals, mut queue): (_, EventQueue<State>) =
        registry_queue_init(conn).map_err(|e| format!("the registry: {e}"))?;
    let qh = queue.handle();
    state.gestures = Some(
        globals
            .bind::<zwp_pointer_gestures_v1::ZwpPointerGesturesV1, _, _>(&qh, 1..=1, ())
            .map_err(|e| format!("the compositor has no pointer gestures: {e}"))?,
    );
    let _seat: wl_seat::WlSeat = globals
        .bind(&qh, 1..=1, ())
        .map_err(|e| format!("no seat: {e}"))?;
    loop {
        queue
            .dispatch_pending(&mut state)
            .map_err(|e| format!("dispatch: {e}"))?;
        queue.flush().map_err(|e| format!("flush: {e}"))?;
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let (socket, stopped) = {
            let fd = guard.connection_fd();
            let mut fds = [
                PollFd::new(&fd, PollFlags::IN),
                PollFd::new(stop, PollFlags::IN),
            ];
            match rustix::event::poll(&mut fds, None) {
                Ok(_) | Err(rustix::io::Errno::INTR) => {}
                Err(e) => return Err(format!("poll: {e}")),
            }
            let [socket, stop] = &fds;
            (socket.revents(), !stop.revents().is_empty())
        };
        if stopped {
            // the guard's drop cancels the read, so winit's own read goes on
            return Ok(());
        }
        if socket.intersects(PollFlags::IN | PollFlags::ERR | PollFlags::HUP) {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(format!("read: {e}")),
            }
        }
    }
}

/// What the queue's events change: the pinch's steps, and the objects bound as the seat offers its pointer.
struct State {
    /// The address of the window's `wl_surface`; only compared, never read through.
    surface: usize,
    /// The zoom made, shared with the [`crate::Pinch`].
    steps: Arc<Mutex<Steps>>,
    /// Woken by each step, so the frame that takes it comes.
    repainter: Repainter,
    /// The seat's pointer, once it has one.
    pointer: Option<wl_pointer::WlPointer>,
    /// The pointer's pinch.
    pinch: Option<zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1>,
    /// The pointer gestures global.
    gestures: Option<zwp_pointer_gestures_v1::ZwpPointerGesturesV1>,
}

impl State {
    /// Nothing bound yet, for the surface at the address `surface`.
    fn new(surface: usize, steps: Arc<Mutex<Steps>>, repainter: Repainter) -> Self {
        Self {
            surface,
            steps,
            repainter,
            pointer: None,
            pinch: None,
            gestures: None,
        }
    }

    /// A pinch began over the surface at `surface`. Over another window's no pinch is open here, so its steps are
    /// dropped and this window is not woken.
    fn begin(&self, surface: usize) {
        self.steps(if surface == self.surface {
            Steps::begin
        } else {
            Steps::end
        });
    }

    /// The pinch is at `scale`; wakes the window when the pinch is over it.
    fn update(&self, scale: f64) {
        let mut is_ours = false;
        self.steps(|s| {
            is_ours = s.last.is_some();
            s.update(scale);
        });
        if is_ours {
            self.repainter.repaint();
        }
    }

    /// Changes the steps under their lock.
    fn steps(&self, change: impl FnOnce(&mut Steps)) {
        change(&mut self.steps.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // the globals bound at start are enough: a seat or gestures added later are not followed
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        else {
            return;
        };
        if caps.contains(wl_seat::Capability::Pointer)
            && state.pointer.is_none()
            && let Some(gestures) = &state.gestures
        {
            let pointer = seat.get_pointer(qh, ());
            state.pinch = Some(gestures.get_pinch_gesture(&pointer, qh, ()));
            state.pointer = Some(pointer);
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_pointer::WlPointer,
        _: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // winit reads the pointer itself; this one is here for its pinch
    }
}

impl Dispatch<zwp_pointer_gestures_v1::ZwpPointerGesturesV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &zwp_pointer_gestures_v1::ZwpPointerGesturesV1,
        _: zwp_pointer_gestures_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // the global sends no events
    }
}

impl Dispatch<zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &zwp_pointer_gesture_pinch_v1::ZwpPointerGesturePinchV1,
        event: zwp_pointer_gesture_pinch_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwp_pointer_gesture_pinch_v1::Event;
        match event {
            Event::Begin { surface, .. } => state.begin(surface.id().as_ptr().addr()),
            Event::Update { scale, .. } => state.update(scale),
            Event::End { .. } => state.steps(Steps::end),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// Two windows' readers hear the same pinch, as on one connection.
    #[test]
    fn a_pinch_zooms_only_the_window_it_is_over() {
        let (here, there) = (egui::Context::default(), egui::Context::default());
        let owners = [RepaintOwner::new(&here), RepaintOwner::new(&there)];
        let states = [
            State::new(0x10, Arc::default(), owners[0].repainter()),
            State::new(0x20, Arc::default(), owners[1].repainter()),
        ];
        let taken = |i: usize| {
            states[i]
                .steps
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
        };
        // a fresh context asks for its first frames by itself
        for ctx in [&here, &there] {
            for _ in 0..4 {
                let _out = ctx.run_ui(egui::RawInput::default(), |_| {});
            }
            assert!(!ctx.has_requested_repaint());
        }
        for (surface, scale) in [(0x10, 2.0), (0x20, 0.5)] {
            for state in &states {
                state.begin(surface);
                state.update(scale);
                state.steps(Steps::end);
            }
            if surface == 0x10 {
                assert_eq!((taken(0), taken(1)), (Some(2.0), None), "over the first");
                assert!(here.has_requested_repaint());
                assert!(!there.has_requested_repaint(), "the other one sleeps on");
            } else {
                assert_eq!((taken(0), taken(1)), (None, Some(0.5)), "over the second");
            }
        }
    }

    /// On the session's own compositor, as winit shares it: a libwayland connection of the test's, the reader on its
    /// display. Skipped off Wayland.
    #[test]
    fn the_reader_binds_the_pinch_on_a_shared_display_and_its_drop_stops_it() {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            eprintln!("skipped: no Wayland session");
            return;
        }
        let own = Connection::connect_to_env().expect("the session's compositor");
        let display = own.backend().display_ptr().cast();
        let ctx = egui::Context::default();
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
        // SAFETY: `own` keeps the display open past the reader's drop, at the end of this block
        #[expect(
            unsafe_code,
            reason = "the test shares its own connection's display, as winit's is shared"
        )]
        let reader =
            unsafe { Reader::on_display(display, 0, Arc::default(), &ctx) }.expect("a reader");
        drop(ctx);
        assert!(context.upgrade().is_some(), "the reader wakes it");
        std::thread::sleep(Duration::from_millis(300));
        let thread = reader.thread.as_ref().expect("the thread");
        assert!(
            !thread.is_finished(),
            "the registry, the gestures and the seat bound; it reads (a failure is logged)"
        );
        let dropped = Instant::now();
        drop(reader);
        assert!(
            dropped.elapsed() < Duration::from_secs(1),
            "the drop stops the thread at once"
        );
        assert!(context.upgrade().is_none(), "nothing keeps the context");
        drop(own);
    }
}
