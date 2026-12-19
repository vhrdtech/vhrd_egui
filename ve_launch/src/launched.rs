//! The release's side of a start: what the launcher told it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, error, fmt, fs, io};

use crate::install::Install;
use crate::launch::{ENV_LAUNCHER, ENV_RELEASE, ENV_ROOT, ENV_TRIAL, ENV_WATCHER, RESTART_CODE};
use crate::state::ReleaseId;

/// What the launcher told the release it started.
///
/// The app builds its [`Install`] from it to mark itself good, restarts through [`Self::launcher`] (ve_update's
/// `Relaunch`), and knows it runs on trial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launched {
    /// The install's root folder.
    pub root: PathBuf,
    /// The release running.
    pub release: ReleaseId,
    /// Whether it runs on trial: it should mark itself good once its window has drawn and its self-check passed.
    pub on_trial: bool,
    /// The launcher: the program a restart starts, so the restart runs the current release and counts its trial.
    pub launcher: PathBuf,
    /// The pid of the launcher watching this process (a graphical start): a restart exits with
    /// [`RESTART_CODE`] and the launcher starts the current release. `None` for a command-line start.
    pub watcher: Option<u32>,
}

/// Why the launcher's variables are unusable.
#[derive(Debug)]
pub enum LaunchedError {
    /// A variable is missing or malformed.
    Variable {
        /// Its name.
        name: &'static str,
        /// What is wrong.
        problem: &'static str,
    },
    /// The running program's path could not be read.
    OwnPath(io::Error),
}

impl fmt::Display for LaunchedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Variable { name, problem } => write!(f, "{name}: {problem}"),
            Self::OwnPath(e) => write!(f, "the program's own path is unknown: {e}"),
        }
    }
}

impl error::Error for LaunchedError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::OwnPath(e) => Some(e),
            Self::Variable { .. } => None,
        }
    }
}

impl Launched {
    /// What the launcher told this process; `None` when no launcher started it. Variables inherited from another
    /// app's process (a terminal opened from it) do not count: the running program must sit in the release folder
    /// they name.
    ///
    /// # Errors
    ///
    /// A variable is malformed, or the program's own path is unknown.
    pub fn from_env() -> Result<Option<Self>, LaunchedError> {
        let exe = env::current_exe().map_err(LaunchedError::OwnPath)?;
        Self::from_vars(|name| env::var_os(name), &exe)
    }

    /// [`Self::from_env`] on the variables `var` gives, for the program at `exe`.
    fn from_vars(
        var: impl Fn(&str) -> Option<OsString>,
        exe: &Path,
    ) -> Result<Option<Self>, LaunchedError> {
        let Some(root) = var(ENV_ROOT) else {
            return Ok(None);
        };
        let missing = |name| LaunchedError::Variable {
            name,
            problem: "missing",
        };
        let release = var(ENV_RELEASE).ok_or(missing(ENV_RELEASE))?;
        let release = release
            .to_str()
            .and_then(|r| ReleaseId::new(r).ok())
            .ok_or(LaunchedError::Variable {
                name: ENV_RELEASE,
                problem: "no valid release id",
            })?;
        let on_trial = match var(ENV_TRIAL).ok_or(missing(ENV_TRIAL))?.to_str() {
            Some("1") => true,
            Some("0") => false,
            _ => {
                return Err(LaunchedError::Variable {
                    name: ENV_TRIAL,
                    problem: "neither 1 nor 0",
                });
            }
        };
        let launcher = PathBuf::from(var(ENV_LAUNCHER).ok_or(missing(ENV_LAUNCHER))?);
        let watcher = var(ENV_WATCHER)
            .map(|w| {
                w.to_str()
                    .and_then(|w| w.parse::<u32>().ok())
                    .filter(|&pid| pid > 0)
                    .ok_or(LaunchedError::Variable {
                        name: ENV_WATCHER,
                        problem: "no pid",
                    })
            })
            .transpose()?;
        let launched = Self {
            root: PathBuf::from(root),
            release,
            on_trial,
            launcher,
            watcher,
        };
        let release_dir = Install::new(&launched.root, "").release_dir(&launched.release);
        Ok(inside(exe, &release_dir).then_some(launched))
    }

    /// The exit code that asks the watching launcher for a restart; `None` without one.
    pub fn restart_code(&self) -> Option<u8> {
        self.watcher.map(|_| RESTART_CODE)
    }

    /// The install, whose releases hold the program file `program`.
    pub fn install(&self, program: &str) -> Install {
        Install::new(&self.root, program)
    }
}

/// True when `path` lies in the folder `dir`, both resolved.
fn inside(path: &Path, dir: &Path) -> bool {
    match (fs::canonicalize(path), fs::canonicalize(dir)) {
        (Ok(path), Ok(dir)) => path.starts_with(dir),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    struct Scratch {
        _dir: tempfile::TempDir,
        root: PathBuf,
        exe: PathBuf,
    }

    fn scratch() -> Scratch {
        let dir = tempfile::tempdir().expect("a scratch root");
        let root = dir.path().join("app");
        let release = root.join("releases/0.1.0");
        fs::create_dir_all(&release).expect("a release folder");
        let exe = release.join("app");
        fs::write(&exe, "").expect("a program");
        Scratch {
            _dir: dir,
            root,
            exe,
        }
    }

    fn vars(s: &Scratch, release: &str, trial: &str) -> BTreeMap<&'static str, OsString> {
        BTreeMap::from([
            (ENV_ROOT, s.root.clone().into_os_string()),
            (ENV_RELEASE, OsString::from(release)),
            (ENV_TRIAL, OsString::from(trial)),
            (ENV_LAUNCHER, OsString::from("/bin/app")),
        ])
    }

    fn read(
        vars: &BTreeMap<&'static str, OsString>,
        exe: &Path,
    ) -> Result<Option<Launched>, LaunchedError> {
        Launched::from_vars(|name| vars.get(name).cloned(), exe)
    }

    #[test]
    fn the_launchers_variables_are_read() {
        let s = scratch();
        let launched = read(&vars(&s, "0.1.0", "1"), &s.exe)
            .expect("valid")
            .expect("launched");
        assert_eq!(launched.release.as_str(), "0.1.0");
        assert!(launched.on_trial);
        assert_eq!(launched.launcher, PathBuf::from("/bin/app"));
        assert_eq!(launched.watcher, None, "a command-line start");
        assert_eq!(launched.restart_code(), None);
        let mut v = vars(&s, "0.1.0", "0");
        v.insert(ENV_WATCHER, OsString::from("42"));
        let watched = read(&v, &s.exe).expect("valid").expect("launched");
        assert_eq!(watched.watcher, Some(42));
        assert_eq!(watched.restart_code(), Some(RESTART_CODE));
        assert_eq!(launched.install("app").program(&launched.release), s.exe);
    }

    #[test]
    fn no_launcher_or_another_apps_variables_mean_none() {
        let s = scratch();
        assert!(matches!(read(&BTreeMap::new(), &s.exe), Ok(None)));
        let elsewhere = s.root.join("other");
        fs::write(&elsewhere, "").expect("another program");
        assert!(matches!(
            read(&vars(&s, "0.1.0", "0"), &elsewhere),
            Ok(None)
        ));
        assert!(
            matches!(read(&vars(&s, "0.2.0", "0"), &s.exe), Ok(None)),
            "another release's folder"
        );
    }

    #[test]
    fn malformed_variables_are_refused() {
        let s = scratch();
        for (release, trial, name) in [("../x", "1", ENV_RELEASE), ("0.1.0", "yes", ENV_TRIAL)] {
            let got = read(&vars(&s, release, trial), &s.exe);
            assert!(
                matches!(got, Err(LaunchedError::Variable { name: n, .. }) if n == name),
                "{got:?}"
            );
        }
        let mut v = vars(&s, "0.1.0", "1");
        v.insert(ENV_WATCHER, OsString::from("zero"));
        assert!(matches!(
            read(&v, &s.exe),
            Err(LaunchedError::Variable {
                name: ENV_WATCHER,
                ..
            })
        ));
        let mut v = vars(&s, "0.1.0", "1");
        v.remove(ENV_LAUNCHER);
        assert!(matches!(
            read(&v, &s.exe),
            Err(LaunchedError::Variable {
                name: ENV_LAUNCHER,
                ..
            })
        ));
    }
}
