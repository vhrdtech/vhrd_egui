//! `ve_demo`: every vhrd_egui crate's demo in one window.

use std::path::PathBuf;

use clap::{CommandFactory, Parser};
use ve_demo::pages::Key;

/// `--version`: `0.42.0 (a1b2c3d-dirty, commit 6 Dec 2026 18:20 UTC)`, stamped by `build.rs`.
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("GIT_SHA"),
    ", commit ",
    env!("BUILD_TIME"),
    ")"
);

#[derive(Parser)]
#[command(
    name = "ve_demo",
    version = VERSION,
    about = "Every vhrd_egui crate's demo in one window, one tab per crate",
    after_help = "Examples:\n  ve_demo                      every page, as the layout was left\n  \
                  ve_demo --page bits          the bit layouts in front\n  \
                  ve_demo --socket /tmp/s.sock a fake spacenavd for the SpaceMouse and 3D pages\n\n\
                  Completion: source <(COMPLETE=bash ve_demo)"
)]
struct Args {
    /// The page to bring forward
    #[arg(long, value_enum)]
    page: Option<Key>,
    /// spacenavd's socket, for the SpaceMouse and 3D view pages
    #[arg(long, default_value = ve_spacemouse::DEFAULT_SOCKET)]
    socket: PathBuf,
}

fn main() -> eframe::Result {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([480.0, 320.0]),
        renderer: eframe::Renderer::Wgpu,
        ..ve_native::native_options()
    };
    eframe::run_native(
        "ve_demo",
        options,
        Box::new(move |cc| Ok(Box::new(ve_demo::App::new(cc, args.page, args.socket)))),
    )
}
