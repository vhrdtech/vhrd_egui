//! A thread per window, on Wayland (PLT-25).
//!
//! The main thread runs winit's event loop: it makes the windows and hands each its events. No code of the app runs on
//! it and it waits for no window. Everything else of a window lives on its thread (`window.rs`).

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::NativeOptions;
use eframe::egui_wgpu::{RendererOptions, WgpuSetup, depth_format_from_bits};
use egui::{Context, ViewportBuilder};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::run_on_demand::EventLoopExtRunOnDemand as _;
use winit::window::WindowId;

use super::{AppError, Host, Opening, WindowApp, WindowCx, WindowKey, Windows};
use painter::Graphics;
use window::{Parts, ToWindow};

mod pace;
mod painter;
mod pictures;
mod ring;
#[cfg(feature = "persistence")]
mod store;
mod window;

/// How long the windows get to save and end once the main one has closed.
const FAREWELL: Duration = Duration::from_secs(3);

type MakeMain = Box<dyn FnOnce(&WindowCx<'_>) -> Result<Box<dyn WindowApp>, AppError> + Send>;

/// What the windows' threads tell the main one.
enum LoopEvent {
    Open {
        opening: Opening,
        ctx: Context,
        send: Sender<ToWindow>,
        inbox: Receiver<ToWindow>,
    },
    /// The thread of this window is at its end.
    Ended(WindowId),
    #[cfg(feature = "accesskit")]
    AccessKit(egui_winit::accesskit_winit::Event),
}

#[cfg(feature = "accesskit")]
impl From<egui_winit::accesskit_winit::Event> for LoopEvent {
    fn from(event: egui_winit::accesskit_winit::Event) -> Self {
        Self::AccessKit(event)
    }
}

thread_local! {
    /// winit makes one event loop per process: kept for the next run.
    static EVENT_LOOP: RefCell<Option<EventLoop<LoopEvent>>> = const { RefCell::new(None) };
}

/// A context as eframe sets one up, whose repaint requests wake the window's thread through `send`.
fn new_context(send: Sender<ToWindow>) -> Context {
    let ctx = Context::default();
    // a widget may discard a pass, as on eframe
    ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::MIN.saturating_add(1));
    ctx.set_request_repaint_callback(move |info| {
        // the window is gone: nothing to wake
        let _ = send.send(ToWindow::Repaint {
            when: Instant::now() + info.delay,
            pass: info.current_cumulative_pass_nr,
        });
    });
    ctx
}

/// Opens windows from any thread.
pub(super) struct Opener {
    proxy: EventLoopProxy<LoopEvent>,
}

impl Opener {
    /// Has the main thread make the window; its context, or `None` when the app is at its end.
    pub(super) fn open(&self, opening: Opening, zoom: Option<f32>) -> Option<Context> {
        let (send, inbox) = channel();
        let ctx = new_context(send.clone());
        if let Some(zoom) = zoom {
            ctx.set_zoom_factor(zoom);
        }
        let event = LoopEvent::Open {
            opening,
            ctx: ctx.clone(),
            send,
            inbox,
        };
        if self.proxy.send_event(event).is_err() {
            log::warn!("a window was opened as the app ended");
            return None;
        }
        Some(ctx)
    }
}

/// The app before its main window is made.
struct Start {
    builder: ViewportBuilder,
    make: MakeMain,
    ctx: Context,
    send: Sender<ToWindow>,
    inbox: Receiver<ToWindow>,
}

struct Running {
    key: WindowKey,
    /// Frames the window presented, and how many at the start of this turn of the loop: winit lets a redraw go later in
    /// the turn, so it knows of those at least.
    presented: Arc<AtomicU64>,
    known: u64,
    send: Sender<ToWindow>,
    thread: JoinHandle<Result<(), AppError>>,
}

struct Handler {
    start: Option<Start>,
    app_id: String,
    windows: Windows,
    proxy: EventLoopProxy<LoopEvent>,
    graphics: Arc<Graphics>,
    #[cfg(feature = "persistence")]
    store: Option<store::Store>,
    #[cfg(feature = "persistence")]
    persist_window: bool,
    /// Where the main window was, until it is made.
    #[cfg(feature = "persistence")]
    place: Option<egui_winit::WindowSettings>,
    running: HashMap<WindowId, Running>,
    /// The main window has closed: when the others have to be gone.
    quit: Option<Instant>,
    failed: Option<AppError>,
    panicked: Option<Box<dyn Any + Send>>,
}

pub(super) fn run(app_name: &str, mut options: NativeOptions, make: MakeMain) -> eframe::Result {
    let mut builder = std::mem::take(&mut options.viewport);
    if let Some(hook) = options.window_builder.take() {
        builder = hook(builder);
    }
    if builder.title.is_none() {
        builder = builder.with_title(app_name);
    }
    let app_id = builder.app_id.clone();
    let app_id = app_id.unwrap_or_else(|| app_name.to_owned());

    let ended = EVENT_LOOP.with_borrow_mut(|kept| {
        let event_loop = match kept {
            Some(event_loop) => event_loop,
            None => kept.insert(EventLoop::with_user_event().build()?),
        };
        let mut config = options.wgpu_options.clone();
        if let WgpuSetup::CreateNew(new) = &mut config.wgpu_setup
            && new.display_handle.is_none()
        {
            // OpenGL on Wayland needs it
            new.display_handle = Some(Box::new(event_loop.owned_display_handle()));
        }
        let graphics = Graphics::new(
            config,
            RendererOptions {
                msaa_samples: options.multisampling.into(),
                depth_stencil_format: depth_format_from_bits(
                    options.depth_buffer,
                    options.stencil_buffer,
                ),
                dithering: options.dithering,
                ..RendererOptions::default()
            },
        );
        let proxy = event_loop.create_proxy();
        let (send, inbox) = channel();
        let ctx = new_context(send.clone());
        let host = Host::Threads(Opener {
            proxy: proxy.clone(),
        });
        let mut handler = Handler {
            windows: Windows::new(ctx.clone(), host),
            start: Some(Start {
                builder,
                make,
                ctx,
                send,
                inbox,
            }),
            #[cfg(feature = "persistence")]
            store: store::Store::open(&app_id, options.persistence_path.take()),
            #[cfg(feature = "persistence")]
            persist_window: options.persist_window,
            #[cfg(feature = "persistence")]
            place: None,
            app_id,
            proxy,
            graphics: Arc::new(graphics),
            running: HashMap::new(),
            quit: None,
            failed: None,
            panicked: None,
        };
        event_loop.run_app_on_demand(&mut handler)?;
        Ok::<_, eframe::Error>(handler)
    })?;
    #[cfg(feature = "persistence")]
    if let Some(mut store) = ended.store {
        store.finish();
    }
    if let Some(panic) = ended.panicked {
        std::panic::resume_unwind(panic);
    }
    ended
        .failed
        .map_or(Ok(()), |error| Err(eframe::Error::AppCreation(error)))
}

impl Handler {
    /// Makes the main window.
    fn begin(&mut self, event_loop: &ActiveEventLoop, start: Start) -> Result<(), AppError> {
        #[cfg_attr(not(feature = "persistence"), expect(unused_mut))]
        let mut builder = start.builder;
        #[cfg(feature = "persistence")]
        if let Some(store) = &self.store {
            if let Some(memory) = eframe::get_value(store, window::EGUI_MEMORY) {
                start.ctx.memory_mut(|m| *m = memory);
            }
            self.place = eframe::get_value(store, window::WINDOW).filter(|_| self.persist_window);
            if let Some(place) = &self.place {
                builder = place.initialize_viewport_builder(start.ctx.zoom_factor(), builder);
            }
        }
        self.create(
            event_loop,
            WindowKey::MAIN,
            builder,
            start.make,
            start.ctx,
            start.send,
            start.inbox,
        )
    }

    #[expect(clippy::too_many_arguments, reason = "the parts of a window, once")]
    fn create(
        &mut self,
        event_loop: &ActiveEventLoop,
        key: WindowKey,
        mut builder: ViewportBuilder,
        make: MakeMain,
        ctx: Context,
        send: Sender<ToWindow>,
        inbox: Receiver<ToWindow>,
    ) -> Result<(), AppError> {
        if builder.app_id.is_none() {
            builder = builder.with_app_id(self.app_id.clone());
        }
        let window = Arc::new(egui_winit::create_window(&ctx, event_loop, &builder)?);
        #[cfg(feature = "persistence")]
        let place = self.place.take_if(|_| key == WindowKey::MAIN);
        #[cfg(feature = "persistence")]
        if let Some(place) = &place {
            place.initialize_window(&window);
        }
        let id = window.id();
        #[cfg_attr(not(feature = "accesskit"), expect(unused_mut))]
        let mut input = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            event_loop.system_theme(),
            None,
        );
        #[cfg(feature = "accesskit")]
        input.init_accesskit(event_loop, &window, self.proxy.clone());
        let presented = Arc::new(AtomicU64::new(0));
        let parts = Parts {
            key,
            presented: Arc::clone(&presented),
            ctx,
            window,
            input,
            is_transparent: builder.transparent.unwrap_or(false),
            windows: self.windows.clone(),
            graphics: Arc::clone(&self.graphics),
            #[cfg(feature = "persistence")]
            store: self.store.clone(),
            #[cfg(feature = "persistence")]
            persist_window: self.persist_window,
            #[cfg(feature = "persistence")]
            place,
        };
        let ended = Ended {
            proxy: self.proxy.clone(),
            id,
        };
        let thread = std::thread::Builder::new()
            .name("window".to_owned())
            .spawn(move || {
                let _ended = ended; // dropped last, also by a panic
                window::run(parts, make, &inbox)
            })?;
        let running = Running {
            key,
            presented,
            known: 0,
            send,
            thread,
        };
        self.running.insert(id, running);
        Ok(())
    }

    fn send(&self, window: WindowId, message: ToWindow) {
        if let Some(running) = self.running.get(&window) {
            // its thread has just ended: `Ended` is on its way
            let _ = running.send.send(message);
        }
    }

    fn ended(&mut self, event_loop: &ActiveEventLoop, window: WindowId) {
        let Some(running) = self.running.remove(&window) else {
            return;
        };
        self.windows.gone(running.key);
        match running.thread.join() {
            Ok(Ok(())) => {}
            Ok(Err(error)) if running.key == WindowKey::MAIN => self.failed = Some(error),
            Ok(Err(error)) => log::error!("a window could not be made: {error}"),
            Err(panic) => {
                // the app's crash, as if it had one thread
                self.panicked = Some(panic);
                event_loop.exit();
            }
        }
        if running.key == WindowKey::MAIN {
            self.quit = Some(Instant::now() + FAREWELL);
            for other in self.running.values() {
                let _ = other.send.send(ToWindow::Quit); // it may have ended by itself
            }
        }
    }
}

impl ApplicationHandler<LoopEvent> for Handler {
    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {
        for running in self.running.values_mut() {
            running.known = running.presented.load(Ordering::Acquire);
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(start) = self.start.take() else {
            return;
        };
        if let Err(error) = self.begin(event_loop, start) {
            self.failed = Some(error);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let known = self.running.get(&window).map_or(0, |r| r.known);
        let message = match event {
            WindowEvent::RedrawRequested => ToWindow::Redraw { presented: known },
            event => ToWindow::Event(event),
        };
        self.send(window, message);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: LoopEvent) {
        match event {
            LoopEvent::Open {
                opening,
                ctx,
                send,
                inbox,
            } => {
                let Opening { key, builder, make } = opening;
                if self.quit.is_some() {
                    self.windows.gone(key);
                    return;
                }
                let make: MakeMain = Box::new(move |cx| Ok(make(cx)));
                if let Err(error) = self.create(event_loop, key, builder, make, ctx, send, inbox) {
                    log::error!("a window could not be made: {error}");
                    self.windows.gone(key);
                }
            }
            LoopEvent::Ended(window) => self.ended(event_loop, window),
            #[cfg(feature = "accesskit")]
            LoopEvent::AccessKit(event) => {
                self.send(event.window_id, ToWindow::AccessKit(event.window_event));
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(deadline) = self.quit else {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        };
        if self.running.is_empty() {
            event_loop.exit();
        } else if deadline <= Instant::now() {
            log::warn!("{} windows did not end in time", self.running.len());
            event_loop.exit();
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
        }
    }
}

/// Tells the main thread that a window's thread is at its end.
struct Ended {
    proxy: EventLoopProxy<LoopEvent>,
    id: WindowId,
}

impl Drop for Ended {
    fn drop(&mut self) {
        // the loop has ended: nobody waits
        let _ = self.proxy.send_event(LoopEvent::Ended(self.id));
    }
}
