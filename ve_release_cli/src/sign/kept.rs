//! The downloads of a draft, kept in the user's cache folder for the next run (CHR-56).
//!
//! The folder is `CACHE/ve-release/OWNER/NAME/TAG`, with `CACHE` the user's cache folder: `$XDG_CACHE_HOME` or
//! `~/.cache` on Linux, `~/Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows. A run without one downloads into
//! its work folder and keeps nothing. What holds, and why:
//!
//! - **A kept file saves a download and nothing else.** It is used only when its SHA-256 is the digest the release
//!   lists for the asset in this run, so it is what a download would give now. Without a listed digest, or with
//!   another one, it is deleted and downloaded again. The size, attestation, checksum and manifest checks then run on
//!   it as on a fresh one, so a wrong kept file could at worst fail a run, never get signed.
//! - **Only the user reaches it.** Every folder from `ve-release` down is made with mode 0700 and set back to it in
//!   every run. No other user can swap a file between its check and its use. A program of the same user could, there
//!   as in the work folder of a run that keeps nothing.
//! - **No link is followed.** A link in place of one of these folders ends the run. A kept file that is a link, or
//!   has a second hard link, is deleted, not its target, and downloaded again.
//! - **A half file is never taken for a whole one.** `gh` writes into the folder [`PARTIAL`], emptied by every run. A
//!   file moves out of it, by a rename, after `gh` ended well and the size and the listed digest match.
//! - **One run at a time.** A run holds a lock on the file [`LOCK`], so no other run deletes or replaces its files.
//!
//! An asset's name never starts with a `.` ([`super::check::plain_name`]), so none is [`PARTIAL`] or [`LOCK`]. The
//! run writes nothing else here: the manifest with its new serial and the signature are in its work folder. The
//! folder goes once the release is published; the web build stays until its site has it ([`super::web`]).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use super::check;
use super::forge::Asset;
use super::{SignError, io_error};

/// The folder in the user's cache folder.
const ROOT: &str = "ve-release";

/// Where downloads are written until they are complete.
const PARTIAL: &str = ".partial";

/// The file a run holds a lock on.
const LOCK: &str = ".lock";

/// The kept downloads of one release, locked for this run.
pub(crate) struct Kept {
    dir: PathBuf,
    _lock: File,
}

/// What is kept of an asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// The file the release lists.
    Good,
    /// A file that was not usable, for this reason, and is deleted.
    Refused(&'static str),
}

impl Kept {
    /// The folder of the release `tag` of `repo` in the user's cache folder, or in `work` for a user without one.
    pub(crate) fn open(repo: &str, tag: &str, work: &Path) -> Result<Self, SignError> {
        Self::open_in(&user_cache().unwrap_or_else(|| work.to_owned()), repo, tag)
    }

    fn open_in(cache: &Path, repo: &str, tag: &str) -> Result<Self, SignError> {
        let parts: Vec<&str> = repo.split('/').chain([tag]).collect();
        if !parts.iter().all(|part| folder_name(part)) {
            let why = io::Error::new(io::ErrorKind::InvalidInput, "is no OWNER/NAME");
            return Err(io_error(Path::new(repo), why));
        }
        fs::create_dir_all(cache).map_err(|e| io_error(cache, e))?;
        let mut dir = cache.join(ROOT);
        private_dir(&dir)?;
        for part in parts {
            dir.push(part);
            private_dir(&dir)?;
        }
        let path = dir.join(LOCK);
        remove_link(&path).map_err(|e| io_error(&path, e))?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| io_error(&path, e))?;
        match lock.try_lock() {
            Ok(()) => Ok(Self { dir, _lock: lock }),
            Err(fs::TryLockError::WouldBlock) => Err(io_error(
                &dir,
                io::Error::other("another ve-release sign works on this release"),
            )),
            Err(fs::TryLockError::Error(e)) => Err(io_error(&path, e)),
        }
    }

    /// The folder with the kept files, each under its asset's name.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Whether something is there under the name of `asset`.
    pub(crate) fn has(&self, asset: &Asset) -> bool {
        fs::symlink_metadata(self.dir.join(&asset.name)).is_ok()
    }

    /// Looks at the kept file of `asset`. One that is not the file the release lists is deleted.
    pub(crate) fn look(&self, asset: &Asset) -> Result<Found, SignError> {
        let path = self.dir.join(&asset.name);
        let refused = match fs::symlink_metadata(&path) {
            Err(e) => return Err(io_error(&path, e)),
            Ok(found) if !found.is_file() || hard_linked(&found) => {
                "is a link or a folder, not a file"
            }
            Ok(_) if asset.digest.is_none() => "cannot be compared: the release lists no digest",
            Ok(_) => match check::downloaded(&self.dir, asset) {
                Ok(()) => return Ok(Found::Good),
                Err(check::CheckError::Read { path, source }) => {
                    return Err(io_error(&path, source));
                }
                Err(_) => "is not the file the release has now",
            },
        };
        remove(&path).map_err(|e| io_error(&path, e))?;
        Ok(Found::Refused(refused))
    }

    /// An empty folder for downloads that are not complete yet.
    pub(crate) fn partial(&self) -> Result<Partial<'_>, SignError> {
        let dir = self.dir.join(PARTIAL);
        // of a run that was killed
        remove(&dir).map_err(|e| io_error(&dir, e))?;
        private_dir(&dir)?;
        Ok(Partial { kept: self, dir })
    }

    /// Deletes all but the files `names`, which a later step needs.
    pub(crate) fn clear_but(&self, names: &[&str]) -> Result<(), SignError> {
        let entries = fs::read_dir(&self.dir).map_err(|e| io_error(&self.dir, e))?;
        for entry in entries {
            let entry = entry.map_err(|e| io_error(&self.dir, e))?;
            let name = entry.file_name();
            if name == LOCK || names.iter().any(|kept| name == **kept) {
                continue;
            }
            remove(&entry.path()).map_err(|e| io_error(&entry.path(), e))?;
        }
        Ok(())
    }

    /// Deletes the folder: the release is published.
    pub(crate) fn clear(&self) -> Result<(), SignError> {
        remove(&self.dir).map_err(|e| io_error(&self.dir, e))
    }
}

/// The folder of the downloads that are not complete yet, deleted with what is left in it when dropped.
pub(crate) struct Partial<'a> {
    kept: &'a Kept,
    dir: PathBuf,
}

impl Partial<'_> {
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Keeps the complete download of `asset`: it must be the file the release lists.
    pub(crate) fn keep(&self, asset: &Asset) -> Result<(), SignError> {
        check::downloaded(&self.dir, asset).map_err(SignError::Check)?;
        let to = self.kept.dir.join(&asset.name);
        fs::rename(self.dir.join(&asset.name), &to).map_err(|e| io_error(&to, e))
    }
}

impl Drop for Partial<'_> {
    fn drop(&mut self) {
        // what stays is deleted by the next run
        remove(&self.dir).ok();
    }
}

/// The user's cache folder.
fn user_cache() -> Option<PathBuf> {
    let folder = |variable: &str| {
        std::env::var_os(variable)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if cfg!(windows) {
        return folder("LOCALAPPDATA");
    }
    let in_home = if cfg!(target_os = "macos") {
        "Library/Caches"
    } else {
        ".cache"
    };
    folder("XDG_CACHE_HOME").or_else(|| folder("HOME").map(|home| home.join(in_home)))
}

/// Whether `name` is one folder's name on every OS, and not `.` or `..`.
fn folder_name(name: &str) -> bool {
    !name.trim_matches('.').is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
}

/// Makes `path` a folder that only the user can enter; its parent exists. A link there is refused.
fn private_dir(path: &Path) -> Result<(), SignError> {
    let mut new = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
    match new.create(path) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(io_error(path, e)),
    }
    let found = fs::symlink_metadata(path).map_err(|e| io_error(path, e))?;
    if !found.is_dir() {
        let why = io::Error::other("is a link or a file, not a folder");
        return Err(io_error(path, why));
    }
    // fails for a folder of another user
    #[cfg(unix)]
    fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .map_err(|e| io_error(path, e))?;
    Ok(())
}

/// Deletes `path`, a file, a link (never its target) or a folder with all in it; nothing there is fine.
fn remove(path: &Path) -> io::Result<()> {
    let removed = match fs::symlink_metadata(path) {
        Ok(found) if found.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) => Err(e),
    };
    match removed {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Deletes `path` where it is a link.
fn remove_link(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(found) if found.is_symlink() => fs::remove_file(path),
        _ => Ok(()),
    }
}

/// Whether the file has another name, through which it could change.
#[cfg(unix)]
fn hard_linked(found: &fs::Metadata) -> bool {
    std::os::unix::fs::MetadataExt::nlink(found) > 1
}

/// Windows gives the number of names only for an open file; the folder is the user's alone there too.
#[cfg(not(unix))]
fn hard_linked(_found: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repo_that_leaves_the_folder_is_refused() {
        let cache = tempfile::tempdir().expect("a scratch folder");
        for repo in ["../app", "owner/..", "owner//app", "/etc", "owner/a b", ""] {
            assert!(
                matches!(
                    Kept::open_in(cache.path(), repo, "v0.28.0"),
                    Err(SignError::Io { .. })
                ),
                "{repo:?}"
            );
        }
        let kept = Kept::open_in(cache.path(), "owner/.github", "v0.28.0+1").expect("a folder");
        let dir = cache.path().join("ve-release/owner/.github/v0.28.0+1");
        assert_eq!(kept.dir(), dir);
    }

    #[test]
    fn a_second_run_on_a_release_is_refused_until_the_first_ends() {
        let cache = tempfile::tempdir().expect("a scratch folder");
        let open = |tag| Kept::open_in(cache.path(), "owner/app", tag);
        let first = open("v0.28.0").expect("the first");
        assert!(matches!(open("v0.28.0"), Err(SignError::Io { .. })));
        open("v0.29.0").expect("another release");
        drop(first);
        open("v0.28.0").expect("the next");
    }
}
