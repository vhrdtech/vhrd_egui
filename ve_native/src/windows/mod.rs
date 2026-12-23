//! An app of windows that do not wait for each other (PLT-25).
//!
//! [`run_windows`] runs the main window and [`Windows::open`] opens others, from any thread. What a window shows is a
//! [`WindowApp`]. On Wayland with the wgpu renderer each window has a thread, an [`egui::Context`] and a renderer of
//! its own (`threads/`); everywhere else eframe hosts the main window and the others are drawn inside its frame
//! (`hosted.rs`). The app is written once for both.

use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use eframe::Storage;
#[cfg(feature = "wgpu")]
use eframe::egui_wgpu::RenderState;
use egui::{Context, RawInput, Ui, ViewportBuilder, ViewportCommand, ViewportId, Visuals};

#[cfg(feature = "wgpu")]
mod gpu;
mod hosted;
#[cfg(all(
    feature = "wgpu",
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod threads;

#[cfg(feature = "wgpu")]
pub use gpu::render_state;
pub use hosted::app_creator;

/// Why an app could not be made.
pub type AppError = Box<dyn std::error::Error + Send + Sync>;

/// What a window runs.
///
/// It is made on the thread of its window and stays there, so it need not be `Send`. Windows share state through
/// channels and `Arc`s of the app; wake the other window with [`WindowHandle::wake`] after sending.
pub trait WindowApp {
    /// Runs before each [`Self::ui`], and while the window is hidden when a repaint is asked for, at most ten times a
    /// second. Work that must go on belongs here.
    fn logic(&mut self, ctx: &Context, window: &mut WindowFrame<'_>) {
        let _ = (ctx, window);
    }

    /// Draws the window. Told to close ([`egui::ViewportInfo::close_requested`]), the window closes after this pass
    /// unless it sends [`ViewportCommand::CancelClose`] or calls [`WindowFrame::keep_open`]. That pass also runs in a
    /// hidden window, without being painted.
    fn ui(&mut self, ui: &mut Ui, window: &mut WindowFrame<'_>);

    /// Changes the input before a pass. Where eframe draws the windows, only that of the main one.
    fn raw_input(&mut self, ctx: &Context, input: &mut RawInput) {
        let _ = (ctx, input);
    }

    /// Saves the window's state: every [`Self::auto_save_interval`] and when it closes. All windows share one store,
    /// so each uses keys of its own. Runs only with the feature `persistence`.
    fn save(&mut self, store: &mut dyn Storage) {
        let _ = store;
    }

    /// The window has closed, or the app ends.
    fn on_exit(&mut self) {}

    /// The time between two [`Self::save`]s; the main window's counts where eframe draws the windows.
    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(30)
    }

    /// The colour behind the ui, as [`eframe::App::clear_color`].
    fn clear_color(&self, visuals: &Visuals) -> [f32; 4] {
        let _ = visuals;
        egui::Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32()
    }

    /// Whether egui's memory is saved along; asked of the main window only.
    fn persist_egui_memory(&self) -> bool {
        true
    }
}

/// Names a window of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowKey(ViewportId);

impl WindowKey {
    /// The window [`run_windows`] opens; the app ends when it closes.
    pub const MAIN: Self = Self(ViewportId::ROOT);

    /// The window named by `source`, such as `("project", id)`.
    #[must_use]
    pub fn new(source: impl Hash + std::fmt::Debug) -> Self {
        Self(ViewportId::from_hash_of(source))
    }
}

/// What a window's app is made from.
#[non_exhaustive]
pub struct WindowCx<'a> {
    /// The window's own context; where eframe draws the windows, the one they share.
    pub egui_ctx: Context,
    /// Which window it is.
    pub key: WindowKey,
    /// Opens and reaches the app's other windows.
    pub windows: Windows,
    /// The state saved last time; `None` without the feature `persistence`.
    pub storage: Option<&'a dyn Storage>,
    /// The GPU. All windows share the device; on threads each has its own renderer, so its own paint resources.
    #[cfg(feature = "wgpu")]
    pub render_state: Option<RenderState>,
    #[cfg(not(target_arch = "wasm32"))]
    winit_window: Option<Arc<winit::window::Window>>,
}

impl WindowCx<'_> {
    /// The OS window; `None` in a test and for a window that eframe has not made yet.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn winit_window(&self) -> Option<&Arc<winit::window::Window>> {
        self.winit_window.as_ref()
    }
}

/// The window an app runs in, for one pass.
pub struct WindowFrame<'a> {
    key: WindowKey,
    windows: &'a Windows,
    storage: Option<&'a mut dyn Storage>,
    #[cfg(feature = "wgpu")]
    render_state: Option<&'a RenderState>,
    cpu_usage: Option<f32>,
    #[cfg(not(target_arch = "wasm32"))]
    winit_window: Option<Arc<winit::window::Window>>,
    is_kept_open: bool,
}

impl WindowFrame<'_> {
    /// Which window it is.
    #[must_use]
    pub fn key(&self) -> WindowKey {
        self.key
    }

    /// Opens and reaches the app's other windows.
    #[must_use]
    pub fn windows(&self) -> &Windows {
        self.windows
    }

    /// The viewport of this window in its context, also in [`WindowApp::logic`], which eframe runs for all windows in
    /// the main one's.
    #[must_use]
    pub fn viewport(&self) -> ViewportId {
        self.windows
            .find(self.key)
            .map_or(ViewportId::ROOT, |(_, viewport)| viewport)
    }

    /// Whether nobody sees this window: it is minimized or covered, and only its logic runs.
    #[must_use]
    pub fn is_hidden(&self, ctx: &Context) -> bool {
        let viewport = self.viewport();
        ctx.input(|i| {
            let window = i.raw.viewports.get(&viewport);
            window.is_some_and(|w| w.visible() == Some(false))
        })
    }

    /// Where the app's state is saved; `None` without the feature `persistence`.
    pub fn storage_mut(&mut self) -> Option<&mut dyn Storage> {
        match &mut self.storage {
            Some(storage) => Some(&mut **storage),
            None => None,
        }
    }

    /// The GPU, as in [`WindowCx::render_state`].
    #[cfg(feature = "wgpu")]
    #[must_use]
    pub fn render_state(&self) -> Option<&RenderState> {
        self.render_state
    }

    /// Seconds the CPU took for the last frame, without waiting for the display. `None` for the other windows where
    /// eframe draws them: its number is the main one's, with all the others in it.
    #[must_use]
    pub fn cpu_usage(&self) -> Option<f32> {
        self.cpu_usage
    }

    /// The refresh rate of the monitor the window is on, in hertz, asked of winit at each call. Where eframe draws the
    /// windows, that of the main one: all are drawn at its pace. `None` in a test, on the web and where the platform
    /// does not tell.
    #[must_use]
    pub fn refresh_hz(&self) -> Option<f32> {
        #[cfg(not(target_arch = "wasm32"))]
        return self
            .winit_window
            .as_ref()?
            .current_monitor()?
            .refresh_rate_millihertz()
            .map(hertz);
        #[cfg(target_arch = "wasm32")]
        None
    }

    /// Declines a request to close the window that this pass saw.
    pub fn keep_open(&mut self) {
        self.is_kept_open = true;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn hertz(millihertz: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a refresh rate in millihertz fits an f32"
    )]
    let millihertz = millihertz as f32;
    millihertz / 1000.0
}

type Make = Box<dyn FnOnce(&WindowCx<'_>) -> Box<dyn WindowApp> + Send>;

/// An open window: its context, and its name in it.
struct Entry {
    key: WindowKey,
    ctx: Context,
    viewport: ViewportId,
}

/// A window eframe is to draw.
struct Opening {
    key: WindowKey,
    builder: ViewportBuilder,
    make: Make,
}

enum Host {
    Hosted {
        asked: Mutex<Vec<Opening>>,
    },
    #[cfg(all(
        feature = "wgpu",
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    Threads(threads::Opener),
}

struct Inner {
    /// The main window first; empty once the app has ended. Contexts are held nowhere else, so a thread that keeps a
    /// [`WindowHandle`] keeps no context past the end (BAS-20).
    open: Mutex<Vec<Entry>>,
    host: Host,
}

/// Opens and reaches the windows of the app, from any thread; cheap to clone.
#[derive(Clone)]
pub struct Windows(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Windows {
    fn new(main: Context, host: Host) -> Self {
        let main = Entry {
            key: WindowKey::MAIN,
            ctx: main,
            viewport: ViewportId::ROOT,
        };
        Self(Arc::new(Inner {
            open: Mutex::new(vec![main]),
            host,
        }))
    }

    /// Opens a window that runs what `make` makes, on the window's thread. If `key` is open already, that window is
    /// raised and `make` is dropped.
    ///
    /// The window has the zoom of the main one. Its style and fonts are `make`'s to set up.
    pub fn open(
        &self,
        key: WindowKey,
        builder: ViewportBuilder,
        make: impl FnOnce(&WindowCx<'_>) -> Box<dyn WindowApp> + Send + 'static,
    ) -> WindowHandle {
        let handle = WindowHandle {
            key,
            windows: self.clone(),
        };
        let opening = Opening {
            key,
            builder,
            make: Box::new(make),
        };
        let mut open = lock(&self.0.open);
        if open.iter().any(|e| e.key == key) {
            drop(open);
            handle.raise();
            return handle;
        }
        match &self.0.host {
            Host::Hosted { asked } => {
                // no main window: the app has ended
                let Some(ctx) = open.first().map(|main| main.ctx.clone()) else {
                    return handle;
                };
                open.push(Entry {
                    key,
                    ctx: ctx.clone(),
                    viewport: key.0,
                });
                drop(open);
                lock(asked).push(opening);
                ctx.request_repaint_of(ViewportId::ROOT);
            }
            #[cfg(all(
                feature = "wgpu",
                unix,
                not(any(target_os = "macos", target_os = "ios", target_os = "android"))
            ))]
            Host::Threads(opener) => {
                let zoom = open.first().map(|main| main.ctx.zoom_factor());
                if let Some(ctx) = opener.open(opening, zoom) {
                    open.push(Entry {
                        key,
                        ctx,
                        viewport: ViewportId::ROOT,
                    });
                }
            }
        }
        handle
    }

    /// The window `key`, open or not.
    #[must_use]
    pub fn handle(&self, key: WindowKey) -> WindowHandle {
        WindowHandle {
            key,
            windows: self.clone(),
        }
    }

    /// The open windows, the main one first.
    #[must_use]
    pub fn keys(&self) -> Vec<WindowKey> {
        lock(&self.0.open).iter().map(|e| e.key).collect()
    }

    /// Runs `change` on each context of the app's windows once, for what they have in common: theme, zoom, fonts.
    /// Where eframe draws the windows there is only one.
    pub fn for_each_context(&self, mut change: impl FnMut(&Context)) {
        // outside the lock: `change` may open a window
        let contexts: Vec<Context> = lock(&self.0.open)
            .iter()
            .filter(|e| e.viewport == ViewportId::ROOT)
            .map(|e| e.ctx.clone())
            .collect();
        for ctx in &contexts {
            change(ctx);
        }
    }

    /// The app has ended: lets go of every context and of the windows still asked for.
    fn end(&self) {
        let open = std::mem::take(&mut *lock(&self.0.open));
        // outside the lock: what drops with them may ask for a window
        drop(open);
        match &self.0.host {
            Host::Hosted { asked } => {
                let asked = std::mem::take(&mut *lock(asked));
                drop(asked);
            }
            #[cfg(all(
                feature = "wgpu",
                unix,
                not(any(target_os = "macos", target_os = "ios", target_os = "android"))
            ))]
            Host::Threads(_) => {}
        }
    }

    fn gone(&self, key: WindowKey) {
        lock(&self.0.open).retain(|e| e.key != key);
    }

    fn find(&self, key: WindowKey) -> Option<(Context, ViewportId)> {
        let open = lock(&self.0.open);
        let entry = open.iter().find(|e| e.key == key)?;
        Some((entry.ctx.clone(), entry.viewport))
    }
}

impl std::fmt::Debug for Windows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Windows").field(&self.keys()).finish()
    }
}

/// Reaches one window from any thread. It names the window by its key: opened again under the same key, the handle
/// reaches the new one. On a window that is closed every call does nothing.
#[derive(Clone, Debug)]
pub struct WindowHandle {
    key: WindowKey,
    windows: Windows,
}

impl WindowHandle {
    /// Which window it is.
    #[must_use]
    pub fn key(&self) -> WindowKey {
        self.key
    }

    /// Whether the window is open, or about to be.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.windows.find(self.key).is_some()
    }

    /// Asks for a frame of the window, as after sending it something.
    pub fn wake(&self) {
        if let Some((ctx, viewport)) = self.windows.find(self.key) {
            ctx.request_repaint_of(viewport);
        }
    }

    /// Asks for the focus. On Wayland an app cannot take it: the window asks for attention there, and the compositor
    /// focuses it or marks it as urgent.
    pub fn raise(&self) {
        self.command(ViewportCommand::Focus);
        if crate::Session::detect() == crate::Session::Wayland {
            let attention = egui::UserAttentionType::Critical;
            self.command(ViewportCommand::RequestUserAttention(attention));
        }
    }

    /// Tells the window to close, as its close button does: the app may decline.
    pub fn close(&self) {
        self.command(ViewportCommand::Close);
    }

    /// Sends the window a command, such as a new title.
    pub fn command(&self, command: ViewportCommand) {
        if let Some((ctx, viewport)) = self.windows.find(self.key) {
            ctx.send_viewport_cmd_to(viewport, command);
        }
    }
}

/// Runs an app whose main window shows what `make` makes, until that window closes.
///
/// On Wayland with [`eframe::Renderer::Wgpu`] each window has a thread and an [`egui::Context`] of its own:
///
/// - a window's rate depends on nothing another window does, slow, hidden or at rest;
/// - a window repaints only when its own context asks for it;
/// - a hidden window runs [`WindowApp::logic`] only, when a repaint is asked for and at most ten times a second;
/// - egui's own `show_viewport_immediate` and `show_viewport_deferred` draw inside the window that calls them; use
///   [`Windows::open`] for an OS window;
/// - of `options`, `event_loop_builder` and `centered` do nothing.
///
/// On X11, Windows, macOS and with the glow renderer, [`crate::run_native`] runs the main window and the others are
/// drawn inside its frame, at its rate.
///
/// Start from [`crate::native_options`]. Call it on the main thread.
///
/// # Errors
/// As [`eframe::run_native`]: no event loop, no graphics for the main window, or `make`'s own error.
#[cfg(all(any(feature = "glow", feature = "wgpu"), not(target_arch = "wasm32")))]
pub fn run_windows(
    app_name: &str,
    options: eframe::NativeOptions,
    make: impl FnOnce(&WindowCx<'_>) -> Result<Box<dyn WindowApp>, AppError> + Send + 'static,
) -> eframe::Result {
    #[cfg(all(
        feature = "wgpu",
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    if crate::Session::detect() == crate::Session::Wayland
        && options.renderer == eframe::Renderer::Wgpu
    {
        return threads::run(app_name, options, Box::new(make));
    }
    crate::run_native(app_name, options, app_creator(make))
}
