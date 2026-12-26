//! [`run_native`]: eframe's event loop, with windows that go on while another one is hidden (PLT-24).

use eframe::{AppCreator, NativeOptions};

/// Runs the app as [`eframe::run_native`] does, and on Wayland keeps every window alive on its own: call it in
/// its place, with options from [`crate::native_options`].
///
/// eframe draws the app's other windows ([`egui::Context::show_viewport_immediate`]) inside the main window's
/// frame, and on Wayland that frame comes only while the compositor shows the main window. With the main window
/// on a hidden workspace every other one would freeze, and so would the app's logic. Here:
///
/// - a window that is seen goes on at its display's rate, whichever other one is hidden;
/// - a hidden main window is not painted; its ui runs only for a seen window that is drawn inside it;
/// - a hidden window shown through [`crate::show_window`] is neither run nor painted;
/// - such a window is painted again only once its last frame was shown, so that no graphics driver makes the app wait
///   for a hidden one. A window on [`egui::Context::show_viewport_immediate`] has no such guard: on OpenGL the app
///   stands still while it is hidden and the main window is seen;
/// - with every window hidden only [`eframe::App::logic`] runs, when a repaint is asked for and at most ten times
///   a second. Work that must go on then belongs in `logic`, not in `ui`.
///
/// On X11, Windows and macOS it is `eframe::run_native`.
///
/// # Errors
/// As [`eframe::run_native`]: no event loop, no graphics, or the app's own error from `app_creator`.
pub fn run_native(
    app_name: &str,
    options: NativeOptions,
    app_creator: AppCreator<'_>,
) -> eframe::Result {
    #[cfg(feature = "persistence")]
    {
        let app_id = options.viewport.app_id.as_deref().unwrap_or(app_name);
        // eframe opens the file itself, and starts with nothing when it was cut short
        if let Some(path) = crate::mend::file(app_id, options.persistence_path.as_deref()) {
            crate::mend::mend(&path);
        }
    }
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    if crate::Session::detect() == crate::Session::Wayland {
        return wayland::run(app_name, options, app_creator);
    }
    eframe::run_native(app_name, options, app_creator)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod wayland {
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;
    use std::sync::{Arc, Weak};
    use std::time::Instant;

    use eframe::{AppCreator, EframeWinitApplication, NativeOptions, UserEvent};
    use egui::{Context, ViewportId};
    use winit::application::ApplicationHandler;
    use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::platform::run_on_demand::EventLoopExtRunOnDemand as _;
    use winit::window::{Window, WindowId};

    use crate::pace::{Act, Pace};
    use crate::textures::CarryTextures;
    use crate::window;

    thread_local! {
        /// winit makes one event loop per process: kept for the next window, as eframe does.
        static EVENT_LOOP: RefCell<Option<EventLoop<UserEvent>>> = const { RefCell::new(None) };
    }

    /// What the app's creation told.
    #[derive(Default)]
    enum Created {
        #[default]
        NotYet,
        Running(Context, Weak<Window>),
        Failed(Box<dyn std::error::Error + Send + Sync>),
        /// Handed to the handler.
        Taken,
    }

    pub(super) fn run(
        app_name: &str,
        mut options: NativeOptions,
        app_creator: AppCreator<'_>,
    ) -> eframe::Result {
        let created = Rc::new(RefCell::new(Created::NotYet));
        let tell = Rc::clone(&created);
        let creator: AppCreator<'_> = Box::new(move |cc| {
            let window = cc.winit_window().map(Arc::downgrade);
            match app_creator(cc) {
                Ok(app) => {
                    if let Some(window) = window {
                        window::tell_hidden(&cc.egui_ctx);
                        cc.egui_ctx.add_plugin(CarryTextures::new());
                        *tell.borrow_mut() = Created::Running(cc.egui_ctx.clone(), window);
                    } else {
                        *tell.borrow_mut() = Created::Taken;
                    }
                    Ok(app)
                }
                Err(error) => {
                    // eframe logs its copy and ends; the caller gets the error itself
                    let copy = error.to_string();
                    *tell.borrow_mut() = Created::Failed(error);
                    Err(copy.into())
                }
            }
        });
        let failed = EVENT_LOOP.with_borrow_mut(|kept| {
            let event_loop = match kept {
                Some(event_loop) => event_loop,
                None => {
                    let mut builder = EventLoop::<UserEvent>::with_user_event();
                    if let Some(hook) = options.event_loop_builder.take() {
                        hook(&mut builder);
                    }
                    kept.insert(builder.build()?)
                }
            };
            let mut handler = Handler {
                eframe: eframe::create_native(app_name, options, creator, event_loop),
                created: Rc::clone(&created),
                main: Weak::new(),
                failed: false,
                windows: None,
            };
            event_loop.run_app_on_demand(&mut handler)?;
            Ok::<_, eframe::Error>(handler.failed)
        })?;
        outcome(created.take(), failed)
    }

    /// The app's result; `failed`: the event loop ended with the main window open. `create_native` keeps its errors
    /// to itself, so only what they lead to is known here.
    fn outcome(created: Created, failed: bool) -> eframe::Result {
        match created {
            Created::Failed(error) => Err(eframe::Error::AppCreation(error)),
            Created::NotYet => Err(eframe::Error::AppCreation(
                "the main window or its graphics could not be made, the log says why".into(),
            )),
            Created::Running(..) | Created::Taken if failed => Err(eframe::Error::AppCreation(
                "the running app's graphics failed, the log says why".into(),
            )),
            Created::Running(..) | Created::Taken => Ok(()),
        }
    }

    /// The running app's windows.
    struct Windows {
        ctx: Context,
        pace: Pace<WindowId>,
        /// Windows that eframe draws outside the main window's frame (`show_viewport_deferred`).
        deferred: BTreeSet<WindowId>,
        /// Told to close, and their ui has not run since.
        closing: BTreeSet<WindowId>,
    }

    impl Windows {
        /// The passes of each window so far.
        fn passes(&self) -> Vec<(ViewportId, u64)> {
            let ids: Vec<ViewportId> = self
                .ctx
                .input(|i| i.raw.viewports.keys().copied().collect());
            let passes = ids
                .into_iter()
                .map(|id| (id, self.ctx.cumulative_pass_nr_for(id)));
            passes.collect()
        }
    }

    /// eframe's own handler, told which windows are hidden and handed the redraws winit holds.
    struct Handler<'a> {
        eframe: EframeWinitApplication<'a>,
        created: Rc<RefCell<Created>>,
        /// The main window, which eframe drops when the app closes.
        main: Weak<Window>,
        failed: bool,
        /// `None` before the app is made and once its main window is gone.
        windows: Option<Windows>,
    }

    impl Handler<'_> {
        /// Picks up the app once eframe made it.
        fn pick_up(&mut self) {
            let mut created = self.created.borrow_mut();
            if matches!(*created, Created::Running(..))
                && let Created::Running(ctx, main) =
                    std::mem::replace(&mut *created, Created::Taken)
            {
                if let Some(window) = main.upgrade() {
                    let pace = Pace::new(window.id(), Instant::now());
                    self.windows = Some(Windows {
                        ctx,
                        pace,
                        deferred: BTreeSet::new(),
                        closing: BTreeSet::new(),
                    });
                }
                self.main = main;
            }
        }

        /// Tells eframe whether `window` is hidden, or painted and not shown yet. eframe asks for its redraw then,
        /// which comes with the frame callback.
        fn occlude(&mut self, event_loop: &ActiveEventLoop, window: WindowId, hidden: bool) {
            self.eframe
                .window_event(event_loop, window, WindowEvent::Occluded(hidden));
        }

        fn occlude_main(&mut self, event_loop: &ActiveEventLoop, hidden: bool) {
            let Some(windows) = &self.windows else {
                return;
            };
            let state = if hidden { "hidden" } else { "seen" };
            log::debug!("the main window is {state}");
            self.occlude(event_loop, windows.pace.main(), hidden);
        }

        /// Runs the main window's frame, and in it the windows drawn inside it.
        fn draw_main(&mut self, event_loop: &ActiveEventLoop) {
            let Some(main) = self.windows.as_ref().map(|w| w.pace.main()) else {
                return;
            };
            self.eframe
                .window_event(event_loop, main, WindowEvent::RedrawRequested);
            let Some(windows) = &mut self.windows else {
                return;
            };
            if !windows.pace.is_main_hidden() {
                windows.closing.clear();
            }
            for window in windows.pace.main_drew(Instant::now()) {
                self.occlude(event_loop, window, true);
            }
        }

        /// The redraw of `window` came.
        fn redraw(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
            let Some(windows) = &mut self.windows else {
                return;
            };
            if window == windows.pace.main() {
                if windows.pace.redraw(window, Instant::now()) {
                    self.occlude_main(event_loop, false);
                }
                return; // drawn by `about_to_wait`
            }
            if window::has_deferred(&windows.ctx) && self.draw_deferred(event_loop, window) {
                return;
            }
            // Drawn inside the main window's frame. eframe is not told of the redraw: it would paint the empty
            // content that `show_window` gives a window it leaves out.
            if let Some(windows) = &mut self.windows
                && windows.pace.redraw(window, Instant::now())
            {
                self.occlude(event_loop, window, false);
            }
        }

        /// Hands the redraw to eframe if `window` may be one that draws itself; whether it is.
        fn draw_deferred(&mut self, event_loop: &ActiveEventLoop, window: WindowId) -> bool {
            let before = self.windows.as_ref().map(Windows::passes);
            self.eframe
                .window_event(event_loop, window, WindowEvent::RedrawRequested);
            let (Some(windows), Some(before)) = (&mut self.windows, before) else {
                return false;
            };
            if windows.deferred.contains(&window) {
                return true;
            }
            // which window it is shows only in whose pass ran
            let after = windows.passes();
            let ran = after.iter().find(|pass| !before.contains(pass));
            let draws_itself = ran.is_some_and(|(id, _)| !window::is_shown_here(&windows.ctx, *id));
            if draws_itself {
                windows.deferred.insert(window);
                windows.pace.gone(window);
            }
            draws_itself
        }

        fn close(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
            let Some(windows) = &mut self.windows else {
                return;
            };
            if window == windows.pace.main() {
                let was_hidden = windows.pace.close_main();
                if was_hidden {
                    self.occlude_main(event_loop, false);
                }
                self.eframe
                    .window_event(event_loop, window, WindowEvent::CloseRequested);
                if was_hidden {
                    // the app answers the request in its ui, seen or not
                    self.draw_main(event_loop);
                }
                return;
            }
            if !windows.deferred.contains(&window) {
                windows.closing.insert(window);
                windows.pace.main_wants(Instant::now());
            }
            self.eframe
                .window_event(event_loop, window, WindowEvent::CloseRequested);
        }

        /// Runs the ui for windows that were told to close while the main one is hidden. Nothing is painted: the
        /// frame callbacks are out.
        fn run_closing(&mut self, event_loop: &ActiveEventLoop) {
            let Some(windows) = &mut self.windows else {
                return;
            };
            if windows.closing.is_empty() || !windows.pace.is_main_hidden() {
                return;
            }
            let closing = std::mem::take(&mut windows.closing);
            let ctx = windows.ctx.clone();
            window::set_unpainted(&ctx, true);
            for window in &closing {
                self.occlude(event_loop, *window, false); // eframe runs no ui with every window hidden
            }
            self.draw_main(event_loop);
            // eframe drops a window after a pass that no longer shows it
            self.draw_main(event_loop);
            for window in closing {
                self.occlude(event_loop, window, true);
            }
            window::set_unpainted(&ctx, false);
        }
    }

    impl ApplicationHandler<UserEvent> for Handler<'_> {
        fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
            self.eframe.new_events(event_loop, cause);
        }

        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            self.eframe.resumed(event_loop);
            self.pick_up();
        }

        fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
            if let Some(windows) = &mut self.windows
                && let UserEvent::RequestRepaint {
                    viewport_id,
                    when,
                    cumulative_pass_nr,
                } = &event
            {
                // eframe drops a request the window has been drawn since
                let passes = windows.ctx.cumulative_pass_nr_for(*viewport_id);
                if passes == *cumulative_pass_nr || passes == *cumulative_pass_nr + 1 {
                    if *viewport_id == ViewportId::ROOT {
                        windows.pace.main_wants(*when);
                    } else {
                        windows.pace.others_want(*when);
                    }
                }
            }
            self.eframe.user_event(event_loop, event);
        }

        fn window_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            window: WindowId,
            event: WindowEvent,
        ) {
            let Some(windows) = &mut self.windows else {
                self.eframe.window_event(event_loop, window, event);
                return;
            };
            let is_drawn_in_main =
                window != windows.pace.main() && !windows.deferred.contains(&window);
            if is_drawn_in_main {
                windows.pace.seen(window, Instant::now());
            }
            match event {
                WindowEvent::RedrawRequested => self.redraw(event_loop, window),
                WindowEvent::CloseRequested => self.close(event_loop, window),
                WindowEvent::Destroyed => {
                    windows.pace.gone(window);
                    windows.deferred.remove(&window);
                    windows.closing.remove(&window);
                    if window == windows.pace.main() {
                        self.windows = None;
                    }
                    self.eframe.window_event(event_loop, window, event);
                }
                event => {
                    if is_drawn_in_main {
                        windows.pace.others_want(Instant::now());
                    }
                    self.eframe.window_event(event_loop, window, event);
                }
            }
        }

        fn device_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            device_id: DeviceId,
            event: DeviceEvent,
        ) {
            self.eframe.device_event(event_loop, device_id, event);
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            self.eframe.about_to_wait(event_loop);
            if event_loop.exiting() {
                return;
            }
            self.run_closing(event_loop);
            let acts = match &mut self.windows {
                Some(windows) => windows.pace.due(Instant::now()),
                None => return,
            };
            for act in acts {
                match act {
                    Act::Hide => self.occlude_main(event_loop, true),
                    Act::Ask => {
                        if let Some(main) = self.main.upgrade() {
                            main.request_redraw();
                        }
                    }
                    Act::Draw => self.draw_main(event_loop),
                }
            }
            let wake = self.windows.as_ref().and_then(|w| w.pace.wake());
            if let Some(wake) = wake {
                event_loop.set_control_flow(match event_loop.control_flow() {
                    ControlFlow::Poll => ControlFlow::Poll,
                    ControlFlow::Wait => ControlFlow::WaitUntil(wake),
                    ControlFlow::WaitUntil(eframe) => ControlFlow::WaitUntil(eframe.min(wake)),
                });
            }
        }

        fn suspended(&mut self, event_loop: &ActiveEventLoop) {
            self.eframe.suspended(event_loop);
        }

        fn exiting(&mut self, event_loop: &ActiveEventLoop) {
            self.failed = self.main.strong_count() > 0;
            // no egui context is kept past eframe's own (BAS-20)
            self.windows = None;
            self.eframe.exiting(event_loop);
        }

        fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
            self.eframe.memory_warning(event_loop);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn an_app_that_ends_with_its_window_open_has_failed() {
            assert!(outcome(Created::Taken, true).is_err());
            assert!(outcome(Created::Taken, false).is_ok());
            assert!(outcome(Created::NotYet, false).is_err());
        }
    }
}
