//! An install's root folder, its `state.toml` and the files every release folder holds.
//!
//! ```text
//! ROOT/                       ~/.local/lib/APP on Linux, %LOCALAPPDATA%\Programs\APP on Windows
//!   releases/0.27.0-ab12cd3/  one folder per release: the program, the launcher, the rest of the payload,
//!                             and release.toml (version, commit, source, when added)
//!   releases/0.28.0-ef34aa1/
//!   state.toml                current, good, trial, failed, the last fall back
//!   state.lock                held while state.toml changes
//! ```
//!
//! [`Install::update`] changes `state.toml` under `state.lock`: a new file, synced, then renamed over the old one,
//! so two processes never lose each other's change and a reader needs no lock. Writing release folders is
//! ve_release's part.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::{error, fmt};

use crate::flat::{FLAT_BYTES_MAX, Flat};
use crate::state::{ReleaseId, ReleaseInfo, State};

/// The folder of kept releases.
const RELEASES: &str = "releases";
/// The state file.
const STATE: &str = "state.toml";
/// The file locked while the state changes.
const LOCK: &str = "state.lock";
/// A release folder's own description.
pub const RELEASE_TOML: &str = "release.toml";

/// The header of `state.toml`.
const STATE_HEADER: &str = "The install's state, written by ve_release and read by the launcher.\n\
                            Edit only while the app is closed.";

/// An install's root folder and the name of the program in each release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    root: PathBuf,
    program: String,
}

/// Why reading or changing the state failed.
#[derive(Debug)]
pub enum StateError {
    /// A file or folder could not be read or written.
    Io {
        /// The path.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// `state.toml` or a `release.toml` does not parse.
    Malformed {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        problem: String,
    },
    /// No release is installed yet.
    NotInstalled,
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Malformed { path, problem } => {
                write!(f, "{} is malformed: {problem}", path.display())
            }
            Self::NotInstalled => f.write_str("no release is installed"),
        }
    }
}

impl error::Error for StateError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

fn io_at(path: &Path) -> impl Fn(io::Error) -> StateError + '_ {
    move |source| StateError::Io {
        path: path.to_owned(),
        source,
    }
}

impl Install {
    /// The install at `root`, whose releases each hold the program file `program` (with `.exe` on Windows).
    pub fn new(root: impl Into<PathBuf>, program: &str) -> Self {
        Self {
            root: root.into(),
            program: program.to_owned(),
        }
    }

    /// The root folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder holding every release folder.
    pub fn releases_dir(&self) -> PathBuf {
        self.root.join(RELEASES)
    }

    /// The folder of release `id`.
    pub fn release_dir(&self, id: &ReleaseId) -> PathBuf {
        self.releases_dir().join(id.as_str())
    }

    /// The name of the program file in each release.
    pub fn program_name(&self) -> &str {
        &self.program
    }

    /// The program of release `id`.
    pub fn program(&self, id: &ReleaseId) -> PathBuf {
        self.release_dir(id).join(&self.program)
    }

    /// The path of `state.toml`.
    pub fn state_path(&self) -> PathBuf {
        self.root.join(STATE)
    }

    /// The state; the default state when nothing is installed yet.
    ///
    /// # Errors
    ///
    /// The state file is unreadable or malformed.
    pub fn state(&self) -> Result<State, StateError> {
        let path = self.state_path();
        match read_flat(&path)? {
            None => Ok(State::default()),
            Some(flat) => State::from_flat(&flat).map_err(|p| StateError::Malformed {
                path,
                problem: p.to_owned(),
            }),
        }
    }

    /// Changes the state under the lock: reads it, lets `change` edit it, writes it back when `change` returns
    /// `Ok`. Returns what `change` returned.
    ///
    /// # Errors
    ///
    /// The lock, the read or the write failed, or `change` refused.
    pub fn update<T, E: From<StateError>>(
        &self,
        change: impl FnOnce(&mut State) -> Result<T, E>,
    ) -> Result<T, E> {
        let lock = self.lock()?;
        let mut state = self.state()?;
        let before = state.clone();
        let out = change(&mut state)?;
        if state != before {
            write_atomic(
                &self.state_path(),
                state.to_flat().render(STATE_HEADER).as_bytes(),
            )?;
        }
        drop(lock);
        Ok(out)
    }

    /// Waits for the lock every change of the install is made under, held until the file is dropped.
    pub(crate) fn lock(&self) -> Result<File, StateError> {
        fs::create_dir_all(&self.root).map_err(io_at(&self.root))?;
        let lock_path = self.root.join(LOCK);
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(io_at(&lock_path))?;
        lock.lock().map_err(io_at(&lock_path))?;
        Ok(lock)
    }

    /// The `release.toml` of release `id`.
    ///
    /// # Errors
    ///
    /// The file is missing, unreadable or malformed.
    pub fn release_info(&self, id: &ReleaseId) -> Result<ReleaseInfo, StateError> {
        read_release_info(&self.release_dir(id))
    }
}

/// Reads a flat file; `None` when it does not exist.
pub(crate) fn read_flat(path: &Path) -> Result<Option<Flat>, StateError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_at(path)(e)),
    };
    let mut text = String::new();
    file.take(FLAT_BYTES_MAX as u64 + 1)
        .read_to_string(&mut text)
        .map_err(io_at(path))?;
    Flat::parse(&text)
        .map(Some)
        .map_err(|e| StateError::Malformed {
            path: path.to_owned(),
            problem: e.to_string(),
        })
}

/// The `release.toml` in the release folder `dir`.
///
/// # Errors
///
/// The file is missing, unreadable or malformed.
pub fn read_release_info(dir: &Path) -> Result<ReleaseInfo, StateError> {
    let path = dir.join(RELEASE_TOML);
    let flat = read_flat(&path)?.ok_or_else(|| StateError::Malformed {
        path: path.clone(),
        problem: "missing".to_owned(),
    })?;
    ReleaseInfo::from_flat(&flat).map_err(|p| StateError::Malformed {
        path,
        problem: p.to_owned(),
    })
}

/// Writes `bytes` to `path` through a synced temporary file renamed over it.
///
/// # Errors
///
/// The temporary file could not be written or renamed.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), StateError> {
    let mut tmp_name = path.file_name().unwrap_or_default().to_owned();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    let mut file = File::create(&tmp).map_err(io_at(&tmp))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(io_at(&tmp))?;
    drop(file);
    fs::rename(&tmp, path).map_err(io_at(path))?;
    if let Some(parent) = path.parent() {
        sync_dir(parent).map_err(io_at(parent))?;
    }
    Ok(())
}

/// Syncs a folder's entries to disk, where the system allows it.
///
/// # Errors
///
/// The folder could not be opened or synced.
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        File::open(dir)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Ok(())
    }
}
