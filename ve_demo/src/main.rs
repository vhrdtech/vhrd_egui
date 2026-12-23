//! `ve_demo`: every vhrd_egui crate's demo in one window.

use std::cell::Cell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
                  swap the app out in a cgroup of its own, print the switch-back\n  \
                  ve_demo --stall-log 20       print every frame of 20 ms or more, with its scopes\n\n\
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
    /// Print each frame of MS milliseconds of CPU or more to stderr as the shell logs it: faults, swap and its
    /// largest scopes (build with --features phase-timing for eframe's phases)
    #[arg(long, value_name = "MS", value_parser = clap::value_parser!(u64).range(1..=60_000))]
    stall_log: Option<u64>,
}

fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    ve_demo::init_i18n().expect("the first call, before any lookup");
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
    let result = ve_native::run_native(
        "ve_demo",
        options,
        Box::new(move |cc| {
            let mut shell_options = ve_demo::options();
            if let Some(ms) = args.stall_log {
                shell_options.shell.process.stall_after = Duration::from_millis(ms);
            }
            let mut app = ve_demo::App::with_options(cc, shell_options, args.page, args.socket);
            if args.stall_log.is_some() {
                app = app.log_stalls(Box::new(|s| eprintln!("stall at {}: {s}", unix_time())));
            }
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

/// Seconds since the Unix epoch, to line the stall log up with samples taken outside the app.
fn unix_time() -> String {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or_else(
        |e| format!("-{:.3}", e.duration().as_secs_f64()),
        |d| format!("{:.3}", d.as_secs_f64()),
    )
}
