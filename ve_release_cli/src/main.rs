//! `ve-release`: the owner's release-signing CLI (CHR-52). `ve-release manifest` writes a release's unsigned
//! manifest from its built packages, each named `TARGET=FILE`: a build's size and SHA-256, streamed rather than
//! read whole, and its download URL, the base URL and the file's own name. `ve-release sign` joins later.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use sha2::{Digest, Sha256};
use ve_release::manifest::{
    Bytes, Channel, Invalid, Launcher, Manifest, Sha256Digest, Target, Version,
};

/// `--version`: `0.69.0 (a1b2c3d-dirty, commit 6 Dec 2026 18:20 UTC)`, stamped by `build.rs`.
const VERSION_TEXT: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("GIT_SHA"),
    ", commit ",
    env!("BUILD_TIME"),
    ")"
);

/// A file is read in chunks this large, so measuring and hashing a build never holds it whole in memory.
const CHUNK_BYTES: usize = 64 << 10;

#[derive(Parser)]
#[command(
    name = "ve-release",
    version = VERSION_TEXT,
    about = "Writes and signs a native app's release manifest",
    after_help = "Completion: source <(COMPLETE=bash ve-release)"
)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write a release's unsigned manifest from its built packages
    #[command(
        after_help = "Example:\n  ve-release manifest --app scopewright --channel stable --version 0.28.0 \\\n    \
                      --commit ef34aa0 --serial 41 --base-url https://example.org/dl --out stable.json \\\n    \
                      x86_64-unknown-linux-gnu=scopewright-0.28.0-x86_64.tar.gz"
    )]
    Manifest(ManifestArgs),
}

#[derive(clap::Args)]
struct ManifestArgs {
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
    /// Raised by one with every manifest signed for the channel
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
}

impl From<ChannelArg> for Channel {
    fn from(channel: ChannelArg) -> Self {
        match channel {
            ChannelArg::Stable => Self::Stable,
            ChannelArg::Beta => Self::Beta,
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
enum Error {
    /// A built package could not be read to measure and hash it.
    Read { path: PathBuf, source: io::Error },
    /// A built package's path has no file name to build its URL from.
    FileName { path: PathBuf },
    /// Two `TARGET=FILE` arguments named the same target.
    Duplicate { target: String },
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
            Self::Invalid(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
            Self::Invalid(e) => Some(e),
            Self::FileName { .. } | Self::Duplicate { .. } => None,
        }
    }
}

/// The size and SHA-256 of a file, read in fixed chunks so it is never held whole in memory.
fn hash_file(path: &Path) -> Result<(Bytes, Sha256Digest), Error> {
    let mut reader = BufReader::new(File::open(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })?);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; CHUNK_BYTES];
    let mut size: u64 = 0;
    loop {
        let n = reader.read(&mut buf).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size = size.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
    }
    Ok((Bytes(size), Sha256Digest(hasher.finalize().into())))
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
        let (size, sha256) = hash_file(file)?;
        let file_name = file
            .file_name()
            .ok_or_else(|| Error::FileName { path: file.clone() })?
            .to_string_lossy()
            .into_owned();
        let url = format!("{}/{file_name}", args.base_url);
        targets.insert(name.clone(), Target { url, size, sha256 });
    }
    Ok(Manifest {
        app: args.app.clone(),
        channel: args.channel.into(),
        serial: args.serial,
        version: args.version.clone(),
        commit: args.commit.clone(),
        published: args.published.clone(),
        notes_url: args.notes_url.clone(),
        launcher: args.launcher_version.map(|version| Launcher { version }),
        targets,
    })
}

fn manifest(args: &ManifestArgs) -> Result<(), Error> {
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

fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    let result = match &args.command {
        Command::Manifest(a) => manifest(a),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
