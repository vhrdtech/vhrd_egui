//! The app's windows inside an eframe app: the main one is eframe's, the others are drawn in its frame.

use std::sync::Mutex;
use std::time::Duration;

use eframe::{AppCreator, Storage};
use egui::{
    Context, FullOutput, Id, Plugin, RawInput, Ui, ViewportBuilder, ViewportCommand, ViewportIdSet,
    Visuals,
};

use super::{AppError, Host, WindowApp, WindowCx, WindowFrame, WindowKey, Windows, lock};

/// The app as eframe takes it, with every window in one context: for the web, for tests, and for an app that calls
/// [`crate::run_native`] itself. [`crate::run_windows`] uses it where windows have no threads.
pub fn app_creator<'a>(
    make: impl FnOnce(&WindowCx<'_>) -> Result<Box<dyn WindowApp>, AppError> + 'a,
) -> AppCreator<'a> {
    Box::new(move |cc| {
        let ctx = cc.egui_ctx.clone();
        ctx.add_plugin(NoteCancels);
        let host = Host::Hosted {
            ctx: ctx.clone(),
            asked: Mutex::default(),
        };
        let windows = Windows::new(ctx.clone(), host);
        #[cfg(feature = "wgpu")]
        super::gpu::keep(&ctx, cc.wgpu_render_state.clone());
        let app = make(&WindowCx {
            egui_ctx: ctx.clone(),
            key: WindowKey::MAIN,
            windows: windows.clone(),
            storage: cc.storage,
            #[cfg(feature = "wgpu")]
            render_state: cc.wgpu_render_state.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            winit_window: cc.winit_window().cloned(),
        })?;
        Ok(Box::new(Hosted {
            app,
            others: Vec::new(),
            windows,
            #[cfg(feature = "wgpu")]
            ctx,
            #[cfg(feature = "wgpu")]
            render_state: cc.wgpu_render_state.clone(),
        }))
    })
}

struct Other {
    key: WindowKey,
    builder: ViewportBuilder,
    app: Box<dyn WindowApp>,
}

struct Hosted {
    app: Box<dyn WindowApp>,
    others: Vec<Other>,
    windows: Windows,
    #[cfg(feature = "wgpu")]
    ctx: Context,
    #[cfg(feature = "wgpu")]
    render_state: Option<eframe::egui_wgpu::RenderState>,
}

impl Hosted {
    /// Makes the apps of the windows asked for since the last pass.
    fn adopt(&mut self, storage: Option<&dyn Storage>) {
        let (ctx, asked) = match &self.windows.0.host {
            Host::Hosted { ctx, asked } => (ctx, asked),
            #[cfg(all(
                feature = "wgpu",
                unix,
                not(any(target_os = "macos", target_os = "ios", target_os = "android"))
            ))]
            Host::Threads(_) => return,
        };
        let asked = std::mem::take(&mut *lock(asked));
        for opening in asked {
            let app = (opening.make)(&WindowCx {
                egui_ctx: ctx.clone(),
                key: opening.key,
                windows: self.windows.clone(),
                storage,
                #[cfg(feature = "wgpu")]
                render_state: self.render_state.clone(),
                #[cfg(not(target_arch = "wasm32"))]
                winit_window: None,
            });
            self.others.push(Other {
                key: opening.key,
                builder: opening.builder,
                app,
            });
        }
    }
}

/// The frame of the window `key` for one pass, from the parts of a [`Hosted`] and eframe's own frame.
macro_rules! frame {
    ($hosted:ident, $key:expr, $frame:ident) => {
        WindowFrame {
            key: $key,
            windows: &$hosted.windows,
            // eframe's number covers every window it draws
            cpu_usage: $frame
                .info()
                .cpu_usage
                .filter(|_| $key == WindowKey::MAIN),
            #[cfg(not(target_arch = "wasm32"))]
            winit_window: $frame.winit_window().cloned(),
            storage: $frame.storage_mut().map(|s| s as &mut dyn Storage),
            #[cfg(feature = "wgpu")]
            render_state: $hosted.render_state.as_ref(),
            is_kept_open: false,
        }
    };
}

impl eframe::App for Hosted {
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.adopt(frame.storage());
        self.app
            .logic(ctx, &mut frame!(self, WindowKey::MAIN, frame));
        for other in &mut self.others {
            other.app.logic(ctx, &mut frame!(self, other.key, frame));
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let mut window = frame!(self, WindowKey::MAIN, frame);
        self.app.ui(ui, &mut window);
        if window.is_kept_open {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
        }
        let mut closed = Vec::new();
        for other in &mut self.others {
            let (mut asked, mut kept) = (false, false);
            crate::show_window(ui.ctx(), other.key.0, other.builder.clone(), |ui, _| {
                // only the first pass of a frame sees the events
                asked |= ui.input(|i| i.viewport().close_requested());
                let mut window = frame!(self, other.key, frame);
                other.app.ui(ui, &mut window);
                kept |= window.is_kept_open;
            });
            let is_cancelled = take_cancels(ui.ctx()).contains(&other.key.0);
            if asked && !kept && !is_cancelled {
                closed.push(other.key);
            }
        }
        for key in closed {
            self.windows.gone(key);
            let at = self.others.iter().position(|o| o.key == key);
            if let Some(mut other) = at.map(|at| self.others.remove(at)) {
                if let Some(storage) = frame.storage_mut() {
                    other.app.save(storage);
                }
                other.app.on_exit();
            }
            // the window goes after a pass that no longer shows it
            ui.ctx().request_repaint();
        }
    }

    fn save(&mut self, storage: &mut dyn Storage) {
        self.app.save(storage);
        for other in &mut self.others {
            other.app.save(storage);
        }
    }

    fn auto_save_interval(&self) -> Duration {
        self.app.auto_save_interval()
    }

    fn clear_color(&self, visuals: &Visuals) -> [f32; 4] {
        self.app.clear_color(visuals)
    }

    fn persist_egui_memory(&self) -> bool {
        self.app.persist_egui_memory()
    }

    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        self.app.raw_input(ctx, input);
    }
}

/// eframe's `on_exit` has another signature when some crate turns its glow renderer on; it drops the app right after.
impl Drop for Hosted {
    fn drop(&mut self) {
        for other in &mut self.others {
            other.app.on_exit();
        }
        self.app.on_exit();
        #[cfg(feature = "wgpu")]
        super::gpu::forget(&self.ctx);
    }
}

fn cancels() -> Id {
    Id::new("ve_native::cancels")
}

/// The windows that declined to close since the last call.
fn take_cancels(ctx: &Context) -> ViewportIdSet {
    ctx.data_mut(|d| d.remove_temp(cancels()))
        .unwrap_or_default()
}

/// Notes which windows sent [`ViewportCommand::CancelClose`]: eframe looks at the main window's alone.
struct NoteCancels;

impl Plugin for NoteCancels {
    fn debug_name(&self) -> &'static str {
        "ve_native::NoteCancels"
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        let is_cancel = |c: &ViewportCommand| matches!(c, ViewportCommand::CancelClose);
        for (id, window) in &output.viewport_output {
            if window.commands.iter().any(is_cancel) {
                ctx.data_mut(|d| {
                    d.get_temp_mut_or_default::<ViewportIdSet>(cancels())
                        .insert(*id);
                });
            }
        }
    }
}
