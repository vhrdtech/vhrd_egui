# Headless UI tests with egui_kittest

egui_kittest runs egui or a whole app (`WindowApp`) without a window. It **can click, type, drag, hover, scroll,
step frames, query widgets through AccessKit and compare wgpu-rendered image snapshots.** Never open a real window
to check UI behaviour, and never say kittest cannot send clicks: the pattern below does.

```toml
[dev-dependencies]
egui_kittest = { version = "0.36", features = ["eframe", "snapshot", "wgpu"] }
```

```rust
use egui::{Context, Ui, vec2};
use egui_kittest::{Harness, kittest::Queryable};

/// `app_creator` gives a boxed app, the harness wants a type.
struct Host(Box<dyn eframe::App>);

impl eframe::App for Host {
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.0.logic(ctx, frame);
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.0.ui(ui, frame);
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.0.save(storage);
    }
}

fn harness() -> Harness<'static, Host> {
    Harness::builder()
        .with_size(vec2(900.0, 600.0))
        .build_eframe(|cc| {
            let make = ve_native::app_creator(|cx| { // the real App, same setup as main()
                ve_theme::setup(&cx.egui_ctx);
                ve_basics::setup_labels(&cx.egui_ctx);
                Ok(Box::new(App::new(cx, None)))
            });
            Host(make(cc).expect("the app starts"))
        })
}

#[test]
fn counts_clicks() {
    let mut h = harness();
    h.run();                                    // frames until nothing asks for a repaint
    h.get_by_label("Click me").click();         // AccessKit: by label, role, value; *_contains variants exist
    h.run();
    h.get_by_label("1 click");
}

#[test]
fn window_snapshot() {
    let mut h = harness();
    h.run();
    h.snapshot("main_window");                  // tests/snapshots/main_window.png, pixel-compared
}
```

- The app is behind `app_creator`, so `h.state()` is not the `App`. Read what the window shows through AccessKit; where
  a test needs the state itself, the app and the test share an `Arc`.
- Saved state: `cc.storage` takes an `eframe::Storage` in memory, `eframe::App::save(h.state_mut(), &mut storage)`
  writes it. The template's `clicks_come_back_after_a_restart` shows both.
- `cx.render_state` is `None` in a test unless the builder has `.wgpu()`: a view that needs the GPU says so instead of
  drawing. Snapshots render through wgpu either way.
- Other windows: a test has one `Context`, and a window from `Windows::open` is drawn inside the main one, as an egui
  window. Click what opens it, `h.run()`, and query its labels like any other. Two windows with the same label need
  `get_all_by_label`. That each window keeps its own rate, memory and textures on Wayland shows only on a real
  compositor; vhrd_egui tests it in `ve_native_fixture`.
- Queries: `get_by_label`, `get_by_label_contains`, `get_by_role`, `get_all_by_role`, `query_by_label` (Option).
  Nodes offer `click()`, `click_secondary()`, `type_text("..")`, `focus()`, `hover()`, `drag_to(..)`.
- Pointer by position: `h.hover_at(pos2(x, y))`, `h.click_at`, `h.drag`; keys: `h.key_press(Key::Enter)`,
  `h.press_key_modifiers`. Time: `h.step()` advances one frame (0.25 s by default, enough for tooltips after two
  steps), `h.run()` runs until stable, `h.run_steps(n)`.
- Tooltips are AccessKit nodes once shown: hover, step twice, `get_by_label("the tooltip text")`.
- Snapshots: `UPDATE_SNAPSHOTS=1 cargo test` writes `tests/snapshots/<name>.png` (new or failing ones); a mismatch
  writes `<name>.diff.png` and `<name>.new.png` next to it (git-ignored). Commit the PNGs. Renders through wgpu;
  on a PC without a usable adapter the snapshot tests fail with a wgpu error, say so and run them elsewhere.
- Custom painters (charts, meters) are not AccessKit nodes: give them a label or a tooltip, and guard them with a
  snapshot.
- `Harness::builder().build_ui(|ui| ..)` tests a widget alone, without eframe; `build(|ctx| ..)` for panels.
- A bug fix starts with a failing kittest when the bug can be reproduced in one.
