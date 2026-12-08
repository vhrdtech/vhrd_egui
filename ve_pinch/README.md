# ve_pinch

A trackpad pinch on Wayland as egui's zoom (`egui::Event::Zoom`), so `InputState::zoom_delta` sees it as it does on macOS.

winit 0.30 makes a pinch event only on macOS and iOS. A Wayland compositor sends a pinch only through the pointer gestures protocol (`zwp_pointer_gestures_v1`), and only to the client whose surface has the pointer, so a second connection never gets one. `Pinch::start` therefore binds the protocol on the connection winit opened, on an event queue of its own read by a thread of its own, and `Pinch::feed` hands the zoom made since the last frame to egui's raw input.

```rust
struct App { pinch: ve_pinch::Pinch }

// in eframe's app creator
let app = App { pinch: ve_pinch::Pinch::start(cc) };

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.pinch.feed(raw_input);
    }
    // ...
}
```

Elsewhere, on X11 and without the protocol, `start` gives a `Pinch` that feeds nothing. The crate holds the workspace's second unsafe code: the call that shares winit's display. eframe keeps winit's event loop, which owns the display, for the life of the thread that runs it, and drops the app inside that loop; `Pinch`'s drop stops and joins the reader thread. Keep the `Pinch` in the app: a `Pinch` leaked past the end of eframe's thread would read a closed display.
