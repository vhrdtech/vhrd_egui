//! The updater's work on the network, each piece on a thread of its own: the check fetches and checks the manifests,
//! the download fetches a payload and unpacks it into a new release folder. Both only report; what a found or an
//! added release means for the install, the worker decides.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::time::{Duration, Instant, SystemTime};
use std::{error, fmt, io, thread};

use ve_release::layout::{Layout, LayoutError, ReleaseId, ReleaseInfo, Source as From};
use ve_release::manifest::{
    self, Channel, Expect, Keys, MANIFEST_MAX, Refused, SIGNATURE_MAX, Verified,
};
use ve_release::unpack::Format;

use super::part::Downloads;
use super::{Event, Shared, unix};
use crate::fetch::{DownloadError, Fetch, FetchError};
use crate::managed::Source;
use crate::record::Record;
use crate::settings::Settings;
use crate::stored::RecordError;

/// The longest a download that moves goes without telling the worker.
const TELL_EVERY: Duration = Duration::from_secs(1);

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
    /// The thread of a check or a download could not start, or ended without an answer.
    Thread(io::Error),
    /// The new release could not be added or switched to.
    Layout(LayoutError),
    /// The new release's launcher and desktop entry could not be placed.
    #[cfg(target_os = "linux")]
    Install(ve_release::install::InstallError),
}

/// What a check found.
pub(crate) struct Found {
    /// The newest release of the channel, checked; `None`: it has none yet.
    pub newest: Option<Verified>,
    /// The record after the check.
    pub record: Record,
}

/// What a thread of the updater's works with.
pub(super) struct Work {
    pub layout: Layout,
    pub source: Arc<Source>,
    pub settings: Settings,
    pub shared: Arc<Shared>,
    pub events: SyncSender<Event>,
}

impl Work {
    /// Checks for the newest release on a thread of its own, which ends with [`Event::Checked`].
    pub(super) fn check(self, keys: Keys) -> io::Result<()> {
        let report = Report::new(self.events.clone(), |found| Event::Checked(Box::new(found)));
        thread::Builder::new()
            .name("ve_self_update check".to_owned())
            .spawn(move || report.send(self.find(&keys)))
            .map(|_| ())
    }

    /// Downloads and adds `v` on a thread of its own, which ends with [`Event::Added`].
    pub(super) fn download(self, v: Verified) -> io::Result<Job> {
        let job = Job {
            stop: Arc::new(AtomicBool::new(false)),
            meter: Arc::new(Meter::default()),
        };
        let report = Report::new(self.events.clone(), Event::Added);
        let its = job.clone();
        thread::Builder::new()
            .name("ve_self_update download".to_owned())
            .spawn(move || report.send(self.add(&v, &its)))
            .map(|_| job)
    }

    /// The manifests of the channel, checked, and the newest of them.
    fn find(&self, keys: &Keys) -> Result<Found, UpdateError> {
        let fetch = Fetch::new(&self.settings);
        let root = self.layout.root();
        let its = self.settings.channel;
        let record = Record::read_of(root, its).map_err(UpdateError::Record)?;
        let mut verified = Vec::new();
        for &channel in its.manifests() {
            let url = format!(
                "{}/{}.json",
                self.source.manifests_url.trim_end_matches('/'),
                channel.name()
            );
            let manifest = match fetch.small(&url, MANIFEST_MAX) {
                Ok(bytes) => bytes,
                // no manifest yet on this channel, not a failed check (CHR-51)
                Err(e) if e.is_not_found() => continue,
                Err(e) => return Err(UpdateError::Fetch(e)),
            };
            let signature = fetch
                .small(&format!("{url}.minisig"), SIGNATURE_MAX)
                .map_err(UpdateError::Fetch)?;
            // by a key not trusted here it has none, and the check refuses it
            let key = keys
                .signed_by(&manifest, &signature, channel)
                .unwrap_or_default();
            let expect = Expect {
                app: &self.source.app,
                channel,
                serial_seen: record.seen(channel, key),
                target: &self.source.target,
                download_max: self.settings.download_max.bytes(),
                now: SystemTime::now(),
            };
            let checked = manifest::check(&manifest, &signature, keys, &expect)
                .map_err(|source| UpdateError::Refused { channel, source })?;
            verified.push((checked, key.to_owned()));
        }
        let newest = manifest::newest(verified.iter().map(|(v, _)| v.clone()));
        let newest_seen = newest.as_ref().map(|v| v.manifest().version.to_string());
        let record = Record::update_of(root, its, |r| {
            for (v, key) in &verified {
                r.saw(v.manifest().channel, key, v.manifest().serial);
            }
            r.last_checked_unix = unix(SystemTime::now());
            r.newest_seen = newest_seen;
        })
        .map_err(UpdateError::Record)?;
        if let Some(app) = &self.source.attached {
            for (v, _) in &verified {
                app.tell(&v.manifest().attached);
            }
        }
        Ok(Found { newest, record })
    }

    /// Downloads `v`, or what its part file lacks, and unpacks it into a new release folder. It switches to nothing.
    fn add(&self, v: &Verified, job: &Job) -> Result<ReleaseId, UpdateError> {
        let id = release_id(v)?;
        let format = archive_format(&v.target().url)?;
        let downloads = Downloads::lock(self.layout.root())?;
        if self.layout.release_dir(&id).exists() {
            // another instance of the app added it meanwhile
            return Ok(id);
        }
        let mut part = downloads.part(&id, v.target())?;
        let stop = || job.stop.load(Ordering::Relaxed) || self.shared.stop.load(Ordering::Relaxed);
        let total = v.target().size.0;
        let mut told = None;
        let fetched = Fetch::new(&self.settings).download(v, part.file(), &stop, |done| {
            job.meter.done.store(done, Ordering::Relaxed);
            let percent = done.saturating_mul(100).checked_div(total);
            let now = Instant::now();
            let due = told.is_none_or(|(p, at)| {
                p != percent || now.saturating_duration_since(at) >= TELL_EVERY
            });
            if due {
                told = Some((percent, now));
                job.meter.tell(&self.events, Event::Arrived);
            }
        });
        fetched.map_err(|e| {
            if matches!(&e, DownloadError::Write(io) if io.kind() == io::ErrorKind::StorageFull) {
                // give the room back
                part.remove();
            }
            UpdateError::Download(e)
        })?;
        part.sync()?;
        job.meter.unpacking.store(true, Ordering::Relaxed);
        job.meter.tell(&self.events, Event::Arrived);
        let info = ReleaseInfo {
            version: v.manifest().version.to_string(),
            commit: Some(v.manifest().commit.clone()),
            source: From::Manifest {
                serial: v.manifest().serial,
            },
            installed: SystemTime::now(),
        };
        let added = self
            .layout
            .add_archive(part.path(), format, &self.source.unpack, &info);
        match added {
            Ok(_) | Err(LayoutError::AlreadyKept(_)) => {
                part.remove();
                Ok(id)
            }
            Err(e) => {
                if matches!(e, LayoutError::Unpack(_) | LayoutError::NoProgram(_)) {
                    // the whole payload is no release: nothing to go on with
                    part.remove();
                }
                Err(UpdateError::Layout(e))
            }
        }
    }
}

/// A download that runs.
#[derive(Clone)]
pub(super) struct Job {
    /// Set to end it at its next look, between two reads; cleared before that, it just goes on.
    pub stop: Arc<AtomicBool>,
    pub meter: Arc<Meter>,
}

/// How far a download is, as its thread tells the worker.
#[derive(Default)]
pub(super) struct Meter {
    pub done: AtomicU64,
    /// Whole and checked, being unpacked.
    pub unpacking: AtomicBool,
    /// An event about it waits in the channel already: one at a time, so a fast line never fills it.
    pub waiting: AtomicBool,
}

impl Meter {
    fn tell(&self, events: &SyncSender<Event>, event: Event) {
        if !self.waiting.swap(true, Ordering::AcqRel) && events.try_send(event).is_err() {
            self.waiting.store(false, Ordering::Release);
        }
    }
}

/// The answer a thread owes the worker: one that ends without it, by a panic, says so.
struct Report<T> {
    events: SyncSender<Event>,
    event: fn(Result<T, UpdateError>) -> Event,
    owed: bool,
}

impl<T> Report<T> {
    fn new(events: SyncSender<Event>, event: fn(Result<T, UpdateError>) -> Event) -> Self {
        Self {
            events,
            event,
            owed: true,
        }
    }

    fn send(mut self, answer: Result<T, UpdateError>) {
        self.owed = false;
        // no worker left: the app has quit
        self.events.send((self.event)(answer)).ok();
    }
}

impl<T> Drop for Report<T> {
    fn drop(&mut self) {
        if self.owed && thread::panicking() {
            let ended = io::Error::other("its thread ended unexpectedly");
            self.events
                .send((self.event)(Err(UpdateError::Thread(ended))))
                .ok();
        }
    }
}

/// The id of `v`'s release folder.
pub(super) fn release_id(v: &Verified) -> Result<ReleaseId, UpdateError> {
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

impl UpdateError {
    /// Whether the same download may go on by itself later.
    pub(super) fn may_pass(&self) -> bool {
        match self {
            Self::Download(e) => e.may_pass(),
            Self::Busy => true,
            _ => false,
        }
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
            Self::Thread(e) => write!(f, "the updater's work could not be done: {e}"),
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
            Self::Thread(e) => Some(e),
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
