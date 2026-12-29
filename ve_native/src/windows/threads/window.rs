//! One window on its thread: input, passes, painting, saving. It draws only on winit's redraw, which comes once its last
//! frame was shown, so it never waits for the compositor, and no other window waits for it.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Instant;

#[cfg(feature = "persistence")]
use eframe::Storage;
use egui::{
    Context, FullOutput, LogicOutput, RawInput, TexturesDelta, ViewportCommand, ViewportEvent,
    ViewportId, ViewportInfo,
};
use egui_winit::ActionRequested;
use winit::event::WindowEvent;
use winit::window::Window;

use super::MakeMain;
use super::pace::{Act, Pace};
use super::painter::{Graphics, Painter};
use crate::windows::{AppError, WindowApp, WindowCx, WindowFrame, WindowKey, Windows};

/// The keys eframe saves the window's place and egui's memory under.
#[cfg(feature = "persistence")]
pub(super) const WINDOW: &str = "window";
#[cfg(feature = "persistence")]
pub(super) const EGUI_MEMORY: &str = "egui";

/// What a window's thread is told.
pub(super) enum ToWindow {
    /// Any but the redraw.
    Event(WindowEvent),
    /// winit's redraw, let go when the window had presented at least `presented` frames.
    Redraw { presented: u64 },
    /// Its context wants a frame at `when`; `pass`: the passes it had run by then.
    Repaint { when: Instant, pass: u64 },
    #[cfg(feature = "accesskit")]
    AccessKit(egui_winit::accesskit_winit::WindowEvent),
    /// The app ends: save and go.
    Quit,
}

/// What the main thread makes of a window.
pub(super) struct Parts {
    pub(super) key: WindowKey,
    pub(super) ctx: Context,
    pub(super) window: Arc<Window>,
    pub(super) input: egui_winit::State,
    pub(super) is_transparent: bool,
    pub(super) presented: Arc<AtomicU64>,
    pub(super) windows: Windows,
    pub(super) graphics: Arc<Graphics>,
    #[cfg(feature = "persistence")]
    pub(super) store: Option<super::store::Store>,
    #[cfg(feature = "persistence")]
    pub(super) persist_window: bool,
    /// Where the window was when it was saved last, by the run before too.
    #[cfg(feature = "persistence")]
    pub(super) place: Option<egui_winit::WindowSettings>,
}

impl Parts {
    /// Shows the window with its first frame.
    fn show(&self) {
        #[cfg(feature = "persistence")]
        if let Some(place) = &self.place {
            place.before_first_show(&self.window);
        }
        self.window.set_visible(true);
        #[cfg(feature = "persistence")]
        if let Some(place) = &self.place {
            place.after_first_show(&self.window);
        }
    }
}

struct Running {
    // dropped in this order: the app may hold GPU resources, the painter the window's surface
    app: Box<dyn WindowApp>,
    painter: Painter,
    parts: Parts,
    info: ViewportInfo,
    pace: Pace,
    started: Instant,
    saved: Instant,
    cpu_usage: Option<f32>,
    /// Asked for by the last pass, done in the next.
    actions: Vec<ActionRequested>,
    /// Input of ticks, which run no pass.
    held: RawInput,
    /// Textures of passes that were not painted.
    textures: TexturesDelta,
    /// Told to close, and no pass has run since.
    is_closing: bool,
    is_shown: bool,
    is_ended: bool,
}

/// Runs the window until it closes.
pub(super) fn run(
    parts: Parts,
    make: MakeMain,
    inbox: &Receiver<ToWindow>,
) -> Result<(), AppError> {
    let ctx = parts.ctx.clone();
    let result = Running::new(parts, make).map(|running| running.go(inbox));
    // whoever still holds the context wakes nobody
    ctx.set_request_repaint_callback(|_| {});
    super::super::gpu::forget(&ctx);
    result
}

impl Running {
    fn new(mut parts: Parts, make: MakeMain) -> Result<Self, AppError> {
        let painter = Painter::new(
            parts.ctx.clone(),
            Arc::clone(&parts.window),
            Arc::clone(&parts.graphics),
            parts.is_transparent,
            Arc::clone(&parts.presented),
        )?;
        parts.input.set_max_texture_side(painter.max_texture_side());
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &parts.ctx, &parts.window, true);
        // the app may ask for the scale as it is made
        let pixels_per_point = egui_winit::pixels_per_point(&parts.ctx, &parts.window);
        parts.ctx.input_mut(|i| {
            i.raw.viewports.insert(ViewportId::ROOT, info.clone());
            i.pixels_per_point = pixels_per_point;
        });
        #[cfg(feature = "persistence")]
        let storage = parts.store.as_ref().map(|s| s as &dyn Storage);
        #[cfg(not(feature = "persistence"))]
        let storage = None;
        super::super::gpu::keep(&parts.ctx, Some(painter.render_state.clone()));
        let app = make(&WindowCx {
            egui_ctx: parts.ctx.clone(),
            key: parts.key,
            windows: parts.windows.clone(),
            storage,
            render_state: Some(painter.render_state.clone()),
            winit_window: Some(Arc::clone(&parts.window)),
        })?;
        let now = Instant::now();
        Ok(Self {
            app,
            painter,
            parts,
            info,
            pace: Pace::new(now),
            started: now,
            saved: now,
            cpu_usage: None,
            actions: Vec::new(),
            held: RawInput::default(),
            textures: TexturesDelta::default(),
            is_closing: false,
            is_shown: false,
            is_ended: false,
        })
    }

    fn go(mut self, inbox: &Receiver<ToWindow>) {
        while !self.is_ended {
            let first = match self.pace.wake() {
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(wake) => inbox.recv_timeout(wake.saturating_duration_since(Instant::now())),
            };
            match first {
                Ok(message) => self.take(message),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            // all of them: the redraw may be behind the input it is to show
            for message in inbox.try_iter() {
                self.take(message);
            }
            if self.is_ended {
                break;
            }
            match self.pace.due(Instant::now()) {
                Some(Act::Ask) => self.parts.window.request_redraw(),
                Some(Act::Draw) => self.frame(true),
                // the app answers a request to close in its ui, seen or not
                Some(Act::Tick) if !self.is_closing => self.tick(),
                Some(Act::Tick) | None => {}
            }
            if self.is_closing && self.pace.is_hidden() {
                self.frame(false);
            }
        }
        self.end();
    }

    fn take(&mut self, message: ToWindow) {
        let now = Instant::now();
        match message {
            ToWindow::Redraw { presented } if presented == self.painter.presented() => {
                self.pace.redraw();
            }
            ToWindow::Redraw { .. } => self.pace.redraw_too_early(now),
            ToWindow::Event(event) => self.event(&event, now),
            ToWindow::Repaint { when, pass } => {
                // as eframe: a pass that began after the request has served it
                let passes = self.parts.ctx.cumulative_pass_nr_for(ViewportId::ROOT);
                if passes == pass || passes == pass + 1 {
                    self.pace.want(when);
                }
            }
            #[cfg(feature = "accesskit")]
            ToWindow::AccessKit(event) => {
                use egui_winit::accesskit_winit::WindowEvent as Asked;
                match event {
                    Asked::InitialTreeRequested => self.parts.ctx.enable_accesskit(),
                    Asked::ActionRequested(action) => {
                        self.parts.input.on_accesskit_action_request(action);
                    }
                    Asked::AccessibilityDeactivated => self.parts.ctx.disable_accesskit(),
                }
                self.pace.want(now);
            }
            ToWindow::Quit => self.is_ended = true,
        }
    }

    fn event(&mut self, event: &WindowEvent, now: Instant) {
        match event {
            WindowEvent::Resized(size) => {
                self.painter.resize(*size);
                self.pace.want(now);
            }
            WindowEvent::CloseRequested => {
                self.info.events.push(ViewportEvent::Close);
                self.is_closing = true;
                self.pace.want(now);
            }
            _ => {}
        }
        let answer = self.parts.input.on_window_event(&self.parts.window, event);
        if answer.repaint {
            self.pace.want(now);
        }
    }

    /// The input since the last pass.
    fn input(&mut self) -> RawInput {
        let parts = &mut self.parts;
        egui_winit::update_viewport_info(&mut self.info, &parts.ctx, &parts.window, false);
        self.info.occluded = Some(self.pace.is_hidden());
        let mut input = std::mem::take(&mut self.held);
        input.append(parts.input.take_egui_input(&parts.window));
        input.time = Some(self.started.elapsed().as_secs_f64());
        input.viewports = std::iter::once((ViewportId::ROOT, self.info.clone())).collect();
        self.info.events.clear();
        self.app.raw_input(&parts.ctx, &mut input);
        input
    }

    /// The app and what its calls get.
    fn app(&mut self) -> (&mut dyn WindowApp, WindowFrame<'_>) {
        #[cfg(feature = "persistence")]
        let storage = self.parts.store.as_mut().map(|s| s as &mut dyn Storage);
        #[cfg(not(feature = "persistence"))]
        let storage = None;
        let frame = WindowFrame {
            key: self.parts.key,
            windows: &self.parts.windows,
            storage,
            render_state: Some(&self.painter.render_state),
            cpu_usage: self.cpu_usage,
            winit_window: Some(self.parts.window.clone()),
            is_kept_open: false,
        };
        (&mut *self.app, frame)
    }

    /// Runs a pass; `is_painted`: the redraw came. Without it presenting would wait for the compositor.
    fn frame(&mut self, is_painted: bool) {
        let start = Instant::now();
        self.pace.runs(start);
        self.is_closing = false;
        let input = self.input();
        let is_close_asked = input.viewport().close_requested();
        let ctx = self.parts.ctx.clone();
        let (app, mut frame) = self.app();
        let output = ctx.run_ui(input, |ui| {
            app.logic(ui.ctx(), &mut frame);
            app.ui(ui, &mut frame);
        });
        let is_kept_open = frame.is_kept_open;
        let FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            mut viewport_output,
        } = output;
        self.textures.append(textures_delta);
        let parts = &mut self.parts;
        parts
            .input
            .handle_platform_output(&parts.window, platform_output);
        let mut waited = 0.0;
        if is_painted {
            let mut shots = Vec::new();
            self.actions.retain(|action| match action {
                ActionRequested::Screenshot(data) => {
                    shots.push(data.clone());
                    false
                }
                _ => true,
            });
            let shapes = ctx.tessellate(shapes, pixels_per_point);
            waited = self.painter.paint(
                pixels_per_point,
                self.app.clear_color(&ctx.global_style().visuals),
                &shapes,
                &mut self.textures,
                shots,
            );
            if !std::mem::replace(&mut self.is_shown, true) {
                parts.show();
            }
        }
        let commands = viewport_output
            .remove(&ViewportId::ROOT)
            .map(|v| v.commands)
            .unwrap_or_default();
        let is_kept_open = is_kept_open || commands.contains(&ViewportCommand::CancelClose);
        self.carry_out(commands);
        self.is_ended = is_close_asked && !is_kept_open;
        self.cpu_usage = Some(start.elapsed().as_secs_f32() - waited);
        self.autosave();
    }

    /// Runs the app's logic alone: nobody sees the window.
    fn tick(&mut self) {
        self.pace.runs(Instant::now());
        let input = self.input();
        let ctx = self.parts.ctx.clone();
        let (app, mut frame) = self.app();
        let LogicOutput {
            platform_output,
            mut viewport_commands,
        } = ctx.run_logic(&input, |ctx| app.logic(ctx, &mut frame));
        self.held = input;
        let parts = &mut self.parts;
        parts
            .input
            .handle_platform_output(&parts.window, platform_output);
        let commands = viewport_commands.remove(&ViewportId::ROOT);
        self.carry_out(commands.unwrap_or_default());
        self.autosave();
    }

    fn carry_out(&mut self, commands: Vec<ViewportCommand>) {
        let parts = &mut self.parts;
        egui_winit::process_viewport_commands(
            &parts.ctx,
            &mut self.info,
            commands,
            &parts.window,
            &mut self.actions,
        );
        let events = &mut parts.input.egui_input_mut().events;
        let mut is_paste = false;
        self.actions.retain(|action| {
            match action {
                ActionRequested::Screenshot(_) => return true, // of the next frame
                // a hidden window runs the app's logic alone
                ActionRequested::PaintWhileHidden => {}
                ActionRequested::Cut => events.push(egui::Event::Cut),
                ActionRequested::Copy => events.push(egui::Event::Copy),
                ActionRequested::Paste => is_paste = true,
            }
            false
        });
        if is_paste && let Some(text) = parts.input.clipboard_text().filter(|t| !t.is_empty()) {
            let paste = egui::Event::Paste(text.replace("\r\n", "\n"));
            parts.input.egui_input_mut().events.push(paste);
        }
        self.is_closing = self.info.events.contains(&ViewportEvent::Close);
        let has_input = !parts.input.egui_input().events.is_empty();
        if self.is_closing || has_input || !self.actions.is_empty() {
            self.pace.want(Instant::now());
        }
    }

    fn autosave(&mut self) {
        if self.saved.elapsed() > self.app.auto_save_interval() {
            self.save();
        }
    }

    #[cfg(not(feature = "persistence"))]
    fn save(&mut self) {
        self.saved = Instant::now();
    }

    #[cfg(feature = "persistence")]
    fn save(&mut self) {
        self.saved = Instant::now();
        let parts = &mut self.parts;
        let Some(store) = &mut parts.store else {
            return;
        };
        if parts.key == WindowKey::MAIN {
            if parts.persist_window {
                let zoom = parts.ctx.zoom_factor();
                let place = egui_winit::WindowSettings::from_window(
                    zoom,
                    &parts.window,
                    parts.place.map(|place| place.normal_geometry()),
                );
                eframe::set_value(store, WINDOW, &place);
                parts.place = Some(place);
            }
            if self.app.persist_egui_memory() {
                let memory = parts.ctx.memory(Clone::clone);
                eframe::set_value(store, EGUI_MEMORY, &memory);
            }
        }
        self.app.save(store);
        store.flush();
    }

    fn end(mut self) {
        // the same key can be opened again from here on
        self.parts.windows.gone(self.parts.key);
        self.save();
        self.app.on_exit();
        // egui complains about textures nobody painted
        self.textures.clear();
    }
}
