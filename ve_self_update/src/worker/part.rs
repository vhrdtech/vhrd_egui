//! `ROOT/downloads/`: the part files of downloads, one download at a time.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use ve_release::layout::ReleaseId;
use ve_release::manifest::{Bytes, Target};

use super::update::UpdateError;

/// The folder of downloads under way, beside the releases.
const DOWNLOADS: &str = "downloads";

/// The file locked while a download and its unpack run; one at a time per install.
const DOWNLOADS_LOCK: &str = ".lock";

/// Most leftover files one sweep of the downloads folder removes.
const SWEEP_MAX: usize = 64;

/// The downloads folder, locked for one download.
pub(super) struct Downloads {
    dir: PathBuf,
    _lock: File,
}

/// A download's file. It stays when the download ends early, to go on from; an empty one goes.
pub(super) struct Part {
    path: PathBuf,
    file: File,
}

fn io_at(path: &Path) -> impl FnOnce(io::Error) -> UpdateError + use<> {
    let path = path.to_owned();
    move |source| UpdateError::Io { path, source }
}

/// The name of the part file of `target` of release `id`: only bytes of the same release, size and SHA-256 are ever
/// gone on from.
fn part_name(id: &ReleaseId, target: &Target) -> String {
    format!("{id}-{}-{}.part", target.size.0, target.sha256)
}

/// How many bytes of `target` of release `id` the install at `root` keeps from a download that ended early.
pub(super) fn kept(root: &Path, id: &ReleaseId, target: &Target) -> Bytes {
    let path = root.join(DOWNLOADS).join(part_name(id, target));
    Bytes(
        fs::symlink_metadata(path)
            .ok()
            .filter(fs::Metadata::is_file)
            .map_or(0, |m| m.len().min(target.size.0)),
    )
}

/// Removes `path` unless it is what `wanted` says; a link is removed, never followed.
fn only(path: &Path, wanted: impl Fn(&fs::Metadata) -> bool) -> Result<(), UpdateError> {
    match fs::symlink_metadata(path) {
        Ok(m) if wanted(&m) => Ok(()),
        Ok(_) => fs::remove_file(path).map_err(io_at(path)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_at(path)(e)),
    }
}

impl Downloads {
    /// Locks the downloads folder of the install at `root`.
    pub(super) fn lock(root: &Path) -> Result<Self, UpdateError> {
        let dir = root.join(DOWNLOADS);
        only(&dir, fs::Metadata::is_dir)?;
        fs::create_dir_all(&dir).map_err(io_at(&dir))?;
        let path = dir.join(DOWNLOADS_LOCK);
        only(&path, fs::Metadata::is_file)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(io_at(&path))?;
        match lock.try_lock() {
            Ok(()) => Ok(Self { dir, _lock: lock }),
            Err(fs::TryLockError::WouldBlock) => Err(UpdateError::Busy),
            Err(fs::TryLockError::Error(e)) => Err(io_at(&path)(e)),
        }
    }

    /// The part file of `target` of release `id`, with what an earlier download left in it, open for reading and
    /// writing. Every other file in the folder goes.
    pub(super) fn part(&self, id: &ReleaseId, target: &Target) -> Result<Part, UpdateError> {
        let name = part_name(id, target);
        for entry in fs::read_dir(&self.dir)
            .map_err(io_at(&self.dir))?
            .take(SWEEP_MAX)
            .flatten()
        {
            let other = entry.file_name();
            if other != DOWNLOADS_LOCK && other != *name {
                // best effort: what stays is swept by the next download
                fs::remove_file(entry.path()).ok();
            }
        }
        let path = self.dir.join(name);
        only(&path, fs::Metadata::is_file)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(io_at(&path))?;
        Ok(Part { path, file })
    }
}

impl Part {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn file(&mut self) -> &mut File {
        &mut self.file
    }

    /// Syncs the file to disk.
    pub(super) fn sync(&self) -> Result<(), UpdateError> {
        self.file.sync_all().map_err(io_at(&self.path))
    }

    /// Empties the file, so that it goes when this is dropped.
    pub(super) fn remove(&mut self) {
        // best effort: what stays is checked again, or swept, by the next download
        self.file.set_len(0).ok();
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        if self.file.metadata().is_ok_and(|m| m.len() == 0) {
            // best effort: what stays is swept by the next download
            fs::remove_file(&self.path).ok();
        }
    }
}
