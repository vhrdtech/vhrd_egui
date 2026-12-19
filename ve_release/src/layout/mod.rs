//! The kept release folders of an install and the state that points at one (CHR-48).
//!
//! ```text
//! ROOT/                       ~/.local/lib/APP on Linux, %LOCALAPPDATA%\Programs\APP on Windows
//!   releases/0.27.0-ab12cd3/  one folder per release: the program, the launcher, the rest of the payload,
//!                             and release.toml (version, commit, source, when added)
//!   releases/0.28.0-ef34aa1/
//!   state.toml                current, good, trial, failed, the last manifest serial
//!   state.lock                held while state.toml changes
//! ```
//!
//! - A release folder is written once: staged under a hidden name, checked, then renamed to its id. Nothing that
//!   runs is ever replaced, so a running program never sees its files change, and Windows file locks never matter.
//! - [`Layout::switch`] changes only `state.toml`: a new file, synced, then renamed over the old one, under
//!   `state.lock` so two processes never lose each other's change. A reader needs no lock.
//! - [`Layout::prune`] keeps the current, good and running releases and the newest `keep_releases` more; a removed
//!   folder is renamed away first, so a half-removed one never looks like a release.
//!
//! The state file is a flat TOML subset read with plain `std`, so the launcher reads it too.

mod flat;
mod state;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{error, fmt};

pub use flat::FlatError;
pub use state::{Fallback, ReleaseId, ReleaseInfo, SCHEMA, Source, State};

use crate::unpack::{self, Format, Limits, UnpackError};
use flat::{FLAT_BYTES_MAX, Flat};

/// How many releases [`Layout::prune`] keeps beyond the current, good and running ones, by default.
pub const KEEP_RELEASES_DEFAULT: usize = 3;

/// The folder of kept releases.
const RELEASES: &str = "releases";
/// The state file.
const STATE: &str = "state.toml";
/// The file locked while the state changes.
const LOCK: &str = "state.lock";
/// A release folder's own description.
pub const RELEASE_TOML: &str = "release.toml";
/// Prefix of a release folder being written.
const STAGING: &str = ".staging-";
/// Prefix of a release folder being removed.
const TRASH: &str = ".trash-";
/// Most hidden names tried before giving up.
const HIDDEN_TRIES_MAX: u32 = 1000;
/// Most local builds of one version and commit.
const LOCAL_MAX: u32 = 1000;

/// The header of `state.toml`.
const STATE_HEADER: &str = "The install's state, written by ve_release and read by the launcher.\n\
                            Edit only while the app is closed.";
/// The header of `release.toml`.
const RELEASE_HEADER: &str =
    "This release, as ve_release added it. The folder is never changed after.";

/// An install's root folder and the name of the program in each release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    root: PathBuf,
    program: String,
}

/// Why a layout step failed.
#[derive(Debug)]
pub enum LayoutError {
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
    /// No kept release has this id.
    NoSuchRelease(ReleaseId),
    /// A release with this id is kept already; release folders are written once.
    AlreadyKept(ReleaseId),
    /// A release lacks the program file.
    NoProgram(PathBuf),
    /// A version or commit makes no valid release id.
    BadId(String),
    /// The archive was refused or unreadable.
    Unpack(UnpackError),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Malformed { path, problem } => {
                write!(f, "{} is malformed: {problem}", path.display())
            }
            Self::NotInstalled => f.write_str("no release is installed"),
            Self::NoSuchRelease(id) => write!(f, "no release {id} is kept"),
            Self::AlreadyKept(id) => write!(f, "release {id} is kept already"),
            Self::NoProgram(path) => write!(f, "the release lacks its program {}", path.display()),
            Self::BadId(id) => write!(f, "{id:?} is no valid release id"),
            Self::Unpack(e) => write!(f, "{e}"),
        }
    }
}

impl error::Error for LayoutError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Unpack(e) => Some(e),
            _ => None,
        }
    }
}

fn io_at(path: &Path) -> impl Fn(io::Error) -> LayoutError + '_ {
    move |source| LayoutError::Io {
        path: path.to_owned(),
        source,
    }
}

/// One kept release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// Its id and folder name.
    pub id: ReleaseId,
    /// Its `release.toml`, or why that is missing or unreadable.
    pub info: Result<ReleaseInfo, String>,
}

/// What [`Layout::prune`] removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pruned {
    /// Releases removed.
    pub removed: Vec<ReleaseId>,
    /// Folders that could not be removed yet (a program still running from one on Windows), with why; the next
    /// prune tries again.
    pub left: Vec<(PathBuf, String)>,
}

/// A local build to add as a release: the files of a build folder, copied flat into the release.
#[derive(Clone, Debug)]
pub struct LocalBuild<'a> {
    /// The files: the program, the launcher, the desktop entry, the icon.
    pub files: &'a [PathBuf],
    /// The version.
    pub version: &'a str,
    /// The git commit, with `-dirty` where the tree had changes.
    pub commit: Option<&'a str>,
    /// When it is added.
    pub now: SystemTime,
}

impl Layout {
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

    /// The folder of release `id`.
    pub fn release_dir(&self, id: &ReleaseId) -> PathBuf {
        self.root.join(RELEASES).join(id.as_str())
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
    pub fn state(&self) -> Result<State, LayoutError> {
        let path = self.state_path();
        match read_flat(&path)? {
            None => Ok(State::default()),
            Some(flat) => State::from_flat(&flat).map_err(|p| LayoutError::Malformed {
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
    pub fn update<T>(
        &self,
        change: impl FnOnce(&mut State) -> Result<T, LayoutError>,
    ) -> Result<T, LayoutError> {
        fs::create_dir_all(&self.root).map_err(io_at(&self.root))?;
        let lock_path = self.root.join(LOCK);
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(io_at(&lock_path))?;
        lock.lock().map_err(io_at(&lock_path))?;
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

    /// Every kept release, newest first.
    ///
    /// # Errors
    ///
    /// The releases folder is unreadable.
    pub fn releases(&self) -> Result<Vec<Kept>, LayoutError> {
        let dir = self.root.join(RELEASES);
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io_at(&dir)(e)),
        };
        let mut kept = Vec::new();
        for entry in entries {
            let entry = entry.map_err(io_at(&dir))?;
            let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|n| ReleaseId::new(n).ok())
            else {
                continue;
            };
            if !entry.file_type().map_err(io_at(&dir))?.is_dir() {
                continue;
            }
            let info = read_release_info(&entry.path()).map_err(|e| e.to_string());
            kept.push(Kept { id, info });
        }
        let installed = |k: &Kept| {
            k.info
                .as_ref()
                .map_or(SystemTime::UNIX_EPOCH, |i| i.installed)
        };
        kept.sort_by(|a, b| {
            installed(b)
                .cmp(&installed(a))
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(kept)
    }

    /// Adds the release in archive `archive` as release `id` of `info`: unpacked into a staging folder under
    /// `limits`, checked for the program, then given its name.
    ///
    /// # Errors
    ///
    /// The archive was refused, it lacks the program, or a release `id` is kept already.
    pub fn add_archive(
        &self,
        archive: &Path,
        format: Format,
        limits: &Limits,
        info: &ReleaseInfo,
    ) -> Result<ReleaseId, LayoutError> {
        let id =
            ReleaseId::of(&info.version, info.commit.as_deref()).map_err(LayoutError::BadId)?;
        let staging = self.stage()?;
        unpack::unpack_file(archive, format, &staging.dir, limits).map_err(LayoutError::Unpack)?;
        self.commit_new(staging, &id, info)?;
        Ok(id)
    }

    /// Adds a copy of the release folder `src` (regular files and folders; links are refused) as the release of
    /// `info`.
    ///
    /// # Errors
    ///
    /// Copying failed, `src` holds a link, it lacks the program, or the release is kept already.
    pub fn add_dir(&self, src: &Path, info: &ReleaseInfo) -> Result<ReleaseId, LayoutError> {
        let id =
            ReleaseId::of(&info.version, info.commit.as_deref()).map_err(LayoutError::BadId)?;
        let staging = self.stage()?;
        copy_tree(src, &staging.dir)?;
        self.commit_new(staging, &id, info)?;
        Ok(id)
    }

    /// Adds a local build as a new release `VERSION-COMMIT-localN`, `N` the first number not kept yet.
    ///
    /// # Errors
    ///
    /// A file could not be copied, the program is not among the files, or the version and commit make no id.
    pub fn add_local_build(&self, build: &LocalBuild<'_>) -> Result<ReleaseId, LayoutError> {
        let base = ReleaseId::of(build.version, build.commit).map_err(LayoutError::BadId)?;
        let staging = self.stage()?;
        for file in build.files {
            let name = file
                .file_name()
                .ok_or_else(|| LayoutError::NoProgram(file.clone()))?;
            let to = staging.dir.join(name);
            fs::copy(file, &to).map_err(io_at(file))?;
            File::open(&to)
                .and_then(|f| f.sync_all())
                .map_err(io_at(&to))?;
        }
        let info = ReleaseInfo {
            version: build.version.to_owned(),
            commit: build.commit.map(str::to_owned),
            source: Source::Local,
            installed: build.now,
        };
        let mut staging = staging;
        for n in 1..=LOCAL_MAX {
            let id = ReleaseId::new(&format!("{base}-local{n}")).map_err(LayoutError::BadId)?;
            match self.commit(staging, &id, &info)? {
                Ok(()) => return Ok(id),
                Err(back) => staging = back,
            }
        }
        Err(LayoutError::AlreadyKept(base))
    }

    /// Makes `id` the current release. It goes on trial unless it is the good release; a release that failed its
    /// trial before gets a new one.
    ///
    /// # Errors
    ///
    /// No release `id` is kept, or the state could not be written.
    pub fn switch(&self, id: &ReleaseId) -> Result<(), LayoutError> {
        if !self.program(id).is_file() {
            return Err(LayoutError::NoSuchRelease(id.clone()));
        }
        self.update(|state| {
            state.current = Some(id.clone());
            state.failed.retain(|f| f != id);
            if state.good.as_ref() == Some(id) {
                state.trial = None;
            } else {
                state.trial = Some(id.clone());
            }
            state.trial_starts = 0;
            Ok(())
        })
    }

    /// Records the serial of a manifest that passed its checks; a lower one than recorded is kept as is.
    ///
    /// # Errors
    ///
    /// The state could not be written.
    pub fn record_serial(&self, serial: u64) -> Result<(), LayoutError> {
        self.update(|state| {
            state.serial = state.serial.max(serial);
            Ok(())
        })
    }

    /// Removes releases beyond the current, good, trial and `running` ones and the newest `keep_releases` others,
    /// and what an interrupted add or prune left behind.
    ///
    /// # Errors
    ///
    /// The state or the releases folder is unreadable. A folder that cannot be removed is reported in
    /// [`Pruned::left`] instead.
    pub fn prune(
        &self,
        keep_releases: usize,
        running: Option<&ReleaseId>,
    ) -> Result<Pruned, LayoutError> {
        self.update(|state| {
            let mut pruned = Pruned::default();
            let pinned = [&state.current, &state.good, &state.trial];
            let mut others = 0;
            for kept in self.releases()? {
                let keep = pinned.iter().any(|p| p.as_ref() == Some(&kept.id))
                    || running == Some(&kept.id);
                if keep {
                    continue;
                }
                if kept.info.is_ok() && others < keep_releases {
                    others += 1;
                    continue;
                }
                match self.remove_release(&kept.id) {
                    Ok(()) => pruned.removed.push(kept.id),
                    Err(e) => pruned
                        .left
                        .push((self.release_dir(&kept.id), e.to_string())),
                }
            }
            state.failed.retain(|f| self.release_dir(f).is_dir());
            self.sweep(&mut pruned)?;
            Ok(pruned)
        })
    }

    fn remove_release(&self, id: &ReleaseId) -> Result<(), LayoutError> {
        let dir = self.release_dir(id);
        let trash = self.hidden(TRASH, |path| fs::rename(&dir, path))?;
        fs::remove_dir_all(&trash).map_err(io_at(&trash))
    }

    /// Removes leftover trash folders and staging folders whose writer is gone.
    fn sweep(&self, pruned: &mut Pruned) -> Result<(), LayoutError> {
        let dir = self.root.join(RELEASES);
        for entry in fs::read_dir(&dir).map_err(io_at(&dir))? {
            let entry = entry.map_err(io_at(&dir))?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let path = entry.path();
            let stale = if name.starts_with(TRASH) {
                true
            } else if let Some(rest) = name.strip_prefix(STAGING) {
                if rest.ends_with(".lock") {
                    continue;
                }
                abandoned(&dir.join(format!("{name}.lock")))
            } else {
                false
            };
            if stale {
                let gone = fs::remove_dir_all(&path).or_else(|e| match e.kind() {
                    io::ErrorKind::NotFound => Ok(()),
                    _ => Err(e),
                });
                match gone {
                    Ok(()) => {
                        let lock = dir.join(format!("{name}.lock"));
                        // A lock file without its folder is harmless; it goes when it can.
                        fs::remove_file(lock).ok();
                    }
                    Err(e) => pruned.left.push((path, e.to_string())),
                }
            }
        }
        Ok(())
    }

    /// A new staging folder under `releases/`, locked while it is written.
    fn stage(&self) -> Result<Staging, LayoutError> {
        let releases = self.root.join(RELEASES);
        fs::create_dir_all(&releases).map_err(io_at(&releases))?;
        let mut lock = None;
        let dir = self.hidden(STAGING, |path| {
            fs::create_dir(path)?;
            let lock_path = lock_of(path);
            let file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&lock_path)?;
            file.lock()?;
            lock = Some((file, lock_path));
            Ok(())
        })?;
        let (lock, lock_path) = lock.expect("set when the folder was made");
        Ok(Staging {
            dir,
            lock: Some(lock),
            lock_path,
        })
    }

    /// The first free `releases/PREFIXn` that `make` succeeds on.
    fn hidden(
        &self,
        prefix: &str,
        mut make: impl FnMut(&Path) -> io::Result<()>,
    ) -> Result<PathBuf, LayoutError> {
        let releases = self.root.join(RELEASES);
        for n in 0..HIDDEN_TRIES_MAX {
            let path = releases.join(format!("{prefix}{n}"));
            match make(&path) {
                Ok(()) => return Ok(path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(io_at(&path)(e)),
            }
        }
        Err(LayoutError::Io {
            path: releases,
            source: io::Error::other("no free hidden name; prune the releases folder"),
        })
    }

    /// Checks the staged release, writes its `release.toml` and renames it to `id`. Gives the staging folder back
    /// when a release `id` is kept already.
    fn commit(
        &self,
        staging: Staging,
        id: &ReleaseId,
        info: &ReleaseInfo,
    ) -> Result<Result<(), Staging>, LayoutError> {
        if !staging.dir.join(&self.program).is_file() {
            return Err(LayoutError::NoProgram(PathBuf::from(&self.program)));
        }
        let toml = staging.dir.join(RELEASE_TOML);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&toml)
            .map_err(io_at(&toml))?;
        file.write_all(info.to_flat().render(RELEASE_HEADER).as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(io_at(&toml))?;
        drop(file);
        sync_dir(&staging.dir).map_err(io_at(&staging.dir))?;
        let to = self.release_dir(id);
        if to.exists() {
            // The next try under another id writes its own description.
            fs::remove_file(&toml).map_err(io_at(&toml))?;
            return Ok(Err(staging));
        }
        fs::rename(&staging.dir, &to).map_err(io_at(&to))?;
        let releases = self.root.join(RELEASES);
        sync_dir(&releases).map_err(io_at(&releases))?;
        staging.done();
        Ok(Ok(()))
    }

    /// [`Self::commit`] for an id that must be free.
    fn commit_new(
        &self,
        staging: Staging,
        id: &ReleaseId,
        info: &ReleaseInfo,
    ) -> Result<(), LayoutError> {
        self.commit(staging, id, info)?
            .map_err(|_| LayoutError::AlreadyKept(id.clone()))
    }
}

/// A staging folder and its lock; removed on drop unless committed.
struct Staging {
    dir: PathBuf,
    lock: Option<File>,
    lock_path: PathBuf,
}

impl Staging {
    fn done(mut self) {
        self.dir = PathBuf::new();
        drop(self.lock.take());
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if !self.dir.as_os_str().is_empty() {
            // Best effort: what stays is swept by the next prune.
            fs::remove_dir_all(&self.dir).ok();
        }
        drop(self.lock.take());
        fs::remove_file(&self.lock_path).ok();
    }
}

fn lock_of(staging: &Path) -> PathBuf {
    let mut name = staging.file_name().unwrap_or_default().to_owned();
    name.push(".lock");
    staging.with_file_name(name)
}

/// A staging folder is abandoned when its lock file is missing or nobody holds the lock.
fn abandoned(lock_path: &Path) -> bool {
    match OpenOptions::new().write(true).open(lock_path) {
        Err(_) => true,
        Ok(file) => file.try_lock().is_ok(),
    }
}

/// Reads a flat file; `None` when it does not exist.
fn read_flat(path: &Path) -> Result<Option<Flat>, LayoutError> {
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
        .map_err(|e| LayoutError::Malformed {
            path: path.to_owned(),
            problem: e.to_string(),
        })
}

fn read_release_info(dir: &Path) -> Result<ReleaseInfo, LayoutError> {
    let path = dir.join(RELEASE_TOML);
    let flat = read_flat(&path)?.ok_or_else(|| LayoutError::Malformed {
        path: path.clone(),
        problem: "missing".to_owned(),
    })?;
    ReleaseInfo::from_flat(&flat).map_err(|p| LayoutError::Malformed {
        path,
        problem: p.to_owned(),
    })
}

/// Writes `bytes` to `path` through a synced temporary file renamed over it.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), LayoutError> {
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
fn sync_dir(dir: &Path) -> io::Result<()> {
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

/// Copies the tree `src` into the empty folder `to`: regular files and folders, links refused.
fn copy_tree(src: &Path, to: &Path) -> Result<(), LayoutError> {
    for entry in fs::read_dir(src).map_err(io_at(src))? {
        let entry = entry.map_err(io_at(src))?;
        let from = entry.path();
        let dest = to.join(entry.file_name());
        let kind = entry.file_type().map_err(io_at(&from))?;
        if kind.is_dir() {
            fs::create_dir(&dest).map_err(io_at(&dest))?;
            copy_tree(&from, &dest)?;
        } else if kind.is_file() {
            fs::copy(&from, &dest).map_err(io_at(&from))?;
            File::open(&dest)
                .and_then(|f| f.sync_all())
                .map_err(io_at(&dest))?;
        } else {
            return Err(LayoutError::Io {
                path: from,
                source: io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "a link or special file in a release folder",
                ),
            });
        }
    }
    Ok(())
}
