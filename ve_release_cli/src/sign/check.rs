//! The checks of a draft's files before they are signed: names and sizes, checksum files, and the manifest against
//! the packages it names.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ve_release::manifest::{AttachError, Bytes, Channel, Manifest, Refused, Sha256Digest, Version};

use super::forge::{Asset, Release};
use crate::hash::hash_file;

/// The most assets a release may have.
pub(crate) const ASSETS_MAX: usize = 64;

/// The largest asset downloaded.
pub(crate) const ASSET_MAX: Bytes = Bytes(1 << 30);

/// The longest asset name.
const NAME_MAX: usize = 255;

/// The largest checksum file: one `sha256sum` line.
const CHECKSUM_FILE_MAX: u64 = 4096;

/// The suffix of a checksum file, written by `sha256sum`.
pub(crate) const CHECKSUM_SUFFIX: &str = ".sha256";

/// The suffix of a minisign signature.
pub(crate) const SIGNATURE_SUFFIX: &str = ".minisig";

/// Why a release's files are refused.
#[derive(Debug)]
pub(crate) enum CheckError {
    /// The release is marked a pre-release on the stable channel, or not on the beta channel.
    Prerelease { channel: Channel },
    /// More than [`ASSETS_MAX`] assets.
    TooManyAssets { count: usize },
    /// An asset name that is not a plain file name.
    Name { name: String },
    /// An asset larger than [`ASSET_MAX`], or a download of another size than listed.
    Size { name: String, size: Bytes },
    /// An asset the step needs is missing.
    Missing { name: String },
    /// A download is not the file the release lists: another SHA-256.
    Listed { name: String },
    /// A checksum file that is no `sha256sum` line for its own package, or does not match it.
    Checksum { name: String },
    /// The manifest is unreadable or refused.
    Manifest(Refused),
    /// The channel's texts do not fit into the manifest.
    Attached(AttachError),
    /// The manifest names another app, channel or version.
    Field { field: &'static str, found: String },
    /// A target's URL is not the release's own download URL of one of its assets.
    Url { target: String, url: String },
    /// A target's package differs from the manifest's size or SHA-256.
    Digest { target: String },
    /// A downloaded file could not be read.
    Read { path: PathBuf, source: io::Error },
}

/// Whether `name` is a plain file name: printable ASCII letters, digits, `.`, `-`, `_` and `+`, not starting with
/// `.`, so it is safe as a path and as a `gh release download -p` pattern.
pub(crate) fn plain_name(name: &str) -> bool {
    (1..=NAME_MAX).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
}

/// The release's shape: marked as its channel wants, within the limits, every name plain, `manifest` among them.
pub(crate) fn release(
    release: &Release,
    channel: Channel,
    manifest: &str,
) -> Result<(), CheckError> {
    if release.prerelease != (channel == Channel::Beta) {
        return Err(CheckError::Prerelease { channel });
    }
    if release.assets.len() > ASSETS_MAX {
        return Err(CheckError::TooManyAssets {
            count: release.assets.len(),
        });
    }
    for asset in &release.assets {
        if !plain_name(&asset.name) {
            return Err(CheckError::Name {
                name: asset.name.clone(),
            });
        }
        if asset.size > ASSET_MAX {
            return Err(CheckError::Size {
                name: asset.name.clone(),
                size: asset.size,
            });
        }
    }
    if !release.assets.iter().any(|a| a.name == manifest) {
        return Err(CheckError::Missing {
            name: manifest.to_owned(),
        });
    }
    Ok(())
}

/// The file of `asset` in `dir` is the one the host lists: its size, and its SHA-256 where the host gives one.
pub(crate) fn downloaded(dir: &Path, asset: &Asset) -> Result<(), CheckError> {
    let path = dir.join(&asset.name);
    let size = match fs::metadata(&path) {
        Ok(found) => Bytes(found.len()),
        Err(source) => return Err(CheckError::Read { path, source }),
    };
    let name = asset.name.clone();
    if size != asset.size {
        return Err(CheckError::Size { name, size });
    }
    if let Some(listed) = asset.digest
        && hash(&path)? != (asset.size, listed)
    {
        return Err(CheckError::Listed { name });
    }
    Ok(())
}

/// The checksum file `name` (`PACKAGE.sha256`, one `sha256sum` line) names `PACKAGE` and matches it.
pub(crate) fn checksum(dir: &Path, name: &str, names: &BTreeSet<&str>) -> Result<(), CheckError> {
    let refused = || CheckError::Checksum {
        name: name.to_owned(),
    };
    let package = name.strip_suffix(CHECKSUM_SUFFIX).ok_or_else(refused)?;
    if !names.contains(package) {
        return Err(CheckError::Missing {
            name: package.to_owned(),
        });
    }
    let path = dir.join(name);
    let mut text = String::new();
    fs::File::open(&path)
        .and_then(|f| f.take(CHECKSUM_FILE_MAX).read_to_string(&mut text))
        .map_err(|source| CheckError::Read { path, source })?;
    let mut words = text.split_whitespace();
    let digest: Sha256Digest = words
        .next()
        .ok_or_else(refused)?
        .parse()
        .map_err(|_| refused())?;
    let named = words.next().ok_or_else(refused)?;
    if named.trim_start_matches('*') != package || words.next().is_some() {
        return Err(refused());
    }
    let (_, actual) = hash(&dir.join(package))?;
    if actual != digest {
        return Err(refused());
    }
    Ok(())
}

/// The draft's manifest: readable, for `app`, `channel` and `version`, every target a package of the release at
/// its own download URL, with that package's size and SHA-256.
pub(crate) fn manifest(
    bytes: &[u8],
    expect: &Expected<'_>,
    dir: &Path,
    names: &BTreeSet<&str>,
) -> Result<Manifest, CheckError> {
    let manifest = Manifest::parse(bytes).map_err(CheckError::Manifest)?;
    if manifest.app != expect.app {
        return Err(field("app", &manifest.app));
    }
    if manifest.channel != expect.channel {
        return Err(field("channel", manifest.channel.name()));
    }
    if manifest.version != *expect.version {
        return Err(field("version", &manifest.version.to_string()));
    }
    for (target, entry) in &manifest.targets {
        let url_refused = || CheckError::Url {
            target: target.clone(),
            url: entry.url.clone(),
        };
        let name = entry
            .url
            .strip_prefix(expect.download_base)
            .and_then(|rest| rest.strip_prefix('/'))
            .ok_or_else(url_refused)?;
        if !plain_name(name) || !names.contains(name) {
            return Err(url_refused());
        }
        if hash(&dir.join(name))? != (entry.size, entry.sha256) {
            return Err(CheckError::Digest {
                target: target.clone(),
            });
        }
    }
    Ok(manifest)
}

/// What the draft's manifest must say.
pub(crate) struct Expected<'a> {
    pub(crate) app: &'a str,
    pub(crate) channel: Channel,
    pub(crate) version: &'a Version,
    /// `https://github.com/OWNER/REPO/releases/download/TAG`: every target's URL is this, `/` and an asset name.
    pub(crate) download_base: &'a str,
}

fn hash(path: &Path) -> Result<(Bytes, Sha256Digest), CheckError> {
    hash_file(path).map_err(|source| CheckError::Read {
        path: path.to_owned(),
        source,
    })
}

fn field(field: &'static str, found: &str) -> CheckError {
    CheckError::Field {
        field,
        found: found.to_owned(),
    }
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prerelease {
                channel: Channel::Beta,
            } => f.write_str("a beta release must be marked as a pre-release"),
            Self::Prerelease { .. } => f.write_str("a stable release must not be a pre-release"),
            Self::TooManyAssets { count } => {
                write!(f, "the release has {count} assets, more than {ASSETS_MAX}")
            }
            Self::Name { name } => write!(f, "the asset name {name:?} is not a plain file name"),
            Self::Size { name, size } => write!(f, "{name} has an unexpected size of {size}"),
            Self::Missing { name } => write!(f, "the release has no {name}"),
            Self::Listed { name } => write!(f, "{name} is not the file the release lists"),
            Self::Checksum { name } => write!(f, "{name} does not match its package"),
            Self::Manifest(e) => write!(f, "the manifest is refused: {e}"),
            Self::Attached(_) => f.write_str("a text for the app does not fit into the manifest"),
            Self::Field { field, found } => write!(f, "the manifest names the {field} {found}"),
            Self::Url { target, url } => {
                write!(f, "{target}'s URL {url} is no download of this release")
            }
            Self::Digest { target } => {
                write!(
                    f,
                    "{target}'s package differs from the manifest's size or SHA-256"
                )
            }
            Self::Read { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Manifest(e) => Some(e),
            Self::Attached(e) => Some(e),
            Self::Read { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_pass_and_paths_or_patterns_do_not() {
        for name in [
            "scopewright-x86_64-unknown-linux-gnu.tar.gz",
            "stable.json.minisig",
            "Scopewright-0.28.0+1-setup.exe",
        ] {
            assert!(plain_name(name), "{name}");
        }
        for name in [
            "", ".hidden", "a/b", "..", "a*", "a?", "[a]", "a b", "naïve",
        ] {
            assert!(!plain_name(name), "{name}");
        }
        assert!(!plain_name(&"a".repeat(NAME_MAX + 1)));
    }

    #[test]
    fn a_checksum_file_must_name_and_match_its_package() {
        let dir = tempfile::tempdir().expect("a scratch dir");
        fs::write(dir.path().join("p.tar.gz"), b"package").expect("a package");
        let digest = hash(&dir.path().join("p.tar.gz")).expect("a digest").1;
        let names = BTreeSet::from(["p.tar.gz", "p.tar.gz.sha256"]);
        let write = |text: String| {
            fs::write(dir.path().join("p.tar.gz.sha256"), text).expect("a checksum file");
        };
        write(format!("{digest}  p.tar.gz\n"));
        checksum(dir.path(), "p.tar.gz.sha256", &names).expect("a matching checksum");
        write(format!("{digest} *p.tar.gz\n"));
        checksum(dir.path(), "p.tar.gz.sha256", &names).expect("binary mode");
        write(format!("{digest}  other.tar.gz\n"));
        assert!(matches!(
            checksum(dir.path(), "p.tar.gz.sha256", &names),
            Err(CheckError::Checksum { .. })
        ));
        write(format!("{}  p.tar.gz\n", "00".repeat(32)));
        assert!(matches!(
            checksum(dir.path(), "p.tar.gz.sha256", &names),
            Err(CheckError::Checksum { .. })
        ));
    }
}
