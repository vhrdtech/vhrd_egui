//! The launcher beside `state.toml` replaced by the one a release carries: the update of the launcher itself, where
//! it sits in the install's root (Windows). In `~/.local/bin` (Linux) ve_release places it.
//!
//! The launcher runs meanwhile, watching the release. Windows refuses to write or replace a running program's file
//! but lets it be renamed, so the old one moves to `NAME.oldN.tmp`, which a later call removes.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use crate::install::{Install, StateError, sync_dir};
use crate::state::ReleaseId;

/// Old launchers beside the current one at most: each may still watch a running app.
const OLD_MAX: usize = 8;

impl Install {
    /// Puts the launcher that release `id` carries as `file` in place of `launcher`, the one that runs. True when it
    /// was replaced; false when it is the same already, or lies outside the root.
    ///
    /// # Errors
    ///
    /// A file could not be read, written or renamed; the launcher there before stays.
    pub fn place_launcher(
        &self,
        id: &ReleaseId,
        file: &str,
        launcher: &Path,
    ) -> Result<bool, StateError> {
        let _lock = self.lock()?;
        let folder = launcher.parent().unwrap_or(launcher);
        if canonical(folder)? != canonical(self.root())? {
            return Ok(false);
        }
        let new = self.release_dir(id).join(file);
        let old = free_old_name(launcher)?;
        if same_bytes(&new, launcher)? {
            return Ok(false);
        }
        let tmp = beside(launcher, ".tmp");
        copy_synced(&new, &tmp).map_err(at(&tmp))?;
        replace(&tmp, launcher, &old).map_err(at(launcher))?;
        sync_dir(folder).map_err(at(folder))?;
        Ok(true)
    }
}

fn at(path: &Path) -> impl Fn(io::Error) -> StateError + '_ {
    move |source| StateError::Io {
        path: path.to_owned(),
        source,
    }
}

fn canonical(path: &Path) -> Result<PathBuf, StateError> {
    fs::canonicalize(path).map_err(at(path))
}

/// The file `path` with `suffix` after its name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    path.with_file_name(name)
}

/// Whether two program files hold the same bytes.
fn same_bytes(a: &Path, b: &Path) -> Result<bool, StateError> {
    let len = |path: &Path| fs::metadata(path).map(|m| m.len()).map_err(at(path));
    if len(a)? != len(b)? {
        return Ok(false);
    }
    let read = |path: &Path| fs::read(path).map_err(at(path));
    Ok(read(a)? == read(b)?)
}

/// Copies the program `from` to `to`, on disk when this returns.
fn copy_synced(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to)?;
    OpenOptions::new()
        .write(true)
        .open(to)
        .and_then(|file: File| file.sync_all())
}

/// Removes the old launchers no process runs any more, and names the first free place for the next one.
fn free_old_name(launcher: &Path) -> Result<PathBuf, StateError> {
    let mut free = None;
    for n in 0..OLD_MAX {
        let old = beside(launcher, &format!(".old{n}.tmp"));
        match fs::remove_file(&old) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            // It still runs.
            Err(_) => continue,
        }
        free.get_or_insert(old);
    }
    free.ok_or_else(|| {
        let why = format!("{OLD_MAX} old launchers still run");
        at(launcher)(io::Error::new(io::ErrorKind::ResourceBusy, why))
    })
}

/// Moves `new` to `launcher`. On Windows the running launcher first moves to `old`, and back when that fails.
fn replace(new: &Path, launcher: &Path, old: &Path) -> io::Result<()> {
    if !cfg!(windows) {
        return fs::rename(new, launcher);
    }
    fs::rename(launcher, old)?;
    fs::rename(new, launcher).or_else(|failed| fs::rename(old, launcher).and(Err(failed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "app-launch";

    /// An install whose release `id` carries the launcher `new`, with the launcher `old` in the root.
    fn install(dir: &Path, new: &str, old: &str) -> (Install, ReleaseId, PathBuf) {
        let install = Install::new(dir.join("root"), "app");
        let id = ReleaseId::new("0.2.0").expect("an id");
        fs::create_dir_all(install.release_dir(&id)).expect("a release folder");
        fs::write(install.release_dir(&id).join(FILE), new).expect("the new launcher");
        let launcher = install.root().join("app-launcher");
        fs::write(&launcher, old).expect("the old launcher");
        (install, id, launcher)
    }

    #[test]
    fn the_releases_launcher_replaces_the_one_in_the_root_once() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let (install, id, launcher) = install(dir.path(), "new", "old");
        assert!(
            install
                .place_launcher(&id, FILE, &launcher)
                .expect("placed")
        );
        assert_eq!(fs::read_to_string(&launcher).expect("there"), "new");
        assert!(!install.place_launcher(&id, FILE, &launcher).expect("same"));
        let left = fs::read_dir(install.root())
            .expect("the root")
            .filter(|e| {
                let name = e.as_ref().expect("an entry").file_name();
                name.to_string_lossy().ends_with(".tmp")
            })
            .count();
        assert_eq!(left, 0, "the second call removed the old launcher");
    }

    #[test]
    fn a_launcher_outside_the_root_stays() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let (install, id, _) = install(dir.path(), "new", "old");
        let bin = dir.path().join("app-launcher");
        fs::write(&bin, "old").expect("a launcher elsewhere");
        assert!(!install.place_launcher(&id, FILE, &bin).expect("left"));
        assert_eq!(fs::read_to_string(&bin).expect("there"), "old");
    }

    #[test]
    fn a_release_without_a_launcher_leaves_the_old_one() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let (install, id, launcher) = install(dir.path(), "new", "old");
        assert!(
            install
                .place_launcher(&id, "missing", &launcher)
                .is_err_and(|e| e.to_string().contains("missing"))
        );
        assert_eq!(fs::read_to_string(&launcher).expect("there"), "old");
    }
}
