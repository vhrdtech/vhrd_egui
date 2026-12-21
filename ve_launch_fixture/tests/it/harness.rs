//! Scratch installs of the fixture binary, and its starts.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime};

use ve_launch::{Install, ReleaseId, State, trial};
use ve_release::layout::{Layout, ReleaseInfo, Source};

/// The fixture binary.
const FIXTURE: &str = env!("CARGO_BIN_EXE_ve_launch_fixture");
/// The release program's file name.
pub const PROGRAM: &str = if cfg!(windows) { "app.exe" } else { "app" };
/// How long a running release gets to reach the state a test waits for.
const WAIT_MAX: Duration = Duration::from_secs(30);
/// How often a wait looks again.
const POLL: Duration = Duration::from_millis(5);

/// Held for writing while a test writes program files, for reading while it starts a process.
///
/// A child forked while a program file is open for writing in another thread holds that descriptor until its exec,
/// and the program then fails to start with `ETXTBSY`. `Command::spawn` returns once the child has exec'd, so no
/// such descriptor outlives the read guard.
static WRITING: RwLock<()> = RwLock::new(());

/// Starts `cmd`, never while a test writes program files: every process a test starts goes through here.
pub fn spawn(cmd: &mut Command) -> std::io::Result<Child> {
    let _starting = WRITING.read().unwrap_or_else(PoisonError::into_inner);
    cmd.spawn()
}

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
        {
            let _writing = WRITING.write().unwrap_or_else(PoisonError::into_inner);
            copy_closed(Path::new(FIXTURE), &launcher);
        }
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
        fs::write(src.join("mode"), mode).expect("the mode");
        let info = ReleaseInfo {
            version: version.to_owned(),
            commit: None,
            source: Source::Local,
            installed: SystemTime::UNIX_EPOCH,
        };
        let id = {
            // add_dir copies the program again.
            let _writing = WRITING.write().unwrap_or_else(PoisonError::into_inner);
            copy_closed(Path::new(FIXTURE), &src.join(PROGRAM));
            self.layout.add_dir(&src, &info).expect("the release added")
        };
        self.layout.switch(&id).expect("the release made current");
        id
    }

    /// Adds release `version` as the good one, as after a trial it passed.
    pub fn add_good(&self, version: &str) -> ReleaseId {
        let id = self.add(version, "good");
        trial::mark_good(&self.install(), &id).expect("marked good");
        id
    }

    /// Gives release `id` a launcher of its own, `launcher` in its folder: the fixture with bytes added at its end.
    /// Returns those bytes.
    pub fn add_launcher(&self, id: &ReleaseId) -> Vec<u8> {
        let mut program = fs::read(FIXTURE).expect("the fixture binary");
        program.extend_from_slice(b"a newer launcher");
        let to = self.install().release_dir(id).join("launcher");
        let _writing = WRITING.write().unwrap_or_else(PoisonError::into_inner);
        copy_closed(Path::new(FIXTURE), &to);
        fs::write(&to, &program).expect("the newer launcher");
        program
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

    /// Runs the launcher with `args` to its end: a graphical start ends when the release does.
    pub fn start(&self, args: &[&str]) -> Output {
        self.run(&self.launcher, args)
    }

    /// Runs `program` with `args` as [`Self::start`] runs the launcher.
    pub fn run(&self, program: &Path, args: &[&str]) -> Output {
        let mut cmd = clean(Command::new(program));
        cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
        spawn(&mut cmd)
            .and_then(Child::wait_with_output)
            .expect("the launcher ran")
    }

    /// The launcher's command with `args`, its output piped, for a test that acts while it runs; start it with
    /// [`spawn`].
    pub fn command(&self, args: &[&str]) -> Command {
        let mut cmd = clean(Command::new(&self.launcher));
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    /// Waits until the file `name` exists in the install root: a release in mode `wait` writes `ready`.
    pub fn wait_for(&self, name: &str) {
        let path = self.root.join(name);
        let deadline = Instant::now() + WAIT_MAX;
        while !path.exists() {
            assert!(Instant::now() < deadline, "no {name} within {WAIT_MAX:?}");
            std::thread::sleep(POLL);
        }
    }

    /// The crash notes kept, oldest first.
    pub fn crash_notes(&self) -> Vec<PathBuf> {
        let dir = self.root.join(ve_launch::crash::CRASHES);
        let mut notes: Vec<PathBuf> = match fs::read_dir(&dir) {
            Ok(entries) => entries
                .map(|e| e.expect("a readable entry").path())
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("{} unreadable: {e}", dir.display()),
        };
        notes.sort();
        notes
    }
}

/// Copies the program `from` to `to` through a temporary name, so no file a test starts is ever open for writing
/// under its own name: another test thread forking meanwhile holds the writing descriptor until it execs.
fn copy_closed(from: &Path, to: &Path) {
    let mut tmp = to.as_os_str().to_owned();
    tmp.push(".part");
    fs::copy(from, &tmp).expect("the copy");
    fs::rename(&tmp, to).expect("the copy in place");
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
