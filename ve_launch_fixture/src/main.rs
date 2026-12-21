//! A ve_launch launcher and a fake release in one binary, for the launcher's integration tests.
//!
//! Started plainly it is the launcher of the app `fixture`, whose releases hold the program `app`. Started by a
//! launcher it is that release: it appends a line about the start to `ROOT/runs.log`, prints it, and acts as the
//! `mode` file in its release folder says.
//!
//! | `mode` | A graphical start |
//! |---|---|
//! | `good` (or no file) | marks the release good, exits 0 |
//! | `crash` | exits 3 before marking it good |
//! | `fail-check` | fails its trial with the reason `self-check failed`, exits 4 (a code it chooses) |
//! | `panic` | writes a line to stderr and panics |
//! | `abort` | aborts, leaving no core dump |
//! | `killed` | kills itself: `SIGKILL` on Unix, `taskkill /F` on Windows |
//! | `restart` | asks its launcher for a restart once (marker `ROOT/restarted`), then acts as `good` |
//! | `update` | makes the release named in its `next` file current and on trial, asks for a restart |
//! | `new-launcher` | puts the `launcher` file of its release folder in place of its launcher and asks for a restart once, then acts as `good` |
//! | `wait` | writes `ROOT/ready` and waits to be stopped; on Windows in a window that `WM_CLOSE` closes, then logs to `ROOT/closed.log` |
//!
//! A command-line start (`--version`, `report`) changes no state; `report` exits 7. On Windows, with
//! `VE_LAUNCH_FIXTURE_CTRL_BREAK` set it is a helper that sends Ctrl+Break to a launcher on its own console, and with
//! `VE_LAUNCH_FIXTURE_STDIO` one that starts a launcher on a console's standard handles or on dead ones.

mod os;

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::process::ExitCode;

use ve_launch::{Launched, Launcher, ReleaseId, Watch, trial};

/// The release program's file name.
const PROGRAM: &str = if cfg!(windows) { "app.exe" } else { "app" };

/// The exit code of a release whose self-check failed: one it chooses.
const FAIL_CHECK_CODE: u8 = 4;

/// The fixture's launcher.
const LAUNCHER: Launcher<'static> = Launcher {
    name: "fixture",
    program: PROGRAM,
    cli: &["--version", "report"],
    trial_starts_max: trial::TRIAL_STARTS_MAX_DEFAULT,
    exit_codes: &[FAIL_CHECK_CODE],
    watch: Watch {
        crash_notes_max: 3,
        ..Watch::DEFAULT
    },
};

/// The exit code of a crashing release.
const CRASH_CODE: u8 = 3;
/// The exit code of a helper that could not start its launcher or had to end it.
#[cfg(windows)]
const HELPER_FAILED_CODE: u8 = 99;
/// The exit code of `report`.
const REPORT_CODE: u8 = 7;

fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(ready) = std::env::var_os(os::CTRL_BREAK_ENV) {
        return os::ctrl_break_helper(ready.into()).unwrap_or_else(|e| {
            eprintln!("ctrl-break helper: {e}");
            ExitCode::FAILURE
        });
    }
    match Launched::from_env() {
        Ok(None) => {
            #[cfg(windows)]
            if let Ok(case) = std::env::var(os::STDIO_ENV) {
                match os::stdio_helper(&case) {
                    Ok(None) => {}
                    Ok(Some(code)) => return code,
                    Err(e) => {
                        eprintln!("stdio helper: {e}");
                        return ExitCode::from(HELPER_FAILED_CODE);
                    }
                }
            }
            LAUNCHER.main(|line| eprintln!("{line}"))
        }
        Ok(Some(launched)) => match release(&launched) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("app: {e}");
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("app: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The release's run: the line logged and printed, then what its mode says.
fn release(launched: &Launched) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let install = launched.install(PROGRAM);
    let graphical = LAUNCHER.mode(&std::env::args_os().skip(1).collect::<Vec<_>>())
        == ve_launch::Mode::Graphical;
    let dir = install.release_dir(&launched.release);
    let mode = match fs::read_to_string(dir.join("mode")) {
        Ok(text) => text.trim().to_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => "good".to_owned(),
        Err(e) => return Err(e.into()),
    };
    let line = format!(
        "release={} trial={} watched={} pid={} args={args:?}",
        launched.release,
        u8::from(launched.on_trial),
        u8::from(launched.watcher.is_some()),
        std::process::id(),
    );
    append(&launched.root.join("runs.log"), &line)?;
    println!("{line}");
    if !graphical {
        let report = args.first().is_some_and(|a| a == "report");
        return Ok(if report {
            ExitCode::from(REPORT_CODE)
        } else {
            ExitCode::SUCCESS
        });
    }
    let restart = || {
        launched
            .restart_code()
            .map(ExitCode::from)
            .ok_or("not watched")
    };
    let marker = launched.root.join("restarted");
    Ok(match mode.as_str() {
        "restart" if !marker.exists() => {
            fs::write(&marker, "")?;
            restart()?
        }
        "new-launcher" if !marker.exists() => {
            fs::write(&marker, "")?;
            if !install.place_launcher(&launched.release, "launcher", &launched.launcher)? {
                return Err("the launcher was not replaced".into());
            }
            restart()?
        }
        "good" | "restart" | "new-launcher" => {
            trial::mark_good(&install, &launched.release)?;
            ExitCode::SUCCESS
        }
        "crash" => ExitCode::from(CRASH_CODE),
        "fail-check" => {
            trial::fail(&install, &launched.release, "self-check failed")?;
            ExitCode::from(FAIL_CHECK_CODE)
        }
        "panic" => {
            eprintln!("app: about to panic");
            panic!("the fixture panics on purpose");
        }
        "abort" => os::abort_without_core(),
        "killed" => os::kill_self(),
        "update" => {
            let next = ReleaseId::new(fs::read_to_string(dir.join("next"))?.trim())?;
            install.update(|state| {
                state.current = Some(next.clone());
                state.trial = Some(next);
                state.trial_starts = 0;
                Ok::<_, ve_launch::StateError>(())
            })?;
            restart()?
        }
        "wait" => {
            os::wait_until_closed(|| fs::write(launched.root.join("ready"), ""))?;
            append(&launched.root.join("closed.log"), "closed")?;
            ExitCode::SUCCESS
        }
        other => return Err(format!("unknown mode {other:?}").into()),
    })
}

/// Appends `line` to the file at `path`.
fn append(path: &std::path::Path, line: &str) -> io::Result<()> {
    let mut log = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(log, "{line}")
}
