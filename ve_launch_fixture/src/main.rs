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
//! | `fail-check` | fails its trial with the reason `self-check failed` |
//!
//! A command-line start (`--version`, `report`) changes no state; `report` exits 7.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::process::ExitCode;

use ve_launch::{Launched, Launcher, trial};

/// The release program's file name.
const PROGRAM: &str = if cfg!(windows) { "app.exe" } else { "app" };

/// The fixture's launcher.
const LAUNCHER: Launcher<'static> = Launcher {
    name: "fixture",
    program: PROGRAM,
    cli: &["--version", "report"],
    trial_starts_max: trial::TRIAL_STARTS_MAX_DEFAULT,
};

/// The exit code of a crashing release.
const CRASH_CODE: u8 = 3;
/// The exit code of `report`.
const REPORT_CODE: u8 = 7;

fn main() -> ExitCode {
    match Launched::from_env() {
        Ok(None) => LAUNCHER.main(|line| eprintln!("{line}")),
        Ok(Some(launched)) => match release(&launched) {
            Ok((line, code)) => {
                println!("{line}");
                code
            }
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

/// The release's run: its state change, then the line logged, then the exit code.
fn release(launched: &Launched) -> Result<(String, ExitCode), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let install = launched.install(PROGRAM);
    let graphical = LAUNCHER.mode(&std::env::args_os().skip(1).collect::<Vec<_>>())
        == ve_launch::Mode::Graphical;
    let mode = match fs::read_to_string(install.release_dir(&launched.release).join("mode")) {
        Ok(text) => text.trim().to_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => "good".to_owned(),
        Err(e) => return Err(e.into()),
    };
    let code = match (graphical, mode.as_str()) {
        (false, _) if args.first().is_some_and(|a| a == "report") => ExitCode::from(REPORT_CODE),
        (false, _) => ExitCode::SUCCESS,
        (true, "good") => {
            trial::mark_good(&install, &launched.release)?;
            ExitCode::SUCCESS
        }
        (true, "crash") => ExitCode::from(CRASH_CODE),
        (true, "fail-check") => {
            trial::fail(&install, &launched.release, "self-check failed")?;
            ExitCode::FAILURE
        }
        (true, other) => return Err(format!("unknown mode {other:?}").into()),
    };
    let line = format!(
        "release={} trial={} pid={} args={args:?}",
        launched.release,
        u8::from(launched.on_trial),
        std::process::id(),
    );
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(launched.root.join("runs.log"))?;
    writeln!(log, "{line}")?;
    Ok((line, code))
}
