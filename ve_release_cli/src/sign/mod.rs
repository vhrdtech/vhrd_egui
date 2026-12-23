//! `ve-release sign` (CHR-56): signs a release's manifest on the owner's PC and publishes the release.
//!
//! The release workflow leaves a draft with every package, its `.sha256`, a build attestation for each, and the
//! channel's manifest `CHANNEL.json`, not signed. `sign`:
//!
//! 1. finds the keys folder (`release.pub`, `backup.pub`, the files the app embeds), the secret key's file, or the
//!    KeePassXC database and `keepassxc-cli`, and the terminal where a person must answer; a key whose passphrase
//!    comes from stdin opens here;
//! 2. waits for the workflow run with `--wait`, then reads the draft of `vVERSION`;
//! 3. downloads every asset and verifies the build attestation of each (but the checksums) with `gh`: built by the
//!    release workflow from the tag, on a hosted runner;
//! 4. checks every `.sha256` against its package and the manifest against the packages: app, channel, version,
//!    each target's URL, size and SHA-256;
//! 5. raises the serial above the channel's published manifest, and refuses a version older than it;
//! 6. shows the person what is signed with its hash and opens the key with the passwords they type: it must be the
//!    release or the backup key;
//! 7. signs the manifest as `minisign -S` does and checks the signature as the app will;
//! 8. asks whether to publish. A no ends the run with nothing uploaded;
//! 9. uploads the signature (and the manifest when its serial changed), publishes the draft, and puts both on the
//!    fixed `manifest` release the app reads.
//!
//! A run interrupted after the publish resumes with the `manifest` release, without the key. A release that is done
//! is said to be so, and nothing is asked or uploaded. `--dry-run` stops
//! before step 8, `--yes` answers it.

mod args;
mod check;
mod forge;
mod gh;
mod person;
mod secret;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use minisign::SecretKey;
use vc_prompt::{Person, PromptError, Terminal};
use vc_steps::Step;
use ve_release::manifest::{
    Bytes, Channel, Expect, Manifest, Refused, Sha256Digest, Version, check,
};

pub(crate) use self::args::SignArgs;
use self::check::CheckError;
use self::forge::{Asset, Forge, ForgeError, Release};
use self::gh::Gh;
use self::person::{Facts, Nobody};
use self::secret::{Key, SecretError, TrustedKeys};
use crate::hash::hash_reader;

/// The release that holds every channel's current manifest and signature, where the app reads them.
const MANIFEST_RELEASE: &str = "manifest";

/// How a run ended well.
#[derive(Debug)]
pub(crate) enum Ended {
    /// The release is published and its channel moved.
    Published,
    /// Everything was done before: the release is signed and published, and its channel is at it. Nothing changed.
    Already(String),
    /// A dry run stopped before the upload.
    DryRun,
    /// The person said no: this is as it was.
    Declined(String),
}

/// Why `ve-release sign` stopped.
#[derive(Debug)]
pub(crate) enum SignError {
    /// The version is a pre-release other than `-beta.N`.
    Version(Version),
    /// The keys or the passphrase.
    Secret(SecretError),
    /// The person could not be asked.
    Person(PromptError),
    /// A step on the release host.
    Forge(ForgeError),
    /// The tag has no release, or one that cannot be signed.
    Release { tag: String, why: &'static str },
    /// The release's files.
    Check(CheckError),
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

/// `ve-release sign`: finds what the run needs, then checks, signs and publishes the release through `gh`.
pub(crate) fn sign(args: &SignArgs) -> Result<Ended, SignError> {
    let channel = channel_of(&args.version)?;
    let keys = TrustedKeys::read(&args.keys).map_err(SignError::Secret)?;
    let key = Key::find(&args.key, &keys).map_err(SignError::Secret)?;
    let end = match (args.end.dry_run, args.end.yes) {
        (true, _) => End::DryRun,
        (false, true) => End::Publish,
        (false, false) => End::Ask,
    };
    let asks = end == End::Ask || !matches!(key, Key::Opened(_));
    let (mut terminal, mut nobody);
    let person: &mut dyn Person = if asks {
        terminal = Terminal::new().map_err(SignError::Person)?;
        &mut terminal
    } else {
        nobody = Nobody;
        &mut nobody
    };
    let work = tempfile::tempdir().map_err(|source| SignError::Io {
        path: std::env::temp_dir(),
        source,
    })?;
    let mut gh = Gh::new(args.gh.clone(), args.repo.clone(), args.workflow.clone());
    let job = Job {
        app: &args.app,
        repo: &args.repo,
        version: &args.version,
        tag: format!("v{}", args.version),
        channel,
        json_name: format!("{}.json", channel.name()),
        keys: &keys,
        work: work.path(),
        end,
    };
    if args.wait {
        let step = Step::start(format!("Waiting for the workflow run of {}", job.tag));
        gh.wait_for_build(&job.tag).map_err(SignError::Forge)?;
        step.done(&format!("The workflow run of {} is done", job.tag));
    }
    run(&mut gh, &job, key, person)
}

/// What follows the signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Ask whether to publish.
    Ask,
    /// Publish without asking.
    Publish,
    /// Upload nothing.
    DryRun,
}

/// One signing run.
struct Job<'a> {
    app: &'a str,
    repo: &'a str,
    version: &'a Version,
    tag: String,
    channel: Channel,
    /// `CHANNEL.json`.
    json_name: String,
    keys: &'a TrustedKeys,
    /// An empty folder for the downloads and the signature; nothing secret is written there.
    work: &'a Path,
    end: End,
}

/// The channel's manifest and signature, ready to publish.
struct Signed {
    manifest: PathBuf,
    signature: PathBuf,
}

/// The draft's manifest, checked, with the serial it is signed with.
struct Draft {
    dir: PathBuf,
    bytes: Vec<u8>,
    serial: u64,
    /// The serial of the channel's published manifest.
    published: Option<u64>,
}

impl Job<'_> {
    fn sig_name(&self) -> String {
        format!("{}{}", self.json_name, check::SIGNATURE_SUFFIX)
    }

    fn facts(&self, serial: u64, sha256: Sha256Digest) -> Facts<'_> {
        Facts {
            app: self.app,
            tag: &self.tag,
            repo: self.repo,
            channel: self.channel.name(),
            file: &self.json_name,
            serial,
            sha256,
        }
    }
}

/// Signs and publishes the release of `job` on `forge`.
fn run(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    key: Key,
    person: &mut dyn Person,
) -> Result<Ended, SignError> {
    let tag = &job.tag;
    let step = Step::start(format!("Reading the release {tag}"));
    let release = forge
        .release(tag)
        .map_err(SignError::Forge)?
        .ok_or_else(|| SignError::Release {
            tag: tag.clone(),
            why: "has no release",
        })?;
    check::release(&release, job.channel, &job.json_name).map_err(SignError::Check)?;
    let published = published(forge, job)?;
    let state = if release.draft { "draft" } else { "published" };
    step.done(&format!(
        "Read the release {tag}: {state}, {} files",
        release.assets.len()
    ));
    if release.draft {
        let draft = check_draft(forge, job, &release, published.as_ref())?;
        sign_draft(forge, job, &draft, key, person)
    } else {
        // the key is not needed: the release is signed
        drop(key);
        resume(forge, job, &release, published.as_ref(), person)
    }
}

/// Downloads the draft, checks it and gives its manifest the serial to sign with.
fn check_draft(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    release: &Release,
    published: Option<&Manifest>,
) -> Result<Draft, SignError> {
    let sig_name = job.sig_name();
    let assets: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|a| a.name != sig_name)
        .collect();
    let dir = job.work.join(&job.tag);
    make_dir(&dir)?;
    download(forge, job, &assets, &dir)?;
    attest(forge, job, &assets, &dir)?;

    let step = Step::start("Checking the checksums and the manifest");
    let names: BTreeSet<&str> = assets.iter().map(|a| a.name.as_str()).collect();
    for name in names.iter().filter(|n| n.ends_with(check::CHECKSUM_SUFFIX)) {
        check::checksum(&dir, name, &names).map_err(SignError::Check)?;
    }
    let json_path = dir.join(&job.json_name);
    let draft_bytes = read(&json_path)?;
    let download_base = format!(
        "https://github.com/{}/releases/download/{}",
        job.repo, job.tag
    );
    let expected = check::Expected {
        app: job.app,
        channel: job.channel,
        version: job.version,
        download_base: &download_base,
    };
    let mut manifest =
        check::manifest(&draft_bytes, &expected, &dir, &names).map_err(SignError::Check)?;
    let serial = serial_after(manifest.serial, published, job.version)?;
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
    let published = published.map(|p| p.serial);
    let after = match published {
        Some(p) => format!("after the published {p}"),
        None => "the channel's first manifest".to_owned(),
    };
    step.done(&format!(
        "Checksums and manifest match the packages; serial {serial}, {after}"
    ));
    Ok(Draft {
        dir,
        bytes,
        serial,
        published,
    })
}

/// Downloads `assets` into `dir`, each as large as the host listed it.
fn download(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    assets: &[&Asset],
    dir: &Path,
) -> Result<(), SignError> {
    for (n, asset) in (1..).zip(assets) {
        let what = format!(
            "{} ({n} of {}, {})",
            asset.name,
            assets.len(),
            size_text(asset.size)
        );
        let step = Step::start(format!("Downloading {what}"));
        forge
            .download(&job.tag, &asset.name, dir)
            .map_err(SignError::Forge)?;
        check::downloaded(dir, &asset.name, asset.size).map_err(SignError::Check)?;
        step.done(&format!("Downloaded {what}"));
    }
    Ok(())
}

/// Verifies the build attestation of each of `assets` in `dir`, but the checksums, which have none.
fn attest(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    assets: &[&Asset],
    dir: &Path,
) -> Result<(), SignError> {
    let attested = |a: &&&Asset| !a.name.ends_with(check::CHECKSUM_SUFFIX);
    for asset in assets.iter().filter(attested) {
        let step = Step::start(format!("Verifying the attestation of {}", asset.name));
        forge
            .verify_attestation(&dir.join(&asset.name), &job.tag)
            .map_err(SignError::Forge)?;
        step.done(&format!("Verified the attestation of {}", asset.name));
    }
    Ok(())
}

/// Opens the key, signs the draft's manifest and, after a yes, publishes the release.
fn sign_draft(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    draft: &Draft,
    key: Key,
    person: &mut dyn Person,
) -> Result<Ended, SignError> {
    let tag = &job.tag;
    let facts = job.facts(draft.serial, sha256(&draft.bytes, &job.json_name)?);
    let opened = person::open_key(key, job.keys, &facts, person).map_err(SignError::Secret)?;
    let signer = opened.signer;
    let sig_name = job.sig_name();
    let step = Step::start(format!("Signing {}", job.json_name));
    let signature = signature(&opened.secret, &job.json_name, &draft.bytes)?;
    // wiped before the question, which may stay open for long
    drop(opened);
    self_check(job, &draft.bytes, &signature, draft.published)?;
    let signed = Signed {
        manifest: draft.dir.join(&job.json_name),
        signature: draft.dir.join(&sig_name),
    };
    write(&signed.signature, &signature)?;
    step.done(&format!(
        "Signed with {signer} and checked as the app does: {sig_name}"
    ));

    let publish = match job.end {
        End::DryRun => return Ok(Ended::DryRun),
        End::Publish => true,
        End::Ask => person::publish(&facts, signer, person).map_err(SignError::Person)?,
    };
    if !publish {
        return Ok(Ended::Declined(format!(
            "Not published. The draft {tag} is as it was."
        )));
    }
    let step = Step::start(format!("Uploading the signature to {tag}"));
    forge
        .upload(tag, &[&signed.manifest, &signed.signature])
        .map_err(SignError::Forge)?;
    step.done(&format!("Uploaded the signature to {tag}"));
    let step = Step::start(format!("Publishing {tag}"));
    forge
        .publish(tag, job.channel == Channel::Stable)
        .map_err(SignError::Forge)?;
    step.done(&format!("Published {tag}"));
    move_channel(forge, job, &signed)
}

/// Puts the signed manifest on the [`MANIFEST_RELEASE`], where the app reads it.
fn move_channel(forge: &mut dyn Forge, job: &Job<'_>, signed: &Signed) -> Result<Ended, SignError> {
    let channel = job.channel.name();
    let step = Step::start(format!("Moving the {channel} channel to {}", job.tag));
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
    step.done(&format!(
        "Moved the {channel} channel to {}: {} is on the {MANIFEST_RELEASE} release",
        job.tag, job.json_name
    ));
    Ok(Ended::Published)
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
fn published(forge: &mut dyn Forge, job: &Job<'_>) -> Result<Option<Manifest>, SignError> {
    let Some(release) = forge.release(MANIFEST_RELEASE).map_err(SignError::Forge)? else {
        return Ok(None);
    };
    if !release.assets.iter().any(|a| a.name == job.json_name) {
        return Ok(None);
    }
    let dir = job.work.join(MANIFEST_RELEASE);
    signed_manifest(forge, job, MANIFEST_RELEASE, &dir).map(|(m, _)| Some(m))
}

/// A release that is published already: after a yes, its signed manifest goes on the manifest release, unless a
/// later one is there.
fn resume(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    release: &Release,
    published: Option<&Manifest>,
    person: &mut dyn Person,
) -> Result<Ended, SignError> {
    let tag = &job.tag;
    let sig_name = job.sig_name();
    if !release.assets.iter().any(|a| a.name == sig_name) {
        return Err(SignError::Release {
            tag: tag.clone(),
            why: "is published but has no signed manifest",
        });
    }
    let step = Step::start(format!("Checking the signed manifest of {tag}"));
    let dir = job.work.join(tag);
    let (manifest, signed) = signed_manifest(forge, job, tag, &dir)?;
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
    step.done(&format!("The signed manifest of {tag} is good"));
    if published.is_some_and(|p| p.serial == manifest.serial && p.version == manifest.version) {
        return Ok(Ended::Already(format!(
            "{tag} is signed and published already, and the {} channel is at it. Nothing to do.",
            job.channel.name()
        )));
    }
    let move_it = match job.end {
        End::DryRun => return Ok(Ended::DryRun),
        End::Publish => true,
        End::Ask => {
            let sha256 = sha256(&read(&signed.manifest)?, &job.json_name)?;
            let facts = job.facts(manifest.serial, sha256);
            person::move_channel(&facts, person).map_err(SignError::Person)?
        }
    };
    if !move_it {
        return Ok(Ended::Declined(format!(
            "The {} channel is as it was.",
            job.channel.name()
        )));
    }
    move_channel(forge, job, &signed)
}

/// Downloads `CHANNEL.json` and its signature from `tag` into `dir` and checks them as the app does.
fn signed_manifest(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    tag: &str,
    dir: &Path,
) -> Result<(Manifest, Signed), SignError> {
    let sig_name = job.sig_name();
    make_dir(dir)?;
    forge
        .download(tag, &job.json_name, dir)
        .map_err(SignError::Forge)?;
    forge
        .download(tag, &sig_name, dir)
        .map_err(SignError::Forge)?;
    let signed = Signed {
        manifest: dir.join(&job.json_name),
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
        &expect(job.app, job.channel, None, target),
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
fn signature(secret: &SecretKey, file: &str, bytes: &[u8]) -> Result<Vec<u8>, SignError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let trusted = format!("timestamp:{now}\tfile:{file}\thashed");
    // with its public key, minisign checks the signature it made
    let public = minisign::PublicKey::from_secret_key(secret).map_err(SignError::Sign)?;
    let signed = minisign::sign(Some(&public), secret, bytes, Some(&trusted), None)
        .map_err(SignError::Sign)?;
    Ok(signed.into_string().into_bytes())
}

/// The signature checked as the app will check it, for every target of the manifest.
fn self_check(
    job: &Job<'_>,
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
            &expect(job.app, job.channel, serial_seen, target),
        )
        .map_err(refused)?;
    }
    Ok(())
}

/// The SHA-256 of `bytes`, the content of `file`.
fn sha256(bytes: &[u8], file: &str) -> Result<Sha256Digest, SignError> {
    match hash_reader(bytes) {
        Ok((_, digest)) => Ok(digest),
        Err(source) => Err(SignError::Io {
            path: file.into(),
            source,
        }),
    }
}

/// `size` for a person: `23.4 MB`, in bytes below one MB.
fn size_text(size: Bytes) -> String {
    const MB: u64 = 1_000_000;
    if size.0 < MB {
        return size.to_string();
    }
    format!("{}.{} MB", size.0 / MB, size.0 % MB / (MB / 10))
}

fn make_dir(path: &Path) -> Result<(), SignError> {
    fs::create_dir_all(path).map_err(|source| SignError::Io {
        path: path.to_owned(),
        source,
    })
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

impl fmt::Display for SignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(v) => write!(f, "{v} is neither a stable nor a -beta.N version"),
            Self::Secret(e) => e.fmt(f),
            Self::Person(e @ PromptError::NoTerminal) => write!(
                f,
                "{e}; a script gives --secret-key with --passphrase-stdin, and --yes or --dry-run"
            ),
            Self::Person(e) => e.fmt(f),
            Self::Forge(e) => e.fmt(f),
            Self::Release { tag, why } => write!(f, "{tag} {why}"),
            Self::Check(e) => e.fmt(f),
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
            Self::Sign(_) => f.write_str("minisign could not sign"),
            Self::Io { path, .. } => write!(f, "{}", path.display()),
        }
    }
}

impl std::error::Error for SignError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // their texts are this error's text
            Self::Secret(e) => e.source(),
            Self::Person(e) => e.source(),
            Self::Forge(e) => e.source(),
            Self::Check(e) => e.source(),
            Self::Refused { source, .. } => Some(source),
            Self::Sign(e) => Some(e),
            Self::Io { source, .. } => Some(source),
            Self::Version(_)
            | Self::Release { .. }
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
    fn sizes_read_as_a_person_writes_them() {
        assert_eq!(size_text(Bytes(999_999)), "999999 bytes");
        assert_eq!(size_text(Bytes(1_000_000)), "1.0 MB");
        assert_eq!(size_text(Bytes(23_490_000)), "23.4 MB");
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
