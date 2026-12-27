//! The updater's own small JSON files in the install's root: read with a size limit, changed under a lock and
//! written by rename, so two instances of the app never lose each other's change.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::{error, fmt};

use serde::Serialize;
use serde::de::DeserializeOwned;
use ve_release::layout::{StateError, write_atomic};

/// The file locked while one of the files changes.
const LOCK: &str = "updates.lock";

/// The largest file read; each takes a few hundred bytes.
const STORED_BYTES_MAX: u64 = 16 << 10;

/// Why one of the updater's own files, such as `updates.json` or `choice.json`, could not be read or written.
#[derive(Debug)]
pub enum RecordError {
    /// The file could not be read or locked.
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// The file is larger than such a file gets or not of its shape. Of `updates.json` the serials are
    /// lost, so it is never written over and no manifest is accepted until it is fixed or removed.
    Malformed {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        problem: String,
    },
    /// The file could not be written.
    Write(StateError),
}

/// One of the updater's files.
pub(crate) trait Stored: Default + Serialize + DeserializeOwned {
    /// Its name in the install's root.
    const FILE: &'static str;

    /// Whether a change may write over a malformed file: it holds nothing a person cannot say again.
    const REPLACEABLE: bool = false;

    /// The file of the install at `root`; the default when there is none yet.
    fn read(root: &Path) -> Result<Self, RecordError> {
        let path = root.join(Self::FILE);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => return Err(RecordError::Io { path, source }),
        };
        let mut bytes = Vec::new();
        file.take(STORED_BYTES_MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|source| RecordError::Io {
                path: path.clone(),
                source,
            })?;
        if u64::try_from(bytes.len()).map_or(true, |len| len > STORED_BYTES_MAX) {
            return Err(RecordError::Malformed {
                path,
                problem: format!("larger than {STORED_BYTES_MAX} bytes"),
            });
        }
        serde_json::from_slice(&bytes).map_err(|e| RecordError::Malformed {
            path,
            problem: e.to_string(),
        })
    }

    /// Changes the file of the install at `root` with `change`, under the lock.
    fn update(root: &Path, change: impl FnOnce(&mut Self)) -> Result<Self, RecordError> {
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
        let mut stored = match Self::read(root) {
            Err(RecordError::Malformed { .. }) if Self::REPLACEABLE => Self::default(),
            read => read?,
        };
        change(&mut stored);
        let path = root.join(Self::FILE);
        let json = serde_json::to_vec_pretty(&stored).map_err(|e| RecordError::Malformed {
            path: path.clone(),
            problem: e.to_string(),
        })?;
        write_atomic(&path, &json).map_err(RecordError::Write)?;
        Ok(stored)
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
