//! `ROOT/updates.json`: what the updater saw, kept between starts.
//!
//! - The highest manifest serial per channel, so a replayed older manifest is refused. Each channel counts its own
//!   serials, and the beta channel reads the stable manifest too, so one serial for both would refuse one of them.
//! - When the last check ended and the newest release it saw, for the update bar's menu.
//!
//! Changed under `ROOT/updates.lock`, written by rename, so two instances of the app never lose a serial.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::{error, fmt};

use serde::{Deserialize, Serialize};
use ve_release::layout::{StateError, write_atomic};
use ve_release::manifest::Channel;

/// The record file.
const RECORD: &str = "updates.json";

/// The file locked while the record changes.
const LOCK: &str = "updates.lock";

/// The largest record read; a few channels and a version take a few hundred bytes.
const RECORD_BYTES_MAX: u64 = 16 << 10;

/// What the updater saw.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    /// The highest serial of a manifest that passed its check, per channel.
    #[serde(default)]
    pub serials: BTreeMap<Channel, u64>,
    /// When the last check ended, in Unix seconds.
    #[serde(default)]
    pub last_checked_unix: Option<i64>,
    /// The newest release the last check saw.
    #[serde(default)]
    pub newest_seen: Option<String>,
}

/// Why the record could not be read or written.
#[derive(Debug)]
pub enum RecordError {
    /// The file could not be read or locked.
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// The file is larger than any record or no record of this shape. The serials in it are lost, so no manifest
    /// is accepted until it is fixed or removed.
    Malformed {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        problem: String,
    },
    /// The file could not be written.
    Write(StateError),
}

impl Record {
    /// The record of the install at `root`; the empty record when there is none yet.
    pub(crate) fn read(root: &Path) -> Result<Self, RecordError> {
        let path = root.join(RECORD);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => return Err(RecordError::Io { path, source }),
        };
        let mut bytes = Vec::new();
        file.take(RECORD_BYTES_MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|source| RecordError::Io {
                path: path.clone(),
                source,
            })?;
        if u64::try_from(bytes.len()).map_or(true, |len| len > RECORD_BYTES_MAX) {
            return Err(RecordError::Malformed {
                path,
                problem: format!("larger than {RECORD_BYTES_MAX} bytes"),
            });
        }
        serde_json::from_slice(&bytes).map_err(|e| RecordError::Malformed {
            path,
            problem: e.to_string(),
        })
    }

    /// Changes the record of the install at `root` with `change`, under its lock.
    pub(crate) fn update(root: &Path, change: impl FnOnce(&mut Self)) -> Result<Self, RecordError> {
        let lock_path = root.join(LOCK);
        let io_at = |path: &Path| {
            let path = path.to_owned();
            move |source| RecordError::Io { path, source }
        };
        fs::create_dir_all(root).map_err(io_at(root))?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(io_at(&lock_path))?;
        lock.lock().map_err(io_at(&lock_path))?;
        let mut record = Self::read(root)?;
        change(&mut record);
        let json = serde_json::to_vec_pretty(&record).map_err(|e| RecordError::Malformed {
            path: root.join(RECORD),
            problem: e.to_string(),
        })?;
        write_atomic(&root.join(RECORD), &json).map_err(RecordError::Write)?;
        Ok(record)
    }

    /// Records the serial of a manifest of `channel` that passed its check; a lower one leaves the record as is.
    pub(crate) fn saw(&mut self, channel: Channel, serial: u64) {
        let seen = self.serials.entry(channel).or_insert(serial);
        *seen = (*seen).max(serial);
    }
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Malformed { path, problem } => {
                write!(f, "{} is malformed: {problem}", path.display())
            }
            Self::Write(e) => write!(f, "{e}"),
        }
    }
}

impl error::Error for RecordError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Write(e) => Some(e),
            Self::Malformed { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serials_only_rise_per_channel_and_survive_a_new_read() {
        let root = tempfile::tempdir().expect("a scratch root");
        assert_eq!(
            Record::read(root.path()).expect("none yet"),
            Record::default()
        );
        Record::update(root.path(), |r| {
            r.saw(Channel::Stable, 41);
            r.saw(Channel::Beta, 7);
        })
        .expect("written");
        Record::update(root.path(), |r| {
            r.saw(Channel::Stable, 40);
            r.saw(Channel::Beta, 8);
        })
        .expect("written");
        let r = Record::read(root.path()).expect("read");
        assert_eq!(
            r.serials.get(&Channel::Stable),
            Some(&41),
            "a lower one is no change"
        );
        assert_eq!(r.serials.get(&Channel::Beta), Some(&8));
    }

    #[test]
    fn a_malformed_or_huge_record_is_an_error_not_a_fresh_start() {
        let root = tempfile::tempdir().expect("a scratch root");
        fs::write(root.path().join(RECORD), b"{ not json").expect("a broken record");
        assert!(matches!(
            Record::read(root.path()),
            Err(RecordError::Malformed { .. })
        ));
        assert!(
            Record::update(root.path(), |r| r.saw(Channel::Stable, 1)).is_err(),
            "no write over a record that lost its serials"
        );
        fs::write(root.path().join(RECORD), vec![b' '; 20 << 10]).expect("a huge record");
        assert!(matches!(
            Record::read(root.path()),
            Err(RecordError::Malformed { .. })
        ));
    }
}
