//! A check for a newer release and its install: fetch and check the manifests, download the payload against its
//! entry, unpack it into a new release folder, switch to it, prune.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};
use std::{error, fmt};

use ve_release::layout::{LayoutError, ReleaseId, ReleaseInfo, Source};
use ve_release::manifest::{
    self, Channel, Expect, Keys, MANIFEST_MAX, Refused, SIGNATURE_MAX, Verified, Version,
};
use ve_release::unpack::Format;
use ve_release::view::UpdateState;

use super::{Worker, unix};
use crate::fetch::{DownloadError, FetchError};
use crate::record::{Record, RecordError};
use crate::settings::Mode;

/// The folder of downloads under way, beside the releases.
const DOWNLOADS: &str = "downloads";

/// The file locked while a download and its unpack run; one at a time per install.
const DOWNLOADS_LOCK: &str = ".lock";

/// Most leftover files one sweep of the downloads folder removes.
const SWEEP_MAX: usize = 64;

/// Why a check or an update failed. What runs and what is installed stay as they were.
#[derive(Debug)]
pub enum UpdateError {
    /// The record of serials could not be read or written.
    Record(RecordError),
    /// A manifest or its signature could not be fetched.
    Fetch(FetchError),
    /// A manifest was refused.
    Refused {
        /// Whose manifest.
        channel: Channel,
        /// Why.
        source: Refused,
    },
    /// The download failed or does not match its manifest.
    Download(DownloadError),
    /// The payload's URL names no archive kind the app unpacks.
    Format(String),
    /// Another instance of the app downloads an update now.
    Busy,
    /// The downloads folder could not be prepared.
    Io {
        /// The path.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// The new release could not be added or switched to.
    Layout(LayoutError),
    /// The new release's launcher and desktop entry could not be placed.
    #[cfg(target_os = "linux")]
    Install(ve_release::install::InstallError),
}

impl Worker {
    /// A check, and with mode `download` the install of what it found.
    pub(super) fn check(&mut self, manual: bool) {
        if self.settings.mode == Mode::Off {
            return;
        }
        let Some(keys) = self.source.keys.clone() else {
            return;
        };
        self.state = UpdateState::Checking { manual };
        self.publish();
        self.state = match self.find(&keys) {
            Ok(None) => UpdateState::UpToDate { manual },
            Ok(Some(verified)) if self.settings.mode == Mode::Download => {
                self.install(&verified);
                self.schedule.checked(Instant::now());
                return;
            }
            Ok(Some(verified)) => {
                let state = UpdateState::Available {
                    version: verified.manifest().version.to_string(),
                    size: verified.target().size.0,
                };
                self.available = Some(verified);
                state
            }
            Err(e) => UpdateState::Failed {
                reason: e.to_string(),
            },
        };
        self.schedule.checked(Instant::now());
    }

    /// The manifests of the channel, checked; the newest one when it should be installed.
    fn find(&mut self, keys: &Keys) -> Result<Option<Verified>, UpdateError> {
        let root = self.layout.root().to_owned();
        let record = Record::read(&root).map_err(UpdateError::Record)?;
        let mut verified = Vec::new();
        for &channel in self.settings.channel.manifests() {
            let url = format!(
                "{}/{}.json",
                self.source.manifests_url.trim_end_matches('/'),
                channel.name()
            );
            let manifest = match self.fetch.small(&url, MANIFEST_MAX) {
                Ok(bytes) => bytes,
                // no manifest yet on this channel, not a failed check (CHR-51)
                Err(e) if e.is_not_found() => continue,
                Err(e) => return Err(UpdateError::Fetch(e)),
            };
            let signature = self
                .fetch
                .small(&format!("{url}.minisig"), SIGNATURE_MAX)
                .map_err(UpdateError::Fetch)?;
            let expect = Expect {
                app: &self.source.app,
                channel,
                serial_seen: record.serials.get(&channel).copied(),
                target: &self.source.target,
                download_max: self.settings.download_max.bytes(),
            };
            let checked = manifest::check(&manifest, &signature, keys, &expect)
                .map_err(|source| UpdateError::Refused { channel, source })?;
            verified.push(checked);
        }
        let newest = manifest::newest(verified.iter().cloned());
        let newest_seen = newest.as_ref().map(|v| v.manifest().version.to_string());
        self.record = Record::update(&root, |r| {
            for v in &verified {
                r.saw(v.manifest().channel, v.manifest().serial);
            }
            r.last_checked_unix = unix(SystemTime::now());
            r.newest_seen = newest_seen;
        })
        .map_err(UpdateError::Record)?;
        match newest {
            Some(v) => self.offer(v),
            None => Ok(None),
        }
    }

    /// `v` when it is newer than the installed release, not kept already, and did not fail its trial here.
    fn offer(&self, v: Verified) -> Result<Option<Verified>, UpdateError> {
        let id = release_id(&v)?;
        let state = self
            .layout
            .state()
            .map_err(|e| UpdateError::Layout(e.into()))?;
        if state.failed.contains(&id) || self.layout.release_dir(&id).exists() {
            return Ok(None);
        }
        let installed = state.current.as_ref().unwrap_or(&self.running);
        let installed_version = self
            .layout
            .releases()
            .map_err(UpdateError::Layout)?
            .into_iter()
            .find(|k| &k.id == installed)
            .and_then(|k| k.info.ok())
            .and_then(|info| Version::parse(&info.version).ok());
        match installed_version {
            Some(version) if !v.is_newer_than(&version) => Ok(None),
            _ => Ok(Some(v)),
        }
    }

    /// Downloads, unpacks and switches to `v`; the state says how it went.
    pub(super) fn install(&mut self, v: &Verified) {
        self.state = match self.download_and_add(v) {
            Ok(()) => UpdateState::Idle,
            Err(UpdateError::Download(DownloadError::Stopped)) => return,
            Err(e) => UpdateState::Failed {
                reason: e.to_string(),
            },
        };
        self.reload();
    }

    fn download_and_add(&mut self, v: &Verified) -> Result<(), UpdateError> {
        let target = v.target();
        let format = archive_format(&target.url)?;
        let id = release_id(v)?;
        let version = v.manifest().version.to_string();
        let dir = self.layout.root().join(DOWNLOADS);
        let _lock = lock_downloads(&dir)?;
        let part = Part::create(&dir, &id)?;
        let total = target.size.0;
        let base = self.view(UpdateState::Downloading {
            version: version.clone(),
            done: 0,
            total,
        });
        self.shared.publish(base.clone());
        let mut file = &part.file;
        let mut shown = 0;
        self.fetch
            .download(
                &target.url,
                target.size,
                &mut file,
                v.payload_check(),
                &self.shared.stop,
                |done| {
                    let percent = done.saturating_mul(100).checked_div(total).unwrap_or(100);
                    if percent != shown {
                        shown = percent;
                        let mut view = base.clone();
                        if let Some(u) = view.updates.as_mut() {
                            u.state = UpdateState::Downloading {
                                version: version.clone(),
                                done,
                                total,
                            };
                        }
                        self.shared.publish(view);
                    }
                },
            )
            .map_err(UpdateError::Download)?;
        part.file.sync_all().map_err(|source| UpdateError::Io {
            path: part.path.clone(),
            source,
        })?;
        self.state = UpdateState::Verifying { version };
        self.publish();
        let info = ReleaseInfo {
            version: v.manifest().version.to_string(),
            commit: Some(v.manifest().commit.clone()),
            source: Source::Manifest {
                serial: v.manifest().serial,
            },
            installed: SystemTime::now(),
        };
        match self
            .layout
            .add_archive(&part.path, format, &self.source.unpack, &info)
        {
            Ok(_) | Err(LayoutError::AlreadyKept(_)) => {}
            Err(e) => return Err(UpdateError::Layout(e)),
        }
        drop(part);
        self.layout.switch(&id).map_err(UpdateError::Layout)?;
        // what cannot be removed now is tried again by the next prune
        self.layout
            .prune(self.settings.keep_releases, Some(&self.running))
            .map_err(UpdateError::Layout)?;
        #[cfg(target_os = "linux")]
        if let Some(place) = &self.source.place {
            ve_release::install::place(&place.home, &place.app(), &id)
                .map_err(UpdateError::Install)?;
        }
        Ok(())
    }
}

/// The id of `v`'s release folder.
fn release_id(v: &Verified) -> Result<ReleaseId, UpdateError> {
    let m = v.manifest();
    ReleaseId::of(&m.version.to_string(), Some(&m.commit))
        .map_err(|bad| UpdateError::Layout(LayoutError::BadId(bad)))
}

/// The archive kind of the payload at `url`, by its file name.
fn archive_format(url: &str) -> Result<Format, UpdateError> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or(path);
    Format::of_name(name).ok_or_else(|| UpdateError::Format(url.to_owned()))
}

/// Locks the downloads folder for this download, then removes what an interrupted one left: nothing else
/// downloads while the lock is held.
fn lock_downloads(dir: &Path) -> Result<File, UpdateError> {
    let io_at = |path: &Path| {
        let path = path.to_owned();
        move |source| UpdateError::Io { path, source }
    };
    fs::create_dir_all(dir).map_err(io_at(dir))?;
    let lock_path = dir.join(DOWNLOADS_LOCK);
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(io_at(&lock_path))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Err(UpdateError::Busy),
        Err(std::fs::TryLockError::Error(e)) => return Err(io_at(&lock_path)(e)),
    }
    for entry in fs::read_dir(dir)
        .map_err(io_at(dir))?
        .take(SWEEP_MAX)
        .flatten()
    {
        if entry.file_name() != DOWNLOADS_LOCK {
            // best effort: what stays is swept by the next download
            fs::remove_file(entry.path()).ok();
        }
    }
    Ok(lock)
}

/// A download's file, removed when dropped.
struct Part {
    path: PathBuf,
    file: File,
}

impl Part {
    fn create(dir: &Path, id: &ReleaseId) -> Result<Self, UpdateError> {
        let path = dir.join(format!("{id}.part"));
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|source| UpdateError::Io {
                path: path.clone(),
                source,
            })?;
        Ok(Self { path, file })
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        // best effort: what stays is swept by the next download
        fs::remove_file(&self.path).ok();
    }
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Record(e) => write!(f, "{e}"),
            Self::Fetch(e) => write!(f, "{e}"),
            Self::Refused { channel, source } => {
                write!(f, "the {channel} manifest was refused: {source}")
            }
            Self::Download(e) => write!(f, "{e}"),
            Self::Format(url) => write!(f, "{url} is no archive the app unpacks (.tar.gz or .zip)"),
            Self::Busy => f.write_str("another instance of the app is downloading an update"),
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Layout(e) => write!(f, "{e}"),
            #[cfg(target_os = "linux")]
            Self::Install(e) => write!(f, "{e}"),
        }
    }
}

impl error::Error for UpdateError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Record(e) => Some(e),
            Self::Fetch(e) => Some(e),
            Self::Refused { source, .. } => Some(source),
            Self::Download(e) => Some(e),
            Self::Io { source, .. } => Some(source),
            Self::Layout(e) => Some(e),
            #[cfg(target_os = "linux")]
            Self::Install(e) => Some(e),
            Self::Format(_) | Self::Busy => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_archive_kind_comes_from_the_file_name_of_the_url() {
        assert!(
            archive_format("https://example.org/app-0.28.0-x86_64-unknown-linux-gnu.tar.gz")
                .is_ok()
        );
        assert!(archive_format("https://example.org/dl/app.zip?token=1#x").is_ok());
        assert!(archive_format("https://example.org/app.exe").is_err());
        assert!(archive_format("https://example.org/app.tar.gz/").is_err());
    }
}
