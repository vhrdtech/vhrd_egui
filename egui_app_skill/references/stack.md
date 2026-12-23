# The vhrd egui stack and its versions

One egui version for the whole stack (vhrd_egui FEATURES.md PLT-1): `[workspace.dependencies]` in vhrd_egui's
`Cargo.toml` is the pin (egui, eframe, egui_kittest), every app and shared crate follows it. An app never bumps egui
alone; bumping the pin is a vhrd_egui change that says which apps then need porting.

| Repo | Role | egui |
|---|---|---|
| vhrd_egui | the platform: ve_basics, ve_native, ve_theme, ve_dash, ve_frame, ve_widget, ve_app, ve_template | 0.36 (pin) |
| egui_tabular | table widget (crates.io 0.2) | 0.36 |
| eventfull | timeline widget | 0.36 (port ) |
| (in-house app 1) | app | 0.36 |
| the mesh dashboard app | app | 0.36 |
| (in-house app 2) | app | 0.36 (port ) |
| (in-house app 3) | app, paused | 0.36 (port ) |

Ecosystem crates that go with egui 0.36: egui_extras 0.36, egui_plot 0.37, egui_tiles 0.17, egui-phosphor 0.14,
egui-notify 0.23, egui-toast 0.22, egui-file-dialog 0.15, egui_dock 0.21, egui_commonmark 0.25. Check a crate's
egui requirement before adding it: `curl -s https://crates.io/api/v1/crates/<name>/<ver>/dependencies -A x | jq`.

Porting notes (0.33 → 0.36): 0.34 deprecated panels on a `Context` (`Panel::top/left(..).show(ui, ..)` and
`CentralPanel::default().show(ui, ..)` instead; 0.36 deprecates `show_inside` for `show`), `Context::available_rect` / `used_size`, and
`eframe::App::update` in favour of `App::ui(&mut self, ui: &mut Ui, frame)`; 0.35 removed everything deprecated and
the `impl Into<f32>` arguments; 0.36 moved `Modifiers` out of `RawInput` (now an `Event`) and removed
`clip_rect_margin`. Ported examples: the mesh dashboard app's `src/app.rs`, egui_tabular.

## Windows

An app starts with `ve_native::run_windows` and its `App` is a `WindowApp` (vhrd_egui PLT-25). It is written once:

| Platform | What draws a window |
|---|---|
| Wayland with the wgpu renderer | a thread, an egui `Context` and a renderer per window: none waits for another |
| X11, Windows, macOS, the glow renderer | eframe, every window in the main one's frame and `Context` |
| the web, tests | the same, through `ve_native::app_creator` |

### A second window

```rust
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use ve_native::{WindowApp, WindowFrame, WindowHandle, WindowKey};

/// The main window's end of the log window.
struct Log {
    window: WindowHandle,
    lines: SyncSender<String>,
}

fn open_log(ui: &egui::Ui, window: &WindowFrame<'_>) -> Log {
    let (lines, take) = sync_channel(256); // bounded: a window that stands still holds no more than this
    let main = ui.ctx().clone();
    let builder = egui::ViewportBuilder::default().with_title("Log").with_app_id(APP_ID);
    let window = window.windows().open(WindowKey::new("log"), builder, move |cx| {
        ve_theme::copy_look(&main, &cx.egui_ctx); // fonts, styles and theme are the context's own
        Box::new(LogWindow { take, shown: Vec::new() })
    });
    Log { window, lines }
}

impl Log {
    /// `false`: the window has not taken the last lines yet, or is closed.
    fn send(&self, line: String) -> bool {
        match self.lines.try_send(line) {
            Ok(()) => {
                self.window.wake(); // nothing else repaints it
                true
            }
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => false,
        }
    }
}

/// Made on its window's thread and kept there, so it need not be `Send`.
struct LogWindow {
    take: Receiver<String>,
    shown: Vec<String>,
}

impl WindowApp for LogWindow {
    fn logic(&mut self, _ctx: &egui::Context, _window: &mut WindowFrame<'_>) {
        self.shown.extend(self.take.try_iter()); // runs while the window is hidden too
    }

    fn ui(&mut self, ui: &mut egui::Ui, _window: &mut WindowFrame<'_>) {
        egui::CentralPanel::default().show(ui, |ui| {
            for line in &self.shown {
                ui.label(line);
            }
        });
    }
}
```

- Open it on a click, not in every frame. A key that is open already raises that window and drops the new `make`, with
  the channel end in it: ask `window.windows().handle(key).is_open()` first.
- A window opened before the main one's first frame has no look to copy yet: call `ve_theme::setup` and
  `ve_basics::setup_labels` in its `make`, as `main.rs` does.
- The window closes on its close button. To decline, call `window.keep_open()` in the `ui` pass that sees
  `close_requested()`. The app ends when the main window closes.
- `show_viewport_immediate`, `show_viewport_deferred` and `ve_native::show_window` draw in the frame of the window
  that calls them. They are not for new code.

### Shared state

- What one window tells another goes through a bounded channel, then `WindowHandle::wake`. A `WindowHandle` is
  `Send`: a worker thread wakes a window with it too.
- A `ve_app` widget gives its thread `ve_basics::Repainter::new(ctx.clone())` and makes a new one in `Widget::moved`:
  the widget may be in another window then. `shell.repainter()` wakes the main window only.
- What several windows read is an `Arc<Mutex<..>>` or an `Arc` snapshot of the app. Hold a lock for a copy, never
  while drawing: a window that waits for the lock waits for the other window again.
- All windows share one store. Each `save` writes keys of its own; `eframe::APP_KEY` is the main window's.

### One egui memory per window

- `ctx.data`, open popups, collapsed headers, scroll positions and focus belong to one window where it has a context of
  its own, and are shared where eframe draws the windows. Count on neither: share through the app's own state, and
  salt ids with `window.key()` where two windows show the same thing.
- `ctx.request_repaint()` wakes only its own window.
- Theme, zoom and fonts of all windows change with `window.windows().for_each_context(|ctx| ..)`.
- Textures and paint resources belong to one window. Each window loads its own.
- Only the main window's egui memory is saved.

## Where the crates come from

The apps take the vhrd_egui crates from git (`ssh://git@github.com/vhrdtech/vhrd_egui.git`) or, while working on
both, from a path (`ve_template new --vhrd-egui <checkout>`). Landing vhrd_egui bumps its version; apps pick up main
with `cargo update -p ve_basics` (and the other ve_ crates).
