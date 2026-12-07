//! `ve_demo`: every vhrd_egui crate's demo in one window.

use std::cell::Cell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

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
    about = "Every vhrd_egui crate's demo in one window, its pages grouped by crate",
    after_help = "Examples:\n  ve_demo                      the page last shown\n  \
                  ve_demo --page bits          starting at the bit layouts\n  \
                  ve_demo --socket /tmp/s.sock a fake spacenavd for the SpaceMouse and 3D pages\n  \
                  systemd-run --user --scope ve_demo --rehearse-swap\n                               \
                  swap the app out in a cgroup of its own, print the switch-back\n\n\
                  Completion: source <(COMPLETE=bash ve_demo)"
)]
struct Args {
    /// The page to start at
    #[arg(long, value_enum)]
    page: Option<Key>,
    /// spacenavd's socket, for the SpaceMouse and 3D view pages
    #[arg(long, default_value = ve_spacemouse::DEFAULT_SOCKET)]
    socket: PathBuf,
    /// Push the app's memory to swap through its own cgroup (memory.reclaim), wake it, print the frames of the
    /// switch-back and quit; the app must be alone in its cgroup (systemd-run --user --scope)
    #[arg(long)]
    rehearse_swap: bool,
}

fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([480.0, 320.0]),
        renderer: eframe::Renderer::Wgpu,
        ..ve_native::native_options()
    };
    // The rehearsal's outcome decides the exit code; `None` while none ran.
    let rehearsed: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
    let outcome = Rc::clone(&rehearsed);
    let result = eframe::run_native(
        "ve_demo",
        options,
        Box::new(move |cc| {
            let app = ve_demo::App::new(cc, args.page, args.socket);
            if !args.rehearse_swap {
                return Ok(Box::new(app));
            }
            let report = move |o: &ve_app::ve_shell::RehearsalOutcome| {
                let done = matches!(o, ve_app::ve_shell::RehearsalOutcome::Done(_));
                if done {
                    println!("{o}");
                } else {
                    eprintln!("{o}");
                }
                outcome.set(Some(done));
            };
            Ok(Box::new(app.rehearse_swap(Box::new(report))))
        }),
    );
    if let Err(e) = result {
        eprintln!("ve_demo: {e}");
        return ExitCode::FAILURE;
    }
    match rehearsed.get() {
        Some(false) => ExitCode::FAILURE,
        None if args.rehearse_swap => {
            eprintln!("ve_demo: the window closed before the swap rehearsal ended");
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}
