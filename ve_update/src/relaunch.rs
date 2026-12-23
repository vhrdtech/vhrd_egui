//! The restart: the installed program started again the way this one was, the window where it was.

use std::ffi::OsString;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A restart asked for, done once the window has closed.
///
/// Cloned into the app and the bar; the bar's Restart plans it and closes the window. An app that holds the close to
/// ask about unsaved work calls [`Relaunch::cancel`] when the person stays, or the next quit would restart. After
/// `ve_native::run_native` returns, `main` returns [`Relaunch::finish`]'s exit code.
#[derive(Clone, Debug, Default)]
pub struct Relaunch {
    planned: Arc<Mutex<Option<Planned>>>,
    watcher: Option<Watcher>,
}

/// The launcher watching this process (ve_launch's `Launched::watcher` and `restart_code`): a restart is an exit
/// with `code`, and the launcher starts the current release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watcher {
    /// The launcher's pid; the placement waits under it.
    pub pid: u32,
    /// The exit code that asks it for a restart.
    pub code: u8,
}

/// What a restart starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    /// The installed program.
    pub program: PathBuf,
    /// This process's arguments, without the program.
    pub args: Vec<OsString>,
    /// Where the window was.
    pub placement: Placement,
}

impl Relaunch {
    /// No restart asked for yet; a restart starts the program again itself.
    pub fn new() -> Self {
        Self::default()
    }

    /// No restart asked for yet; a restart exits and leaves the start to the watching launcher.
    pub fn watched(watcher: Watcher) -> Self {
        Self {
            planned: Arc::default(),
            watcher: Some(watcher),
        }
    }

    /// Plans a restart into `program` with this process's arguments and the window's placement, and closes the
    /// window. False when a restart was planned already (the first one stays).
    ///
    /// For an installed app `program` is the launcher (`ve_launch::Launched::launcher`), so the restart runs the
    /// current release and counts its trial.
    pub fn request(&self, ctx: &egui::Context, program: PathBuf) -> bool {
        let planned = Planned {
            program,
            args: std::env::args_os().skip(1).collect(),
            placement: Placement::of(ctx),
        };
        let first = {
            let mut plan = self.plan();
            let first = plan.is_none();
            plan.get_or_insert(planned);
            first
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        first
    }

    /// Takes the plan back: the person cancelled the close, so a later quit only quits. Gives what was planned.
    ///
    /// Call it when the app's own question before a close is cancelled, and when `ve_shell`'s quit dialog is
    /// (`ShellOutput::quit_cancelled`). A plan the app keeps while it saves and closes stays.
    pub fn cancel(&self) -> Option<Planned> {
        self.plan().take()
    }

    /// The restart planned, if any.
    pub fn planned(&self) -> Option<Planned> {
        self.plan().clone()
    }

    fn plan(&self) -> MutexGuard<'_, Option<Planned>> {
        // Each write is one assignment, so a panic elsewhere cannot leave the plan half-written.
        self.planned.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Carries out the planned restart after the window closed, and gives the exit code for `main`: success with
    /// nothing planned.
    ///
    /// - Watched by a launcher: the placement waits in `store` under the launcher's pid, and the code is the one
    ///   that asks the launcher for a restart. The launcher starts the current release, counting its trial.
    /// - Otherwise on Unix the program replaces this process (same pid, parent and environment) and this returns
    ///   only when it could not start; the placement waits in `store` under the pid. Elsewhere the program starts
    ///   as a new process, without the placement, and this returns once it started; on Windows without a console
    ///   window, as a launcher is a console program.
    ///
    /// The new process finds the placement with [`PlacementStore::take_restarted`].
    ///
    /// # Errors
    ///
    /// The placement could not be kept, or the program could not be started.
    pub fn finish(&self, store: &PlacementStore) -> std::io::Result<std::process::ExitCode> {
        let Some(p) = self.planned() else {
            return Ok(std::process::ExitCode::SUCCESS);
        };
        if let Some(w) = self.watcher {
            store.save(w.pid, &p.placement)?;
            return Ok(std::process::ExitCode::from(w.code));
        }
        let mut cmd = std::process::Command::new(&p.program);
        cmd.args(&p.args);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            let pid = std::process::id();
            store.save(pid, &p.placement)?;
            let failed = cmd.exec();
            store.take(pid);
            Err(failed)
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // CREATE_NO_WINDOW: the console launcher starts without flashing a console window.
            cmd.creation_flags(0x0800_0000);
        }
        #[cfg(not(unix))]
        {
            cmd.spawn().map(|_| std::process::ExitCode::SUCCESS)
        }
    }
}

/// Where the window was: its size and position, maximized or full screen.
///
/// Wayland lets no app place its window, so there the position is ignored and only the size and state carry over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placement {
    /// The outer top-left corner, in points.
    pub pos: Option<egui::Pos2>,
    /// The inner size, in points.
    pub size: Option<egui::Vec2>,
    /// The window was maximized.
    pub maximized: bool,
    /// The window was full screen.
    pub fullscreen: bool,
}

/// The largest coordinate or size a placement carries, in points: beyond it the text is not a placement.
const COORD_MAX: f32 = 100_000.0;
/// The longest placement file read.
const FILE_BYTES_MAX: u64 = 256;

impl Placement {
    /// The placement of `ctx`'s root window now.
    pub fn of(ctx: &egui::Context) -> Self {
        ctx.input(|i| {
            let v = i.viewport();
            Self {
                pos: v.outer_rect.map(|r| r.min),
                size: v.inner_rect.map(|r| r.size()),
                maximized: v.maximized.unwrap_or(false),
                fullscreen: v.fullscreen.unwrap_or(false),
            }
        })
    }

    /// `builder` with this placement on it.
    pub fn apply(&self, mut builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        if let Some(size) = self.size {
            builder = builder.with_inner_size(size);
        }
        if let Some(pos) = self.pos {
            builder = builder.with_position(pos);
        }
        builder
            .with_maximized(self.maximized)
            .with_fullscreen(self.fullscreen)
    }

    /// `pos x y`, `size w h`, `maximized`, `fullscreen`, a line each.
    fn text(&self) -> String {
        let mut t = String::new();
        if let Some(p) = self.pos {
            t.push_str(&format!("pos {} {}\n", p.x, p.y));
        }
        if let Some(s) = self.size {
            t.push_str(&format!("size {} {}\n", s.x, s.y));
        }
        if self.maximized {
            t.push_str("maximized\n");
        }
        if self.fullscreen {
            t.push_str("fullscreen\n");
        }
        t
    }

    /// The placement [`Self::text`] wrote; `None` for anything else.
    fn parse(text: &str) -> Option<Self> {
        let mut p = Self::default();
        for line in text.lines() {
            let mut words = line.split(' ');
            let key = words.next()?;
            let mut num = || -> Option<f32> {
                let n: f32 = words.next()?.parse().ok()?;
                (n.is_finite() && n.abs() <= COORD_MAX).then_some(n)
            };
            match key {
                "pos" => p.pos = Some(egui::pos2(num()?, num()?)),
                "size" => {
                    let s = egui::vec2(num()?, num()?);
                    if s.x < 1.0 || s.y < 1.0 {
                        return None;
                    }
                    p.size = Some(s);
                }
                "maximized" => p.maximized = true,
                "fullscreen" => p.fullscreen = true,
                _ => return None,
            }
            if words.next().is_some() {
                return None;
            }
        }
        Some(p)
    }
}

/// Where a placement waits for the restarted process, a file per pid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementStore {
    dir: PathBuf,
}

impl PlacementStore {
    /// `$XDG_RUNTIME_DIR/ve_update`, else `ve_update` in the temp dir.
    pub fn runtime() -> Self {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|d| d.is_absolute())
            .unwrap_or_else(std::env::temp_dir);
        Self::in_dir(base.join("ve_update"))
    }

    /// The store in `dir` (a test's scratch dir).
    pub fn in_dir(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn file(&self, pid: u32) -> PathBuf {
        self.dir.join(format!("{pid}.placement"))
    }

    /// Keeps `p` for the process `pid`.
    pub fn save(&self, pid: u32, p: &Placement) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.file(pid), p.text())
    }

    /// The placement kept for `pid`, removed from the store; `None` when there is none or it does not read.
    pub fn take(&self, pid: u32) -> Option<Placement> {
        let file = self.file(pid);
        let text = read_bounded(&file);
        // a file that does not read must not be met again by the next process with this pid
        let _gone = std::fs::remove_file(&file);
        Placement::parse(&text?)
    }

    /// The placement kept for this process: what a restart left for it.
    pub fn take_own(&self) -> Option<Placement> {
        self.take(std::process::id())
    }

    /// What a restart left for this process: under its own pid (the program replaced the old process), else under
    /// the pid of the launcher watching it (`watcher`, ve_launch's `Launched::watcher`).
    pub fn take_restarted(&self, watcher: Option<u32>) -> Option<Placement> {
        self.take_own()
            .or_else(|| watcher.and_then(|pid| self.take(pid)))
    }
}

fn read_bounded(file: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(file)
        .ok()?
        .take(FILE_BYTES_MAX)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_text_reads_back() {
        let p = Placement {
            pos: Some(egui::pos2(-10.5, 20.0)),
            size: Some(egui::vec2(520.0, 420.0)),
            maximized: true,
            fullscreen: false,
        };
        assert_eq!(Placement::parse(&p.text()), Some(p));
        assert_eq!(
            Placement::parse(&Placement::default().text()),
            Some(Placement::default())
        );
    }

    #[test]
    fn placement_refuses_what_it_did_not_write() {
        for bad in [
            "pos 1\n",
            "pos 1 2 3\n",
            "size 0 10\n",
            "size NaN 10\n",
            "size 1e9 10\n",
            "where 1 2\n",
        ] {
            assert_eq!(Placement::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_watched_restart_exits_with_the_watchers_code_and_leaves_the_placement() {
        let dir = std::env::temp_dir().join(format!("ve_update-watched-{}", std::process::id()));
        let store = PlacementStore::in_dir(&dir);
        let relaunch = Relaunch::watched(Watcher {
            pid: 4_000_001,
            code: 75,
        });
        assert_eq!(
            relaunch.finish(&store).expect("nothing planned"),
            std::process::ExitCode::SUCCESS
        );
        let ctx = egui::Context::default();
        assert!(relaunch.request(&ctx, PathBuf::from("/never/started")));
        assert_eq!(
            relaunch.finish(&store).expect("finished"),
            std::process::ExitCode::from(75),
            "no program is started"
        );
        assert_eq!(
            store.take_restarted(Some(4_000_001)),
            Some(Placement::default()),
            "the restarted process finds it under its watcher"
        );
        assert_eq!(store.take_restarted(Some(4_000_001)), None);
        std::fs::remove_dir_all(&dir).expect("cleaned up");
    }

    #[test]
    fn store_hands_a_placement_out_once() {
        let dir = std::env::temp_dir().join(format!("ve_update-test-{}", std::process::id()));
        let store = PlacementStore::in_dir(&dir);
        let p = Placement {
            size: Some(egui::vec2(300.0, 200.0)),
            ..Placement::default()
        };
        store.save(7, &p).expect("saved");
        assert_eq!(store.take(7), Some(p));
        assert_eq!(store.take(7), None, "taken already");
        std::fs::write(dir.join("8.placement"), "garbage").expect("written");
        assert_eq!(store.take(8), None);
        assert!(!dir.join("8.placement").exists(), "a bad file goes too");
        std::fs::remove_dir_all(&dir).expect("cleaned up");
    }
}
