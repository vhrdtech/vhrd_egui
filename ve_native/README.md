# ve_native

The eframe `NativeOptions` and the event loop every vhrd egui app starts from (PLT-11, PLT-24, PLT-25). Build the app's options on top of them:

```rust
let options = eframe::NativeOptions {
    viewport: egui::ViewportBuilder::default().with_app_id("my_app"),
    renderer: eframe::Renderer::Wgpu,
    ..ve_native::native_options()
};
ve_native::run_native("my_app", options, Box::new(|cc| Ok(Box::new(MyApp::new(cc)))))
```

## Why

Hyprland and other wlroots compositors stop sending frame callbacks to a window on a hidden workspace. A swap with vsync (glow with `vsync`, wgpu with `PresentMode::AutoVsync` or `Fifo`) waits for the next callback, so the event loop blocks until the workspace is shown again, and the compositor flags the app as not responding. eframe's defaults have vsync on.

`native_options()` turns vsync off when the app runs on Wayland (`WAYLAND_DISPLAY` or `WAYLAND_SOCKET` set, the way winit picks its backend): glow swaps without waiting, wgpu presents `AutoNoVsync`. X11, Windows and macOS keep vsync. egui still paints only when asked, so an idle window costs nothing. With wgpu, winit still holds each redraw until the next frame callback, so a visible window keeps the display rate; glow has no such hold, so a glow app that repaints every frame paces itself with `request_repaint_after`.

## Hidden windows

eframe draws the app's other windows inside the main window's frame, and on Wayland that frame waits for the compositor to show the main window. `run_native` keeps them apart: a window that is seen goes on whichever other one is hidden, a hidden main window is not painted, and with every window hidden only `App::logic` runs, at most ten times a second. Put work that must go on, such as emptying queues, into `logic`.

Open the app's other windows with `ve_native::show_window` instead of `Context::show_viewport_immediate`: a hidden one is then neither run nor painted. On X11, Windows and macOS both do what eframe does. `just hidden-windows` prints frame rates with and without the runner on a headless sway.

## Windows that do not wait for each other

With `run_native` all windows are drawn in one frame, so a slow one slows them all. `run_windows` gives each window a thread and an egui `Context` of its own on Wayland with the wgpu renderer. Elsewhere the same app runs with eframe drawing all windows.

```rust
ve_native::run_windows("my_app", options, |cx| {
    let (send, take) = std::sync::mpsc::channel();
    let log = WindowKey::new("log");
    let builder = egui::ViewportBuilder::default().with_title("Log");
    cx.windows.open(log, builder, |_| Box::new(LogWindow { take }));
    Ok(Box::new(Main { log: cx.windows.handle(log), send }))
})
```

- `Main` and `LogWindow` implement `WindowApp`. Each is made on its window's thread and stays there, so it need not be `Send`.
- Windows share state through channels and `Arc`s. After sending, call `WindowHandle::wake`.
- Theme, zoom and fonts belong to a `Context`: change them with `Windows::for_each_context`.
- egui's `show_viewport_immediate` and `show_window` still draw in the frame of the window that calls them.

## Input method echoes

With a text field focused, egui-winit sends the field's place to the input method on every frame that had input. fcitx5 behind Hyprland answers each time, and winit turns the answer into an empty `Preedit`, which is input again: the app repaints without end while a field has the focus. `ImeEchoFilter` drops those empty preedits and commits while nothing is being composed (PLT-17). Run it from the app's raw input hook; `ve_app::Shell` already does:

```rust
fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
    self.ime.filter(raw); // self.ime: ve_native::ImeEchoFilter
}
```

## Features

| Feature | Sets |
|---|---|
| `glow` (default) | `glow_options.vsync` |
| `wgpu` (default) | `wgpu_options.surface.present_mode`, a thread per window in `run_windows` |
| `persistence` | `run_windows` saves the app's state, as eframe's feature of that name |
| `accesskit` | `run_windows` serves screen readers, as eframe's feature of that name |

An app on one renderer turns off the default features and names its own, e.g. `default-features = false, features = ["wgpu"]`. A renderer the crate is built without keeps eframe's vsync, so name every renderer the app can use. Without either feature only `Session` is there, for a host that drives wgpu itself (`ve_phosphor`).
