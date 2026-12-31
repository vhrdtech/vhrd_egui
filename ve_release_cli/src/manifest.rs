//! `ve-release manifest`: a release's unsigned manifest from its built packages, each named `TARGET=FILE`: a
//! build's size and SHA-256, streamed rather than read whole, and its download URL, the base URL and the file's own
//! name.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::path::PathBuf;

use clap::ValueEnum;
use ve_release::manifest::{Attached, Channel, Invalid, Launcher, Manifest, Target, Version};

use crate::attach::{AttachFileError, attach, parse_attachment};
use crate::hash::hash_file;

#[derive(clap::Args)]
pub(crate) struct ManifestArgs {
    /// The app this manifest is for
    #[arg(long)]
    app: String,
    /// The channel this manifest is for
    #[arg(long, value_enum)]
    channel: ChannelArg,
    /// The release's version
    #[arg(long, value_parser = parse_version)]
    version: Version,
    /// The git commit the release was built from, 7 to 64 lowercase hex digits
    #[arg(long)]
    commit: String,
    /// Raised by one with every manifest signed for the channel; a nightly's is YYYYMMDDNNNN, the day and count of its
    /// version
    #[arg(long)]
    serial: u64,
    /// Every target's URL is this, "/" and its file's name
    #[arg(long = "base-url")]
    base_url: String,
    /// Where the release notes are
    #[arg(long = "notes-url")]
    notes_url: Option<String>,
    /// When the release was published (RFC 3339), shown as given
    #[arg(long)]
    published: Option<String>,
    /// Raised whenever the launcher the payloads carry changes
    #[arg(long = "launcher-version")]
    launcher_version: Option<u32>,
    /// A text the manifest carries for the app: its name, "=", and its file
    #[arg(long = "attach", value_name = "NAME=FILE", value_parser = parse_attachment)]
    texts: Vec<(String, PathBuf)>,
    /// Where to write the manifest; stdout when not given
    #[arg(long)]
    out: Option<PathBuf>,
    /// One per built target: its triple, "=", and the archive to measure and hash
    #[arg(value_name = "TARGET=FILE", required = true, num_args = 1.., value_parser = parse_target_file)]
    targets: Vec<(String, PathBuf)>,
}

#[derive(Clone, Copy, ValueEnum)]
enum ChannelArg {
    Stable,
    Beta,
    Nightly,
}

impl From<ChannelArg> for Channel {
    fn from(channel: ChannelArg) -> Self {
        match channel {
            ChannelArg::Stable => Self::Stable,
            ChannelArg::Beta => Self::Beta,
            ChannelArg::Nightly => Self::Nightly,
        }
    }
}

fn parse_version(s: &str) -> Result<Version, String> {
    s.parse().map_err(|e: semver::Error| e.to_string())
}

fn parse_target_file(s: &str) -> Result<(String, PathBuf), String> {
    let (target, file) = s
        .split_once('=')
        .ok_or_else(|| format!("{s:?} is not TARGET=FILE"))?;
    if target.is_empty() {
        return Err(format!("{s:?} has an empty target"));
    }
    if file.is_empty() {
        return Err(format!("{s:?} has an empty file"));
    }
    Ok((target.to_owned(), PathBuf::from(file)))
}

/// Why `ve-release manifest` could not write a manifest.
#[derive(Debug)]
pub(crate) enum Error {
    /// A built package could not be read to measure and hash it.
    Read { path: PathBuf, source: io::Error },
    /// A built package's path has no file name to build its URL from.
    FileName { path: PathBuf },
    /// Two `TARGET=FILE` arguments named the same target.
    Duplicate { target: String },
    /// A text could not be attached.
    Attach(AttachFileError),
    /// A field of the manifest [`Manifest::to_json`] refuses.
    Invalid(Invalid),
    /// `--out` could not be written.
    Write { path: PathBuf, source: io::Error },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } | Self::Write { path, source } => {
                write!(f, "{}: {source}", path.display())
            }
            Self::FileName { path } => write!(f, "{} has no file name", path.display()),
            Self::Duplicate { target } => write!(f, "{target} is given more than once"),
            Self::Attach(e) => write!(f, "{e}"),
            Self::Invalid(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
            Self::Attach(e) => e.source(),
            Self::Invalid(e) => Some(e),
            Self::FileName { .. } | Self::Duplicate { .. } => None,
        }
    }
}

/// Builds the manifest `args` describes: every `TARGET=FILE` measured and hashed, no target given twice.
fn build(args: &ManifestArgs) -> Result<Manifest, Error> {
    let mut seen = BTreeSet::new();
    let mut targets: BTreeMap<String, Target> = BTreeMap::new();
    for (name, file) in &args.targets {
        if !seen.insert(name.clone()) {
            return Err(Error::Duplicate {
                target: name.clone(),
            });
        }
        let (size, sha256) = hash_file(file).map_err(|source| Error::Read {
            path: file.clone(),
            source,
        })?;
        let file_name = file
            .file_name()
            .ok_or_else(|| Error::FileName { path: file.clone() })?
            .to_string_lossy()
            .into_owned();
        let url = format!("{}/{file_name}", args.base_url);
        targets.insert(name.clone(), Target { url, size, sha256 });
    }
    let mut attached = Attached::default();
    attach(&mut attached, &args.texts).map_err(Error::Attach)?;
    Ok(Manifest {
        app: args.app.clone(),
        channel: args.channel.into(),
        serial: args.serial,
        version: args.version.clone(),
        commit: args.commit.clone(),
        published: args.published.clone(),
        notes_url: args.notes_url.clone(),
        launcher: args.launcher_version.map(|version| Launcher { version }),
        attached,
        targets,
    })
}

pub(crate) fn manifest(args: &ManifestArgs) -> Result<(), Error> {
    let manifest = build(args)?;
    let json = manifest.to_json().map_err(Error::Invalid)?;
    match &args.out {
        Some(path) => std::fs::write(path, format!("{json}\n")).map_err(|source| Error::Write {
            path: path.clone(),
            source,
        })?,
        None => println!("{json}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    use sha2::{Digest, Sha256};
    use ve_release::manifest::{Bytes, Sha256Digest};

    fn args(targets: Vec<(&str, &Path)>, commit: &str) -> ManifestArgs {
        ManifestArgs {
            app: "scopewright".to_owned(),
            channel: ChannelArg::Stable,
            version: Version::parse("0.28.0").expect("a version"),
            commit: commit.to_owned(),
            serial: 41,
            base_url: "https://example.org/dl".to_owned(),
            notes_url: None,
            published: None,
            launcher_version: Some(2),
            texts: Vec::new(),
            out: None,
            targets: targets
                .into_iter()
                .map(|(t, p)| (t.to_owned(), p.to_owned()))
                .collect(),
        }
    }

    fn fixture(dir: &tempfile::TempDir, name: &str, content: &[u8]) -> PathBuf {
        let path = dir.path().join(name);
        std::fs::write(&path, content).expect("a fixture file");
        path
    }

    fn digest_of(bytes: &[u8]) -> Sha256Digest {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Sha256Digest(hasher.finalize().into())
    }

    #[test]
    fn a_manifest_round_trips_through_parse() {
        let dir = tempfile::tempdir().expect("a scratch dir");
        let linux = fixture(&dir, "app-linux.tar.gz", b"a linux package's bytes");
        let windows = fixture(
            &dir,
            "app-windows.zip",
            b"a windows package's bytes, a little longer",
        );
        let a = args(
            vec![
                ("x86_64-unknown-linux-gnu", linux.as_path()),
                ("x86_64-pc-windows-msvc", windows.as_path()),
            ],
            "ef34aa0",
        );
        let json = build(&a)
            .expect("a manifest")
            .to_json()
            .expect("valid fields");
        let parsed = Manifest::parse(json.as_bytes()).expect("a readable manifest");
        for (name, file, content) in [
            (
                "x86_64-unknown-linux-gnu",
                &linux,
                &b"a linux package's bytes"[..],
            ),
            (
                "x86_64-pc-windows-msvc",
                &windows,
                &b"a windows package's bytes, a little longer"[..],
            ),
        ] {
            let target = parsed.targets.get(name).expect("the target");
            assert_eq!(target.size, Bytes(content.len() as u64));
            assert_eq!(target.sha256, digest_of(content));
            let file_name = file.file_name().expect("a file name").to_string_lossy();
            assert_eq!(target.url, format!("https://example.org/dl/{file_name}"));
        }
    }

    #[test]
    fn an_attached_file_is_in_the_manifest_word_for_word() {
        let dir = tempfile::tempdir().expect("a scratch dir");
        let linux = fixture(&dir, "app-linux.tar.gz", b"bytes");
        let list = fixture(&dir, "list", b"one\n\"two\"\n");
        let mut a = args(
            vec![("x86_64-unknown-linux-gnu", linux.as_path())],
            "ef34aa0",
        );
        a.texts = vec![("a-list".to_owned(), list)];
        let json = build(&a).expect("a manifest").to_json().expect("valid");
        let parsed = Manifest::parse(json.as_bytes()).expect("a readable manifest");
        assert_eq!(parsed.attached.get("a-list"), Some("one\n\"two\"\n"));
    }

    #[test]
    fn a_bad_commit_is_refused() {
        let dir = tempfile::tempdir().expect("a scratch dir");
        let linux = fixture(&dir, "app-linux.tar.gz", b"bytes");
        let a = args(
            vec![("x86_64-unknown-linux-gnu", linux.as_path())],
            "not-hex",
        );
        let manifest = build(&a).expect("a manifest builds regardless of the commit's shape");
        let err = manifest.to_json().expect_err("a bad commit is refused");
        assert!(matches!(err, Invalid::Commit));
    }

    #[test]
    fn a_duplicate_target_is_refused() {
        let dir = tempfile::tempdir().expect("a scratch dir");
        let linux = fixture(&dir, "app-linux.tar.gz", b"bytes");
        let a = args(
            vec![
                ("x86_64-unknown-linux-gnu", linux.as_path()),
                ("x86_64-unknown-linux-gnu", linux.as_path()),
            ],
            "ef34aa0",
        );
        let err = build(&a).expect_err("a duplicate target is refused");
        assert!(matches!(err, Error::Duplicate { target } if target == "x86_64-unknown-linux-gnu"));
    }
}
