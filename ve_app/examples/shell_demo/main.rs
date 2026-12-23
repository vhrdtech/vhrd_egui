//! The ve_app shell with two demo widgets, each of which can go to an OS window of its own (WID-24). `cargo run -p ve_app --example shell_demo`

pub mod widgets;

use ve_app::{Shell, ShellOptions};
use ve_widget::Widget;
use ve_widget::context::Context;

/// The demo's options; `tests/ui.rs` builds the same shell.
pub fn options() -> ShellOptions {
    ShellOptions::new("Shell demo", ve_basics::build_info!())
        .description("The vhrd_egui application shell with two demo widgets.")
        .default_widgets(|| -> Vec<Box<dyn Widget>> {
            vec![
                Box::new(widgets::Note::default()),
                Box::new(widgets::Level::default()),
            ]
        })
        .side_panel("Navigation", |ui, _cx| {
            ui.heading("Side panel");
            ui.label("Apps put navigation or a device list here.");
        })
        .settings(|ui, _cx| {
            ui.label("App settings go here.");
        })
}

#[allow(dead_code, reason = "unused when included by the tests")]
fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 500.0])
            .with_min_inner_size([300.0, 220.0]),
        renderer: eframe::Renderer::Wgpu,
        ..ve_native::native_options()
    };
    ve_native::run_windows("ve_app shell demo", native_options, |window| {
        let cx = Context::new(Box::new(()));
        Ok(Box::new(Shell::in_window(window, cx, options())))
    })
}
