//! The launcher: the small program at an install's stable place that starts the current release.
//!
//! An app's launcher is a `main` of three lines on a [`Launcher`]:
//!
//! ```no_run
//! const LAUNCHER: ve_launch::Launcher<'static> = ve_launch::Launcher {
//!     name: "scopewright",
//!     program: if cfg!(windows) { "scopewright-app.exe" } else { "scopewright-app" },
//!     cli: &["--version", "-V", "--help", "-h", "mcp"],
//!     trial_starts_max: ve_launch::trial::TRIAL_STARTS_MAX_DEFAULT,
//!     exit_codes: &[],
//!     watch: ve_launch::Watch::DEFAULT,
//! };
//!
//! fn main() -> std::process::ExitCode {
//!     LAUNCHER.main(|line| eprintln!("{line}"))
//! }
//! ```
//!
//! - **Root.** The launcher finds the install from its own path: `state.toml` beside it (Windows:
//!   `%LOCALAPPDATA%\Programs\APP\APP.exe`), in `../lib/NAME` (Linux: `~/.local/bin/NAME` and `~/.local/lib/NAME`),
//!   or two folders up when it runs from a release folder (`ROOT/releases/ID/`).
//! - **Graphical start** (no arguments, or a first argument not in `cli`): [`trial::start`] counts the start of a
//!   release on trial and falls back to the good release when the trial is over or the program is gone.
//! - **Command-line start** (a first argument in `cli`): the current release runs without counting a start, since
//!   `--version` or an MCP session says nothing about whether the window comes up. The good release runs when the
//!   current one lacks its program; the state is left as it is.
//! - **Graphical start: the launcher watches.** The release runs as the launcher's child, and the launcher waits:
//!   - its stderr passes through the launcher, the last bytes kept;
//!   - a stop asked of the launcher reaches it: on Unix `SIGHUP`, `SIGINT`, `SIGQUIT`, `SIGTERM` are sent on (the
//!     release runs in its own process group, so a Ctrl+C reaches it once); on Windows Ctrl+C, Ctrl+Break, the
//!     console closed, log-off and shut-down close its windows as `taskkill` does;
//!   - an exit with [`RESTART_CODE`] starts the current release again, counted as a start like any other, so a
//!     restart to update needs no `exec` in the app;
//!   - an end that is no clean quit (a signal other than the three that ask to quit, a code that is neither 0 nor
//!     in [`Launcher::exit_codes`]) writes a crash note ([`crate::crash`]) that the app shows at its next start;
//!   - the launcher exits with the release's code, `128 + N` after signal `N`.
//!
//!   On Windows the launcher lets go of its console when it is alone on it (started from the Start menu), so no
//!   console window shows while it waits, and its standard handles on that console become `NUL`.
//! - **Command-line start:** on Unix the release replaces the launcher (`exec`): the same pid, parent and terminal.
//!   On Windows it runs on the launcher's console or pipes, and the launcher exits with its code.
//!
//! The release gets the `VE_LAUNCH_*` variables [`Launched::from_env`](crate::Launched::from_env) reads: the root,
//! the release, whether it runs on trial, the launcher, and for a graphical start the watching launcher's pid.

#[cfg(unix)]
mod unix;
mod watch;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use unix::{Stop, watched_command};
pub use watch::{Verdict, Watch};
#[cfg(windows)]
use windows::{Stop, watched_command};

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, error, fmt, io};

use crate::install::{Install, StateError};
use crate::state::{Fallback, ReleaseId};
use crate::trial;

/// The variable naming the install's root folder.
pub const ENV_ROOT: &str = "VE_LAUNCH_ROOT";
/// The variable naming the release started.
pub const ENV_RELEASE: &str = "VE_LAUNCH_RELEASE";
/// The variable saying whether the release runs on trial: `1` or `0`.
pub const ENV_TRIAL: &str = "VE_LAUNCH_TRIAL";
/// The variable naming the launcher, the program a restart starts.
pub const ENV_LAUNCHER: &str = "VE_LAUNCH_LAUNCHER";
/// The variable naming the pid of the launcher that watches the release; set on graphical starts only.
pub const ENV_WATCHER: &str = "VE_LAUNCH_WATCHER";

/// The exit code with which a watched release asks its launcher to start the current release again.
pub const RESTART_CODE: u8 = 75;

/// Tries at starting a program whose file is busy: still open for writing in some process (`ETXTBSY` on Unix, a
/// sharing violation on Windows), as when a process forked while the updater wrote a release.
const BUSY_TRIES_MAX: u32 = 6;

/// The state file the root holds.
const STATE: &str = "state.toml";
/// The folder of release folders.
const RELEASES: &str = "releases";

/// An app's launcher: its names and the arguments that make a command-line start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launcher<'a> {
    /// The app's name: the launcher's name on `PATH` and the install folder under `~/.local/lib` on Linux.
    pub name: &'a str,
    /// The program file in each release, with `.exe` on Windows.
    pub program: &'a str,
    /// First arguments that make a command-line start: `--version`, `--help`, subcommands.
    pub cli: &'a [&'a str],
    /// Starts a release on trial gets to mark itself good.
    pub trial_starts_max: u32,
    /// Exit codes the app ends a graphical run with on purpose, besides 0 and [`RESTART_CODE`]: no crash notes.
    pub exit_codes: &'a [u8],
    /// What the watching launcher keeps and allows.
    pub watch: Watch,
}

/// How a start runs the release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The window: counted as a start of a release on trial; on Windows handed off detached.
    Graphical,
    /// A command such as `--version` or `mcp`: not counted; on Windows run on the launcher's console.
    CommandLine,
}

/// What a start will run, before it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The install.
    pub install: Install,
    /// How it runs.
    pub mode: Mode,
    /// The release.
    pub release: ReleaseId,
    /// Its program.
    pub program: PathBuf,
    /// Whether it runs on trial.
    pub on_trial: bool,
    /// The fall back this start made, if it made one.
    pub fell_back: Option<Fallback>,
    /// The arguments passed on.
    pub args: Vec<OsString>,
    /// The launcher, for a restart.
    pub launcher: PathBuf,
}

/// Why a start failed.
#[derive(Debug)]
pub enum LaunchError {
    /// The launcher's own path is unknown.
    OwnPath(io::Error),
    /// No install root holds a `state.toml`; the places looked at.
    NoInstall(Vec<PathBuf>),
    /// The state could not be read or changed.
    State(StateError),
    /// The release to start lacks its program.
    NoProgram {
        /// The release.
        release: ReleaseId,
        /// The program looked for.
        program: PathBuf,
    },
    /// The stop requests could not be set up.
    Watch(io::Error),
    /// The program could not be started or waited for.
    Start {
        /// The program.
        program: PathBuf,
        /// The cause.
        source: io::Error,
    },
}

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OwnPath(e) => write!(f, "the launcher's own path is unknown: {e}"),
            Self::Watch(e) => write!(f, "the launcher cannot pass stop requests on: {e}"),
            Self::NoInstall(tried) => {
                f.write_str("no install found; no state.toml in")?;
                for (i, path) in tried.iter().enumerate() {
                    let sep = if i == 0 { " " } else { ", " };
                    write!(f, "{sep}{}", path.display())?;
                }
                Ok(())
            }
            Self::State(e) => write!(f, "{e}"),
            Self::NoProgram { release, program } => {
                write!(
                    f,
                    "release {release} lacks its program {}",
                    program.display()
                )
            }
            Self::Start { program, source } => {
                write!(f, "{} did not start: {source}", program.display())
            }
        }
    }
}

impl error::Error for LaunchError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::OwnPath(e) | Self::Watch(e) | Self::Start { source: e, .. } => Some(e),
            Self::State(e) => Some(e),
            Self::NoInstall(_) | Self::NoProgram { .. } => None,
        }
    }
}

impl From<StateError> for LaunchError {
    fn from(e: StateError) -> Self {
        Self::State(e)
    }
}

impl Launcher<'_> {
    /// The launcher's whole run: plans the start from this process's path and arguments and runs it. `say` gets
    /// each line for the person (a fall back, an error), for the binary to print; on Windows a graphical start
    /// that fails also shows its error in a message box.
    ///
    /// On Windows it first puts `NUL` in place of each standard handle the parent passed that names nothing, so the
    /// release starts whatever the launcher inherited.
    pub fn main(&self, mut say: impl FnMut(&str)) -> ExitCode {
        #[cfg(windows)]
        windows::repair_std_handles();
        let args: Vec<OsString> = env::args_os().skip(1).collect();
        let mode = self.mode(&args);
        let run = env::current_exe()
            .map_err(LaunchError::OwnPath)
            .and_then(|exe| self.plan(&exe, args))
            .and_then(|plan| {
                self.say_fallback(&plan, &mut say);
                match plan.mode {
                    Mode::Graphical => self.watch(plan, &mut say),
                    Mode::CommandLine => plan.run(),
                }
            });
        run.unwrap_or_else(|e| {
            let text = format!("{}: {e}", self.name);
            say(&text);
            alert(mode, self.name, &text);
            ExitCode::FAILURE
        })
    }

    /// Tells the person about the fall back `plan` made, if it made one.
    fn say_fallback(&self, plan: &Plan, say: &mut dyn FnMut(&str)) {
        if let Some(f) = &plan.fell_back {
            say(&format!(
                "{}: started {} instead of {}: {}",
                self.name, f.to, f.from, f.reason
            ));
        }
    }

    /// How a start with `args` runs.
    pub fn mode(&self, args: &[OsString]) -> Mode {
        match args.first().and_then(|a| a.to_str()) {
            Some(first) if self.cli.contains(&first) => Mode::CommandLine,
            _ => Mode::Graphical,
        }
    }

    /// Plans the start of the launcher at `exe` with `args`: finds the install and picks the release. A graphical
    /// start counts the start and may fall back (see [`trial::start`]); a command-line start changes nothing.
    ///
    /// # Errors
    ///
    /// No install is found, its state is unreadable, or the release to start lacks its program.
    pub fn plan(&self, exe: &Path, args: Vec<OsString>) -> Result<Plan, LaunchError> {
        let root = find_root(exe, self.name)?;
        let install = Install::new(root, self.program);
        let mode = self.mode(&args);
        let (release, program, on_trial, fell_back) = match mode {
            Mode::Graphical => {
                let start = trial::start(&install, self.trial_starts_max)?;
                (
                    start.release,
                    start.program,
                    start.on_trial,
                    start.fell_back,
                )
            }
            Mode::CommandLine => {
                let state = install.state()?;
                let current = state.current.ok_or(StateError::NotInstalled)?;
                let release = match state.good {
                    Some(good) if !install.program(&current).is_file() => good,
                    _ => current,
                };
                let on_trial = state.trial.as_ref() == Some(&release);
                let program = install.program(&release);
                (release, program, on_trial, None)
            }
        };
        if !program.is_file() {
            return Err(LaunchError::NoProgram { release, program });
        }
        Ok(Plan {
            install,
            mode,
            release,
            program,
            on_trial,
            fell_back,
            args,
            launcher: exe.to_owned(),
        })
    }
}

impl Plan {
    /// The command that starts the release: its program, the arguments and the `VE_LAUNCH_*` variables; a
    /// graphical start names this process as the watcher.
    pub fn command(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args)
            .env(ENV_ROOT, self.install.root())
            .env(ENV_RELEASE, self.release.as_str())
            .env(ENV_TRIAL, if self.on_trial { "1" } else { "0" })
            .env(ENV_LAUNCHER, &self.launcher);
        match self.mode {
            Mode::Graphical => cmd.env(ENV_WATCHER, std::process::id().to_string()),
            Mode::CommandLine => cmd.env_remove(ENV_WATCHER),
        };
        cmd
    }

    /// Runs the release of a command-line start. On Unix it replaces this process, and this returns only when it
    /// could not start. On Windows this returns the release's exit code.
    ///
    /// # Errors
    ///
    /// The program could not be started or waited for.
    pub fn run(self) -> Result<ExitCode, LaunchError> {
        let mut cmd = self.command();
        let failed = |source| LaunchError::Start {
            program: self.program.clone(),
            source,
        };
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            let exec = || -> io::Result<std::convert::Infallible> { Err(cmd.exec()) };
            match retry_busy(exec, pause_busy) {
                Err(e) => Err(failed(e)),
            }
        }
        #[cfg(not(unix))]
        {
            retry_busy(|| cmd.status(), pause_busy)
                .map(exit_code)
                .map_err(failed)
        }
    }
}

/// True when `e` says the program file is busy being written.
fn busy(e: &io::Error) -> bool {
    /// `ETXTBSY` on Linux and macOS, `ERROR_SHARING_VIOLATION` on Windows.
    const BUSY: i32 = if cfg!(windows) { 32 } else { 26 };
    e.raw_os_error() == Some(BUSY)
}

/// Runs `start` until it does not fail with a busy program file, at most [`BUSY_TRIES_MAX`] times, calling `pause`
/// with the number of tries so far between them.
fn retry_busy<T>(
    mut start: impl FnMut() -> io::Result<T>,
    mut pause: impl FnMut(u32),
) -> io::Result<T> {
    let mut tried = 1;
    loop {
        match start() {
            Err(e) if busy(&e) && tried < BUSY_TRIES_MAX => {
                pause(tried);
                tried += 1;
            }
            done => return done,
        }
    }
}

/// The pause after `tried` busy tries: 10 ms, doubling, about 0.3 s over all tries.
fn pause_busy(tried: u32) {
    std::thread::sleep(std::time::Duration::from_millis(5 << tried.min(8)));
}

/// The release's exit status as the launcher's: a code above 255 (a Windows exception code) becomes failure, as
/// `ExitCode` carries one byte.
#[cfg(not(unix))]
fn exit_code(status: std::process::ExitStatus) -> ExitCode {
    status
        .code()
        .and_then(|c| u8::try_from(c).ok())
        .map_or(ExitCode::FAILURE, ExitCode::from)
}

/// The places the launcher at `exe` looks for the install root, in order.
fn root_candidates(exe: &Path, name: &str) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let mut candidates = vec![dir.to_owned()];
    if let Some(parent) = dir.parent() {
        candidates.push(parent.join("lib").join(name));
        if parent.file_name().is_some_and(|n| n == RELEASES)
            && let Some(root) = parent.parent()
        {
            candidates.push(root.to_owned());
        }
    }
    candidates
}

/// The first candidate root holding a `state.toml`.
fn find_root(exe: &Path, name: &str) -> Result<PathBuf, LaunchError> {
    let candidates = root_candidates(exe, name);
    match candidates.iter().find(|c| c.join(STATE).is_file()) {
        Some(root) => Ok(root.clone()),
        None => Err(LaunchError::NoInstall(candidates)),
    }
}

/// Shows `text` in a message box for a graphical start on Windows, where no console shows it; nothing elsewhere.
pub fn alert(mode: Mode, title: &str, text: &str) {
    #[cfg(windows)]
    if mode == Mode::Graphical {
        windows::message_box(title, text);
    }
    #[cfg(not(windows))]
    let _ = (mode, title, text);
}

/// Sets this process's AppUserModelID on Windows, so its windows group under the Start menu entry with the same id
/// and a taskbar pin starts the launcher; nothing elsewhere. The release calls it first thing, since the launcher
/// has exited by the time a window shows.
///
/// # Errors
///
/// Windows refused the id.
pub fn set_app_id(id: &str) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows::set_app_id(id)
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const LAUNCHER: Launcher<'static> = Launcher {
        name: "app",
        program: "app-bin",
        cli: &["--version", "mcp"],
        trial_starts_max: 2,
        exit_codes: &[],
        watch: Watch::DEFAULT,
    };

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_first_argument_picks_the_mode() {
        assert_eq!(LAUNCHER.mode(&args(&[])), Mode::Graphical);
        assert_eq!(LAUNCHER.mode(&args(&["file.sw"])), Mode::Graphical);
        assert_eq!(LAUNCHER.mode(&args(&["--version"])), Mode::CommandLine);
        assert_eq!(LAUNCHER.mode(&args(&["mcp", "--stdio"])), Mode::CommandLine);
        assert_eq!(
            LAUNCHER.mode(&args(&["file.sw", "mcp"])),
            Mode::Graphical,
            "only the first argument counts"
        );
    }

    #[test]
    fn roots_are_looked_for_beside_in_lib_and_above_a_release() {
        let home = Path::new("/h/.local");
        assert_eq!(
            root_candidates(&home.join("bin/app"), "app"),
            vec![home.join("bin"), home.join("lib/app")]
        );
        assert_eq!(
            root_candidates(Path::new("/r/releases/0.1.0/app"), "app"),
            vec![
                PathBuf::from("/r/releases/0.1.0"),
                PathBuf::from("/r/releases/lib/app"),
                PathBuf::from("/r"),
            ]
        );
        assert_eq!(
            root_candidates(Path::new("app"), "app"),
            vec![PathBuf::new()]
        );
    }

    // Unix only: std opens files on Windows sharing writes, so a writer there does not make the program busy.
    #[cfg(unix)]
    #[test]
    fn a_busy_program_is_started_once_its_writer_closes() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let program = dir.path().join(format!("busy{}", env::consts::EXE_SUFFIX));
        fs::copy(env::current_exe().expect("this test"), &program).expect("a copy");
        let mut writer = Some(
            fs::OpenOptions::new()
                .write(true)
                .open(&program)
                .expect("open for writing"),
        );
        let mut pauses = 0;
        let status = retry_busy(
            || {
                Command::new(&program)
                    .args(["--list", "--format", "terse"])
                    .stdout(std::process::Stdio::null())
                    .status()
            },
            |_| {
                pauses += 1;
                writer = None;
            },
        )
        .expect("started after the writer closed");
        assert!(status.success());
        assert_eq!(pauses, 1, "the first try met the busy file");
    }

    #[test]
    fn busy_tries_are_bounded() {
        let mut tries = 0;
        let got: io::Result<()> = retry_busy(
            || {
                tries += 1;
                Err(io::Error::from_raw_os_error(if cfg!(windows) {
                    32
                } else {
                    26
                }))
            },
            |_| {},
        );
        assert!(got.is_err_and(|e| busy(&e)));
        assert_eq!(tries, BUSY_TRIES_MAX);
        let mut tries = 0;
        let other: io::Result<()> = retry_busy(
            || {
                tries += 1;
                Err(io::Error::from(io::ErrorKind::NotFound))
            },
            |_| {},
        );
        assert!(other.is_err());
        assert_eq!(tries, 1, "other errors are not tried again");
    }

    #[test]
    fn the_first_root_with_a_state_file_wins() {
        let dir = tempfile::tempdir().expect("a scratch home");
        let bin = dir.path().join("bin");
        let lib = dir.path().join("lib/app");
        fs::create_dir_all(&bin).expect("bin");
        fs::create_dir_all(&lib).expect("lib");
        let exe = bin.join("app");
        let missing = find_root(&exe, "app");
        assert!(
            matches!(&missing, Err(LaunchError::NoInstall(tried)) if tried.len() == 2),
            "{missing:?}"
        );
        assert!(
            missing
                .map_err(|e| e.to_string())
                .is_err_and(|e| e.contains("no install found")),
        );
        fs::write(lib.join(STATE), "schema = 1\n").expect("state");
        assert_eq!(find_root(&exe, "app").ok(), Some(lib.clone()));
        fs::write(bin.join(STATE), "schema = 1\n").expect("state");
        assert_eq!(find_root(&exe, "app").ok(), Some(bin));
    }
}
