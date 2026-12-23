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
                        crate::window::tell_hidden(&cc.egui_ctx);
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
    }

    impl Windows {
        /// The passes of all windows so far.
        fn passes(&self) -> u64 {
            let ids: Vec<ViewportId> = self
                .ctx
                .input(|i| i.raw.viewports.keys().copied().collect());
            let passes = ids.iter().map(|id| self.ctx.cumulative_pass_nr_for(*id));
            passes.sum()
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
                    self.windows = Some(Windows { ctx, pace });
                }
                self.main = main;
            }
        }

        fn occlude(&mut self, event_loop: &ActiveEventLoop, window: WindowId, hidden: bool) {
            log::debug!(
                "window {window:?} is {}",
                if hidden { "hidden" } else { "seen" }
            );
            self.eframe
                .window_event(event_loop, window, WindowEvent::Occluded(hidden));
        }

        /// Runs the main window's frame, and in it the windows drawn inside it.
        fn draw_main(&mut self, event_loop: &ActiveEventLoop) {
            let Some(main) = self.windows.as_ref().map(|w| w.pace.main()) else {
                return;
            };
            self.eframe
                .window_event(event_loop, main, WindowEvent::RedrawRequested);
            if let Some(windows) = &mut self.windows {
                windows.pace.main_drew(Instant::now());
            }
        }

        /// Asks for a redraw of every other window that is seen: it comes with the display's next frame.
        fn ask_others(&mut self, event_loop: &ActiveEventLoop) {
            let Some(windows) = &self.windows else {
                return;
            };
            let ctx = &windows.ctx;
            let seen: Vec<_> = ctx.input(|i| {
                let others = i.raw.viewports.iter();
                others
                    .filter(|(id, v)| **id != ViewportId::ROOT && v.visible() != Some(false))
                    .map(|(id, _)| *id)
                    .collect()
            });
            let asks: Vec<_> = seen
                .into_iter()
                .map(|viewport_id| UserEvent::RequestRepaint {
                    viewport_id,
                    when: Instant::now(),
                    cumulative_pass_nr: ctx.cumulative_pass_nr_for(viewport_id),
                })
                .collect();
            for ask in asks {
                self.eframe.user_event(event_loop, ask);
            }
        }

        fn redraw(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
            let Some(windows) = &mut self.windows else {
                return;
            };
            let was_hidden = windows.pace.redraw(window);
            let is_main = window == windows.pace.main();
            if was_hidden {
                self.occlude(event_loop, window, false);
            }
            if is_main {
                self.draw_main(event_loop);
                return;
            }
            if was_hidden {
                // the main window's pass makes it a window with content again (`show_window`)
                self.draw_main(event_loop);
            }
            let before = self.windows.as_ref().map(Windows::passes);
            self.eframe
                .window_event(event_loop, window, WindowEvent::RedrawRequested);
            // no pass ran: the window is drawn inside the main window's frame
            if let Some(windows) = &mut self.windows
                && before == Some(windows.passes())
            {
                windows.pace.left_to_main(Instant::now());
            }
        }

        fn close(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
            let Some(windows) = &mut self.windows else {
                return;
            };
            let was_hidden = windows.pace.close(window);
            let run = was_hidden || windows.pace.is_main_hidden();
            let is_main = window == windows.pace.main();
            if was_hidden {
                self.occlude(event_loop, window, false);
            }
            self.eframe
                .window_event(event_loop, window, WindowEvent::CloseRequested);
            if run {
                // the app answers the request in its ui, seen or not
                self.draw_main(event_loop);
                if !is_main {
                    // eframe drops the window after a pass that no longer shows it, and with every window hidden
                    // no pass comes by itself
                    self.draw_main(event_loop);
                }
            }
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
                    viewport_id: ViewportId::ROOT,
                    when,
                    cumulative_pass_nr,
                } = &event
            {
                // eframe drops a request the main window has been drawn since
                let passes = windows.ctx.cumulative_pass_nr_for(ViewportId::ROOT);
                if passes == *cumulative_pass_nr || passes == *cumulative_pass_nr + 1 {
                    windows.pace.main_wants(*when);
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
            windows.pace.seen(window);
            match event {
                WindowEvent::RedrawRequested => self.redraw(event_loop, window),
                WindowEvent::CloseRequested => self.close(event_loop, window),
                WindowEvent::Destroyed => {
                    windows.pace.gone(window);
                    if window == windows.pace.main() {
                        self.windows = None;
                    }
                    self.eframe.window_event(event_loop, window, event);
                }
                event => self.eframe.window_event(event_loop, window, event),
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
            let acts = match &mut self.windows {
                Some(windows) => windows.pace.due(Instant::now()),
                None => return,
            };
            for act in acts {
                match act {
                    Act::Occlude(window, hidden) => self.occlude(event_loop, window, hidden),
                    Act::AskOthers => self.ask_others(event_loop),
                    Act::DrawMain => self.draw_main(event_loop),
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
