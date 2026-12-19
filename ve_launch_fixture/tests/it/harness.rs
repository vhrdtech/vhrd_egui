//! Scratch installs of the fixture binary, and its starts.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant, SystemTime};

use ve_launch::{Install, ReleaseId, State, trial};
use ve_release::layout::{Layout, ReleaseInfo, Source};

/// The fixture binary.
const FIXTURE: &str = env!("CARGO_BIN_EXE_ve_launch_fixture");
/// The release program's file name.
pub const PROGRAM: &str = if cfg!(windows) { "app.exe" } else { "app" };
/// How long a detached release gets to log its start.
const LOG_WAIT_MAX: Duration = Duration::from_secs(30);
/// How often the wait for a detached release looks at its log.
const LOG_POLL: Duration = Duration::from_millis(5);

/// Where the launcher sits relative to the install root.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// `ROOT/fixture.exe`, as on Windows.
    InRoot,
    /// `HOME/bin/fixture` with the root `HOME/lib/fixture`, as on Linux.
    BinAndLib,
}

/// An install in a scratch folder.
pub struct Scratch {
    _dir: tempfile::TempDir,
    /// The install root.
    pub root: PathBuf,
    /// The launcher.
    pub launcher: PathBuf,
    layout: Layout,
}

impl Scratch {
    /// An empty install with its launcher at `place`.
    pub fn new(place: Place) -> Self {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let exe = format!("fixture{}", std::env::consts::EXE_SUFFIX);
        let (root, launcher) = match place {
            Place::InRoot => (
                dir.path().join("fixture"),
                dir.path().join("fixture").join(&exe),
            ),
            Place::BinAndLib => (
                dir.path().join("lib").join("fixture"),
                dir.path().join("bin").join(&exe),
            ),
        };
        let bin = launcher.parent().expect("the launcher has a folder");
        fs::create_dir_all(bin).expect("the launcher's folder");
        fs::copy(FIXTURE, &launcher).expect("the launcher");
        Self {
            _dir: dir,
            layout: Layout::new(&root, PROGRAM),
            root,
            launcher,
        }
    }

    /// Adds release `version` behaving as `mode` (see the fixture's docs) and makes it current.
    pub fn add(&self, version: &str, mode: &str) -> ReleaseId {
        let src = self.root.with_file_name(format!("src-{version}"));
        fs::create_dir_all(&src).expect("a release source");
        fs::copy(FIXTURE, src.join(PROGRAM)).expect("the program");
        fs::write(src.join("mode"), mode).expect("the mode");
        let info = ReleaseInfo {
            version: version.to_owned(),
            commit: None,
            source: Source::Local,
            installed: SystemTime::UNIX_EPOCH,
        };
        let id = self.layout.add_dir(&src, &info).expect("the release added");
        self.layout.switch(&id).expect("the release made current");
        id
    }

    /// Adds release `version` as the good one, as after a trial it passed.
    pub fn add_good(&self, version: &str) -> ReleaseId {
        let id = self.add(version, "good");
        trial::mark_good(&self.install(), &id).expect("marked good");
        id
    }

    /// The install as ve_launch reads it.
    pub fn install(&self) -> Install {
        Install::new(&self.root, PROGRAM)
    }

    /// The state now.
    pub fn state(&self) -> State {
        self.install().state().expect("a readable state")
    }

    /// The program of release `id`.
    pub fn program(&self, id: &ReleaseId) -> PathBuf {
        self.install().program(id)
    }

    /// The lines the releases logged so far.
    pub fn runs(&self) -> Vec<String> {
        match fs::read_to_string(self.root.join("runs.log")) {
            Ok(text) => text.lines().map(str::to_owned).collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("runs.log unreadable: {e}"),
        }
    }

    /// Runs the launcher with `args` to its end. A graphical start on Windows ends once the release is handed
    /// off; this then waits until the release logged its start, so the state it changes is written.
    pub fn start(&self, args: &[&str]) -> Output {
        self.run(&self.launcher, args)
    }

    /// Runs `program` with `args` as [`Self::start`] runs the launcher.
    pub fn run(&self, program: &Path, args: &[&str]) -> Output {
        let before = self.runs().len();
        let out = clean(Command::new(program))
            .args(args)
            .output()
            .expect("the launcher ran");
        let handed_off = cfg!(windows)
            && out.status.success()
            && args
                .first()
                .is_none_or(|a| !["--version", "report"].contains(a));
        if handed_off {
            self.wait_for_runs(before + 1);
        }
        out
    }

    /// Waits until `count` starts are logged.
    fn wait_for_runs(&self, count: usize) {
        let deadline = Instant::now() + LOG_WAIT_MAX;
        while self.runs().len() < count {
            assert!(
                Instant::now() < deadline,
                "no release logged its start within {LOG_WAIT_MAX:?}"
            );
            std::thread::sleep(LOG_POLL);
        }
    }
}

/// `cmd` without the variables of cargo and of a launcher that started this test.
pub fn clean(mut cmd: Command) -> Command {
    for (key, _) in std::env::vars_os() {
        let key_text = key.to_string_lossy();
        if key_text.starts_with("CARGO") || key_text.starts_with("VE_LAUNCH_") {
            cmd.env_remove(&key);
        }
    }
    cmd
}

/// The release a logged start ran.
pub fn release_of(line: &str) -> &str {
    line.split_whitespace()
        .find_map(|w| w.strip_prefix("release="))
        .expect("a logged start names its release")
}

/// Stderr of `out` as text.
pub fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Stdout of `out` as text.
pub fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}
