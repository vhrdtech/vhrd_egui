//! `ve-release sign` (CHR-56): signs a release's manifest on the owner's PC and publishes the release.
//!
//! The release workflow leaves a draft with every package, its `.sha256`, a build attestation for each, and the
//! channel's manifest `CHANNEL.json`, not signed. `sign`:
//!
//! 1. opens the stock minisign secret key with its passphrase and checks it is the release or the backup key of
//!    the keys folder (`release.pub`, `backup.pub`, the files the app embeds);
//! 2. waits for the workflow run with `--wait`, then reads the draft of `vVERSION`;
//! 3. downloads every asset and verifies the build attestation of each (but the checksums) with `gh`: built by the
//!    release workflow from the tag, on a hosted runner;
//! 4. checks every `.sha256` against its package and the manifest against the packages: app, channel, version,
//!    each target's URL, size and SHA-256;
//! 5. raises the serial above the channel's published manifest, and refuses a version older than it;
//! 6. signs the manifest as `minisign -S` does and checks the signature as the app will;
//! 7. uploads the signature (and the manifest when its serial changed), publishes the draft, and puts both on the
//!    fixed `manifest` release the app reads.
//!
//! A run interrupted after the publish resumes at step 7. `--dry-run` stops before step 7.

mod check;
mod forge;
mod gh;
mod secret;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use minisign::SecretKey;
use ve_release::manifest::{Bytes, Channel, Expect, Manifest, Refused, Signer, Version, check};

pub(crate) use self::check::CheckError;
use self::forge::{Forge, ForgeError, Release};
use self::gh::Gh;
pub(crate) use self::secret::{PassphraseFrom, SecretError, TrustedKeys};

/// The release that holds every channel's current manifest and signature, where the app reads them.
pub(crate) const MANIFEST_RELEASE: &str = "manifest";

/// `ve-release sign`'s arguments.
#[derive(clap::Args)]
pub(crate) struct SignArgs {
    /// The app the manifest is for
    #[arg(long)]
    pub(crate) app: String,
    /// The GitHub repository, OWNER/NAME
    #[arg(long)]
    pub(crate) repo: String,
    /// The release's version; its tag is vVERSION, a -beta.N version goes to the beta channel
    #[arg(long, value_parser = parse_version)]
    pub(crate) version: Version,
    /// The folder with release.pub and backup.pub, the public keys the app embeds
    #[arg(long)]
    pub(crate) keys: PathBuf,
    /// The minisign secret key file (minisign -G), encrypted with a passphrase; `-` reads it from stdin, such as a
    /// pipe from `keepassxc-cli attachment-export --stdout`, before the passphrase is asked for
    #[arg(long = "secret-key")]
    pub(crate) secret_key: PathBuf,
    /// Read the passphrase from the first line of stdin instead of the terminal
    #[arg(long = "passphrase-stdin")]
    pub(crate) passphrase_stdin: bool,
    /// The release workflow's file in .github/workflows, which made the attestations
    #[arg(long, default_value = "release.yml")]
    pub(crate) workflow: String,
    /// Wait for the workflow run that builds the draft before signing
    #[arg(long)]
    pub(crate) wait: bool,
    /// Check and sign, but upload and publish nothing
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
    /// The gh command
    #[arg(long, default_value = "gh")]
    pub(crate) gh: PathBuf,
}

fn parse_version(s: &str) -> Result<Version, String> {
    s.parse().map_err(|e: semver::Error| e.to_string())
}

/// A step done, for the person watching.
#[derive(Debug)]
pub(crate) enum Step {
    /// The secret key opened as one of the trusted keys.
    Opened(Signer),
    /// Waiting for the workflow run of the tag.
    Waiting(String),
    /// An asset is downloaded.
    Downloaded(String),
    /// An asset's build attestation is verified.
    Attested(String),
    /// Every checksum and the manifest match the packages.
    Checked,
    /// The serial the manifest is signed with, and the published one it follows.
    Serial { serial: u64, published: Option<u64> },
    /// The manifest is signed and its signature checked as the app checks it.
    Signed(String),
    /// A dry run stops before uploading.
    DryRun,
    /// The release is published.
    Published(String),
    /// The channel's manifest and signature are on the manifest release.
    Moved(Channel),
}

/// Why `ve-release sign` stopped. Nothing was published unless the error says so.
#[derive(Debug)]
pub(crate) enum SignError {
    /// The version is a pre-release other than `-beta.N`.
    Version(Version),
    /// The keys or the passphrase.
    Secret(SecretError),
    /// A step on the release host.
    Forge(ForgeError),
    /// The tag has no release.
    NoRelease(String),
    /// The release's files.
    Check(CheckError),
    /// A published release has no signed manifest to resume with.
    Unsigned(String),
    /// A signed manifest is refused: the published one of the channel, or the one just signed.
    Refused { what: &'static str, source: Refused },
    /// The channel's published manifest is of a newer version.
    Older { published: Version },
    /// The published serial is the largest there is.
    Serial,
    /// A published release's manifest is older than the channel's published one, which it would roll back.
    Behind { serial: u64, published: u64 },
    /// minisign could not sign.
    Sign(minisign::PError),
    /// A file of the work folder.
    Io { path: PathBuf, source: io::Error },
}

/// The channel of `version`: beta for `X.Y.Z-beta.N`, stable without a pre-release part.
pub(crate) fn channel_of(version: &Version) -> Result<Channel, SignError> {
    if version.pre.is_empty() {
        return Ok(Channel::Stable);
    }
    let beta = version
        .pre
        .as_str()
        .strip_prefix("beta.")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if beta {
        Ok(Channel::Beta)
    } else {
        Err(SignError::Version(version.clone()))
    }
}

/// `ve-release sign`: opens the key, then signs and publishes the release through `gh`.
pub(crate) fn sign(args: &SignArgs, report: &mut dyn FnMut(Step)) -> Result<(), SignError> {
    let keys = TrustedKeys::read(&args.keys).map_err(SignError::Secret)?;
    let from = if args.passphrase_stdin {
        PassphraseFrom::Stdin
    } else {
        PassphraseFrom::Terminal
    };
    if args.passphrase_stdin && args.secret_key.as_os_str() == secret::STDIN {
        return Err(SignError::Secret(secret::SecretError::BothStdin));
    }
    let text = secret::read_secret_key(&args.secret_key).map_err(SignError::Secret)?;
    let passphrase = secret::passphrase(from, &args.secret_key).map_err(SignError::Secret)?;
    let secret = secret::open(&text, &passphrase).map_err(SignError::Secret)?;
    drop(text);
    drop(passphrase);
    let signer = keys.signer_of(&secret).map_err(SignError::Secret)?;
    report(Step::Opened(signer));
    let work = tempfile::tempdir().map_err(|source| SignError::Io {
        path: std::env::temp_dir(),
        source,
    })?;
    let mut gh = Gh::new(args.gh.clone(), args.repo.clone(), args.workflow.clone());
    let job = Job {
        app: &args.app,
        repo: &args.repo,
        version: &args.version,
        keys: &keys,
        secret: &secret,
        work: work.path(),
        wait: args.wait,
        dry_run: args.dry_run,
    };
    run(&mut gh, &job, report)
}

/// One signing run.
pub(crate) struct Job<'a> {
    pub(crate) app: &'a str,
    pub(crate) repo: &'a str,
    pub(crate) version: &'a Version,
    pub(crate) keys: &'a TrustedKeys,
    pub(crate) secret: &'a SecretKey,
    /// An empty folder for the downloads and the signature; nothing secret is written there.
    pub(crate) work: &'a Path,
    pub(crate) wait: bool,
    pub(crate) dry_run: bool,
}

/// The channel's manifest and signature, ready to publish.
struct Signed {
    manifest: PathBuf,
    signature: PathBuf,
}

/// Signs and publishes the release of `job` on `forge`.
pub(crate) fn run(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    report: &mut dyn FnMut(Step),
) -> Result<(), SignError> {
    let tag = format!("v{}", job.version);
    let channel = channel_of(job.version)?;
    let json_name = format!("{}.json", channel.name());
    if job.wait {
        report(Step::Waiting(tag.clone()));
        forge.wait_for_build(&tag).map_err(SignError::Forge)?;
    }
    let release = forge
        .release(&tag)
        .map_err(SignError::Forge)?
        .ok_or_else(|| SignError::NoRelease(tag.clone()))?;
    check::release(&release, channel, &json_name).map_err(SignError::Check)?;
    let published = published(forge, job, channel)?;
    let signed = if release.draft {
        let signed = sign_draft(forge, job, &tag, &release, published.as_ref(), report)?;
        if job.dry_run {
            report(Step::DryRun);
            return Ok(());
        }
        forge
            .publish(&tag, channel == Channel::Stable)
            .map_err(SignError::Forge)?;
        report(Step::Published(tag));
        signed
    } else {
        resume(forge, job, &tag, &release, published.as_ref())?
    };
    if job.dry_run {
        report(Step::DryRun);
        return Ok(());
    }
    if forge
        .release(MANIFEST_RELEASE)
        .map_err(SignError::Forge)?
        .is_none()
    {
        forge
            .create(
                MANIFEST_RELEASE,
                "Release manifests",
                "The signed manifest of each release channel, read by the app's updater.",
            )
            .map_err(SignError::Forge)?;
    }
    forge
        .upload(MANIFEST_RELEASE, &[&signed.manifest, &signed.signature])
        .map_err(SignError::Forge)?;
    report(Step::Moved(channel));
    Ok(())
}

/// Downloads and checks the draft, signs its manifest and uploads the signature to the draft.
fn sign_draft(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    tag: &str,
    release: &Release,
    published: Option<&Manifest>,
    report: &mut dyn FnMut(Step),
) -> Result<Signed, SignError> {
    let channel = channel_of(job.version)?;
    let json_name = format!("{}.json", channel.name());
    let sig_name = format!("{json_name}{}", check::SIGNATURE_SUFFIX);
    let assets: Vec<_> = release
        .assets
        .iter()
        .filter(|a| a.name != sig_name)
        .collect();
    let names: BTreeSet<&str> = assets.iter().map(|a| a.name.as_str()).collect();
    let dir = job.work.join(tag);
    fs::create_dir_all(&dir).map_err(|source| SignError::Io {
        path: dir.clone(),
        source,
    })?;
    for asset in &assets {
        forge
            .download(tag, &asset.name, &dir)
            .map_err(SignError::Forge)?;
        check::downloaded(&dir, &asset.name, asset.size).map_err(SignError::Check)?;
        report(Step::Downloaded(asset.name.clone()));
    }
    for asset in &assets {
        if asset.name.ends_with(check::CHECKSUM_SUFFIX) {
            check::checksum(&dir, &asset.name, &names).map_err(SignError::Check)?;
        } else {
            forge
                .verify_attestation(&dir.join(&asset.name), tag)
                .map_err(SignError::Forge)?;
            report(Step::Attested(asset.name.clone()));
        }
    }
    let json_path = dir.join(&json_name);
    let draft_bytes = read(&json_path)?;
    let download_base = format!("https://github.com/{}/releases/download/{tag}", job.repo);
    let expected = check::Expected {
        app: job.app,
        channel,
        version: job.version,
        download_base: &download_base,
    };
    let mut manifest =
        check::manifest(&draft_bytes, &expected, &dir, &names).map_err(SignError::Check)?;
    report(Step::Checked);
    let serial = serial_after(manifest.serial, published, job.version)?;
    report(Step::Serial {
        serial,
        published: published.map(|p| p.serial),
    });
    let bytes = if serial == manifest.serial {
        draft_bytes
    } else {
        manifest.serial = serial;
        let json = manifest
            .to_json()
            .map_err(|e| SignError::Check(CheckError::Manifest(Refused::Invalid(e))))?;
        let bytes = format!("{json}\n").into_bytes();
        write(&json_path, &bytes)?;
        bytes
    };
    let signature = signature(job, &json_name, &bytes)?;
    self_check(
        job,
        channel,
        &bytes,
        &signature,
        published.map(|p| p.serial),
    )?;
    let sig_path = dir.join(&sig_name);
    write(&sig_path, &signature)?;
    report(Step::Signed(sig_name));
    let signed = Signed {
        manifest: json_path,
        signature: sig_path,
    };
    if !job.dry_run {
        forge
            .upload(tag, &[&signed.manifest, &signed.signature])
            .map_err(SignError::Forge)?;
    }
    Ok(signed)
}

/// The serial to sign with: the draft's, raised above the published one. A published newer version is refused.
fn serial_after(
    draft: u64,
    published: Option<&Manifest>,
    version: &Version,
) -> Result<u64, SignError> {
    let Some(published) = published else {
        return Ok(draft);
    };
    if published.version.cmp_precedence(version).is_gt() {
        return Err(SignError::Older {
            published: published.version.clone(),
        });
    }
    let above = published.serial.checked_add(1).ok_or(SignError::Serial)?;
    Ok(draft.max(above))
}

/// The channel's manifest now on the manifest release, checked against the trusted keys; `None` before the first.
fn published(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    channel: Channel,
) -> Result<Option<Manifest>, SignError> {
    let Some(release) = forge.release(MANIFEST_RELEASE).map_err(SignError::Forge)? else {
        return Ok(None);
    };
    let json_name = format!("{}.json", channel.name());
    if !release.assets.iter().any(|a| a.name == json_name) {
        return Ok(None);
    }
    let dir = job.work.join(MANIFEST_RELEASE);
    signed_manifest(forge, job, MANIFEST_RELEASE, &dir, channel).map(|(m, _)| Some(m))
}

/// A release that is published already: its signed manifest, to put on the manifest release unless a later one
/// is there.
fn resume(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    tag: &str,
    release: &Release,
    published: Option<&Manifest>,
) -> Result<Signed, SignError> {
    let channel = channel_of(job.version)?;
    let json_name = format!("{}.json", channel.name());
    let sig_name = format!("{json_name}{}", check::SIGNATURE_SUFFIX);
    if !release.assets.iter().any(|a| a.name == sig_name) {
        return Err(SignError::Unsigned(tag.to_owned()));
    }
    let dir = job.work.join(tag);
    let (manifest, signed) = signed_manifest(forge, job, tag, &dir, channel)?;
    if manifest.version != *job.version {
        return Err(SignError::Check(CheckError::Field {
            field: "version",
            found: manifest.version.to_string(),
        }));
    }
    if let Some(published) = published.filter(|p| p.serial > manifest.serial) {
        return Err(SignError::Behind {
            serial: manifest.serial,
            published: published.serial,
        });
    }
    Ok(signed)
}

/// Downloads `CHANNEL.json` and its signature from `tag` into `dir` and checks them as the app does.
fn signed_manifest(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    tag: &str,
    dir: &Path,
    channel: Channel,
) -> Result<(Manifest, Signed), SignError> {
    let json_name = format!("{}.json", channel.name());
    let sig_name = format!("{json_name}{}", check::SIGNATURE_SUFFIX);
    fs::create_dir_all(dir).map_err(|source| SignError::Io {
        path: dir.to_owned(),
        source,
    })?;
    forge
        .download(tag, &json_name, dir)
        .map_err(SignError::Forge)?;
    forge
        .download(tag, &sig_name, dir)
        .map_err(SignError::Forge)?;
    let signed = Signed {
        manifest: dir.join(&json_name),
        signature: dir.join(&sig_name),
    };
    let bytes = read(&signed.manifest)?;
    let signature = read(&signed.signature)?;
    let refused = |source| SignError::Refused {
        what: "the published manifest",
        source,
    };
    let unsigned = Manifest::parse(&bytes).map_err(refused)?;
    let target = unsigned
        .targets
        .keys()
        .next()
        .map(String::as_str)
        .unwrap_or_default();
    let verified = check(
        &bytes,
        &signature,
        &job.keys.keys,
        &expect(job.app, channel, None, target),
    )
    .map_err(refused)?;
    Ok((verified.manifest().clone(), signed))
}

/// What the app expects of a manifest, with no limit on the payload: the signing step checks every target.
fn expect<'a>(
    app: &'a str,
    channel: Channel,
    serial_seen: Option<u64>,
    target: &'a str,
) -> Expect<'a> {
    Expect {
        app,
        channel,
        serial_seen,
        target,
        download_max: Bytes(u64::MAX),
    }
}

/// The `.minisig` text of `bytes`, as `minisign -S` writes it: pre-hashed, the time and file in its trusted comment.
fn signature(job: &Job<'_>, file: &str, bytes: &[u8]) -> Result<Vec<u8>, SignError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let trusted = format!("timestamp:{now}\tfile:{file}\thashed");
    // with its public key, minisign checks the signature it made
    let public = minisign::PublicKey::from_secret_key(job.secret).map_err(SignError::Sign)?;
    let signed = minisign::sign(Some(&public), job.secret, bytes, Some(&trusted), None)
        .map_err(SignError::Sign)?;
    Ok(signed.into_string().into_bytes())
}

/// The signature checked as the app will check it, for every target of the manifest.
fn self_check(
    job: &Job<'_>,
    channel: Channel,
    bytes: &[u8],
    signature: &[u8],
    serial_seen: Option<u64>,
) -> Result<(), SignError> {
    let refused = |source| SignError::Refused {
        what: "the manifest just signed",
        source,
    };
    let manifest = Manifest::parse(bytes).map_err(refused)?;
    for target in manifest.targets.keys() {
        check(
            bytes,
            signature,
            &job.keys.keys,
            &expect(job.app, channel, serial_seen, target),
        )
        .map_err(refused)?;
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, SignError> {
    fs::read(path).map_err(|source| SignError::Io {
        path: path.to_owned(),
        source,
    })
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), SignError> {
    fs::write(path, bytes).map_err(|source| SignError::Io {
        path: path.to_owned(),
        source,
    })
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opened(signer) => write!(f, "opened the secret key: {signer}"),
            Self::Waiting(tag) => write!(f, "waiting for the workflow run of {tag}"),
            Self::Downloaded(name) => write!(f, "downloaded {name}"),
            Self::Attested(name) => write!(f, "attestation verified: {name}"),
            Self::Checked => f.write_str("checksums and manifest match the packages"),
            Self::Serial {
                serial,
                published: Some(p),
            } => {
                write!(f, "serial {serial}, after the published {p}")
            }
            Self::Serial {
                serial,
                published: None,
            } => {
                write!(f, "serial {serial}, the channel's first manifest")
            }
            Self::Signed(name) => write!(f, "signed and checked: {name}"),
            Self::DryRun => f.write_str("dry run: nothing uploaded or published"),
            Self::Published(tag) => write!(f, "published {tag}"),
            Self::Moved(channel) => {
                write!(
                    f,
                    "{}.json and its signature are on the {MANIFEST_RELEASE} release",
                    channel.name()
                )
            }
        }
    }
}

impl fmt::Display for SignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(v) => write!(f, "{v} is neither a stable nor a -beta.N version"),
            Self::Secret(e) => write!(f, "{e}"),
            Self::Forge(e) => write!(f, "{e}"),
            Self::NoRelease(tag) => write!(f, "{tag} has no release"),
            Self::Check(e) => write!(f, "{e}"),
            Self::Unsigned(tag) => write!(f, "{tag} is published but has no signed manifest"),
            Self::Refused { what, source } => write!(f, "{what} is refused: {source}"),
            Self::Older { published } => {
                write!(
                    f,
                    "the channel's published manifest is of the newer version {published}"
                )
            }
            Self::Serial => f.write_str("the published serial is the largest there is"),
            Self::Behind { serial, published } => write!(
                f,
                "the release's manifest has serial {serial}, behind the channel's published {published}"
            ),
            Self::Sign(e) => write!(f, "minisign could not sign: {e}"),
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for SignError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Secret(e) => Some(e),
            Self::Forge(e) => Some(e),
            Self::Check(e) => Some(e),
            Self::Refused { source, .. } => Some(source),
            Self::Sign(e) => Some(e),
            Self::Io { source, .. } => Some(source),
            Self::Version(_)
            | Self::NoRelease(_)
            | Self::Unsigned(_)
            | Self::Older { .. }
            | Self::Serial
            | Self::Behind { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).expect("a version")
    }

    #[test]
    fn the_version_picks_the_channel() {
        assert_eq!(channel_of(&v("0.28.0")).expect("stable"), Channel::Stable);
        assert_eq!(
            channel_of(&v("0.28.0-beta.3")).expect("beta"),
            Channel::Beta
        );
        for other in [
            "0.28.0-rc.1",
            "0.28.0-beta",
            "0.28.0-beta.x",
            "0.28.0-beta.1.2",
        ] {
            assert!(
                matches!(channel_of(&v(other)), Err(SignError::Version(_))),
                "{other}"
            );
        }
    }

    #[test]
    fn the_serial_rises_above_the_published_one() {
        let mut published = Manifest {
            app: "app".to_owned(),
            channel: Channel::Stable,
            serial: 41,
            version: v("0.27.0"),
            commit: "ef34aa0".to_owned(),
            published: None,
            notes_url: None,
            launcher: None,
            targets: std::collections::BTreeMap::new(),
        };
        let version = v("0.28.0");
        assert_eq!(serial_after(7, None, &version).expect("no published"), 7);
        assert_eq!(
            serial_after(7, Some(&published), &version).expect("raised"),
            42
        );
        assert_eq!(
            serial_after(90, Some(&published), &version).expect("kept"),
            90
        );
        published.version = v("0.28.0");
        assert_eq!(
            serial_after(7, Some(&published), &version).expect("the same version again"),
            42
        );
        published.version = v("0.29.0");
        assert!(matches!(
            serial_after(7, Some(&published), &version),
            Err(SignError::Older { .. })
        ));
        published.version = v("0.27.0");
        published.serial = u64::MAX;
        assert!(matches!(
            serial_after(7, Some(&published), &version),
            Err(SignError::Serial)
        ));
    }
}
