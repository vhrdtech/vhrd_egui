//! The web build of a release, unpacked and checked before any of it leaves this PC.
//!
//! The archive `APP-VERSION-web.tar.gz` holds `manifest.json` and the files it names, nothing else:
//!
//! ```json
//! { "version": "1.2.0",
//!   "libraries": { "box_api": "0.13.2" },
//!   "files": [ { "path": "app/1.2.0/app.js", "bytes": 9, "sha256": "HEX",
//!                "gzip": { "bytes": 5, "sha256": "HEX" }, "brotli": { "bytes": 4, "sha256": "HEX" } } ] }
//! ```
//!
//! - A file is in the version's own folder `app/VERSION/`, or it is an entry point by the caller's rules. A build
//!   that would write anywhere else is refused whole.
//! - `gzip` and `brotli` stand for the file's compressed twins `PATH.gz` and `PATH.br` beside it. An entry point has
//!   none: a server prefers the twin, so three files would have to change in one moment.
//! - The unpacker refuses links, paths out of the folder and archives over its limits ([`ve_release::unpack`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use ve_release::manifest::{Bytes, Sha256Digest, Version};
use ve_release::unpack::{Format, Limits, UnpackError, unpack_file};

use super::entry::{EntryRule, entry, plain_path};
use crate::hash::hash_file;

/// The manifest's name, at the top of the archive.
const MANIFEST: &str = "manifest.json";

/// The largest manifest read.
const MANIFEST_BYTES_MAX: u64 = 1 << 20;

/// The caps on a web build: far above a real one, far below what fills a disk.
const LIMITS: Limits = Limits {
    entries_max: 1024,
    bytes_max: 512 << 20,
    path_bytes_max: 255,
    depth_max: 8,
};

/// The archive's name on the release.
pub(crate) fn archive_name(app: &str, version: &Version) -> String {
    format!("{app}-{version}-web.tar.gz")
}

/// A checked web build, unpacked in `dir`.
#[derive(Debug)]
pub(crate) struct Bundle {
    pub(crate) dir: PathBuf,
    /// The files of the version's own folder: once published they never change.
    pub(crate) versioned: BTreeMap<String, Bytes>,
    /// The entry points that may move to this version.
    pub(crate) entries: BTreeMap<String, Bytes>,
    /// The entry points that may not, with the reason.
    pub(crate) refused: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct WebManifest {
    version: Version,
    #[serde(default)]
    libraries: BTreeMap<String, Version>,
    files: Vec<WebFile>,
}

#[derive(Deserialize)]
struct WebFile {
    path: String,
    #[serde(flatten)]
    content: Content,
    gzip: Option<Content>,
    brotli: Option<Content>,
}

#[derive(Clone, Copy, Deserialize)]
struct Content {
    bytes: u64,
    sha256: Sha256Digest,
}

/// Why a web build is refused.
#[derive(Debug)]
pub(crate) enum BundleError {
    /// The archive could not be unpacked safely.
    Unpack(UnpackError),
    /// A file could not be read.
    Read { path: PathBuf, source: io::Error },
    /// The manifest is unreadable.
    Manifest(serde_json::Error),
    /// The build is of another version than the release.
    Version(Version),
    /// A path of the manifest or the archive, and what is wrong with it.
    Path { path: String, why: &'static str },
}

/// Unpacks `archive` into the new folder `dir` and checks it against its manifest, `version` and `rules`.
pub(crate) fn open(
    archive: &Path,
    dir: PathBuf,
    version: &Version,
    rules: &[EntryRule],
) -> Result<Bundle, BundleError> {
    fs::create_dir_all(&dir).map_err(|e| read_error(&dir, e))?;
    unpack_file(archive, Format::TarGz, &dir, &LIMITS).map_err(BundleError::Unpack)?;
    let manifest = manifest(&dir.join(MANIFEST))?;
    if manifest.version != *version {
        return Err(BundleError::Version(manifest.version));
    }
    let mut unnamed = files_below(&dir)?;
    unnamed.remove(MANIFEST);
    let own_folder = format!("app/{version}/");
    let mut bundle = Bundle {
        dir,
        versioned: BTreeMap::new(),
        entries: BTreeMap::new(),
        refused: BTreeMap::new(),
    };
    for file in manifest.files {
        let refused = |why| BundleError::Path {
            path: file.path.clone(),
            why,
        };
        if !plain_path(&file.path) {
            return Err(refused("is no plain path"));
        }
        let twins: Vec<(String, Content)> = [("gz", file.gzip), ("br", file.brotli)]
            .into_iter()
            .filter_map(|(ending, twin)| Some((format!("{}.{ending}", file.path), twin?)))
            .collect();
        if file.path.starts_with(&own_folder) {
            for (path, content) in twins.into_iter().chain([(file.path.clone(), file.content)]) {
                take(&bundle.dir, &path, content, &mut unnamed)?;
                bundle.versioned.insert(path, Bytes(content.bytes));
            }
            continue;
        }
        let Some(may_move) = entry(rules, &file.path, &manifest.libraries) else {
            return Err(refused(
                "is neither in the version's folder nor an entry point",
            ));
        };
        if !twins.is_empty() {
            return Err(refused("is an entry point with a compressed twin"));
        }
        take(&bundle.dir, &file.path, file.content, &mut unnamed)?;
        match may_move {
            Ok(()) => {
                bundle.entries.insert(file.path, Bytes(file.content.bytes));
            }
            Err(why) => {
                bundle.refused.insert(file.path, why);
            }
        }
    }
    if let Some(path) = unnamed.pop_first() {
        return Err(BundleError::Path {
            path,
            why: "is not in the build's manifest",
        });
    }
    if bundle.versioned.is_empty() {
        return Err(BundleError::Path {
            path: own_folder,
            why: "is empty",
        });
    }
    Ok(bundle)
}

fn manifest(path: &Path) -> Result<WebManifest, BundleError> {
    let mut text = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MANIFEST_BYTES_MAX).read_to_end(&mut text))
        .map_err(|e| read_error(path, e))?;
    serde_json::from_slice(&text).map_err(BundleError::Manifest)
}

/// The file at `path` is there once, with the content the manifest says.
fn take(
    dir: &Path,
    path: &str,
    content: Content,
    unnamed: &mut BTreeSet<String>,
) -> Result<(), BundleError> {
    let refused = |why| BundleError::Path {
        path: path.to_owned(),
        why,
    };
    if !unnamed.remove(path) {
        return Err(refused("is missing or named twice"));
    }
    let file = dir.join(path);
    let found = hash_file(&file).map_err(|e| read_error(&file, e))?;
    if found != (Bytes(content.bytes), content.sha256) {
        return Err(refused("differs from the build's manifest"));
    }
    Ok(())
}

/// The paths of all files below `dir`, with `/`. The unpacker wrote them, so there is no link among them.
fn files_below(dir: &Path) -> Result<BTreeSet<String>, BundleError> {
    let mut files = BTreeSet::new();
    let mut folders = vec![(dir.to_owned(), String::new())];
    while let Some((folder, prefix)) = folders.pop() {
        for found in fs::read_dir(&folder).map_err(|e| read_error(&folder, e))? {
            let found = found.map_err(|e| read_error(&folder, e))?;
            let path = format!("{prefix}{}", found.file_name().to_string_lossy());
            let kind = found
                .file_type()
                .map_err(|e| read_error(&found.path(), e))?;
            if kind.is_dir() {
                folders.push((found.path(), format!("{path}/")));
            } else {
                files.insert(path);
            }
        }
    }
    Ok(files)
}

fn read_error(path: &Path, source: io::Error) -> BundleError {
    BundleError::Read {
        path: path.to_owned(),
        source,
    }
}

impl fmt::Display for BundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unpack(_) => f.write_str("the web build's archive is refused"),
            Self::Read { path, .. } => write!(f, "{}", path.display()),
            Self::Manifest(_) => f.write_str("the web build's manifest is unreadable"),
            Self::Version(found) => write!(f, "the web build is of version {found}"),
            Self::Path { path, why } => write!(f, "the web build is refused: {path:?} {why}"),
        }
    }
}

impl std::error::Error for BundleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unpack(e) => Some(e),
            Self::Read { source, .. } => Some(source),
            Self::Manifest(e) => Some(e),
            Self::Version(_) | Self::Path { .. } => None,
        }
    }
}
