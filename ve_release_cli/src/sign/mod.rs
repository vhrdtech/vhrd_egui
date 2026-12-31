//! `ve-release sign` (CHR-56): signs a release's manifest on the owner's PC and publishes the release.
//!
//! The release workflow leaves a draft with every package, its `.sha256`, a build attestation for each, and the
//! channel's manifest `CHANNEL.json`, not signed. `sign`:
//!
//! 1. finds the keys folder (`release.pub`, `backup.pub`, the files the app embeds), the secret key's file, or the
//!    KeePassXC database and `keepassxc-cli`, and the terminal where a person must answer; a key whose passphrase
//!    comes from stdin opens here;
//! 2. waits for the workflow run with `--wait`, then reads the draft of `vVERSION`;
//! 3. downloads every asset, several at once ([`downloads`]), or takes it from an earlier run where it is still the
//!    file the release lists ([`kept`]), and verifies the build attestation of each (but the checksums) with `gh`:
//!    built by the release workflow from the tag, on a hosted runner;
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
//! Where the run names a site, the release's web build goes there last ([`web`]), if it is of the commit the signed
//! manifest names; a failure there leaves the release good.
//!
//! The downloads stay in the user's cache folder until the release is published. A run interrupted after the publish
//! resumes with the `manifest` release, without the key. A release that is done is said to be so, and nothing is asked
//! or uploaded. `--dry-run` stops before step 8, `--yes` answers it.

mod args;
mod attach;
mod check;
mod downloads;
mod forge;
mod gh;
mod kept;
mod person;
mod secret;
mod web;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use minisign::SecretKey;
use vc_prompt::{Person, PromptError, Terminal};
use vc_steps::Step;
use ve_release::manifest::{
    Bytes, Channel, Expect, Manifest, Nightly, Refused, Sha256Digest, Version, check,
};

use self::args::EndArgs;
pub(crate) use self::args::SignArgs;
pub(crate) use self::attach::{AttachArgs, attach_published};
use self::check::CheckError;
use self::forge::{Asset, Forge, ForgeError, Release};
use self::gh::Gh;
use self::kept::Kept;
use self::person::{Facts, Nobody};
use self::secret::{Key, Opened, SecretError, TrustedKeys};
use self::web::args::SiteArgs;
pub(crate) use self::web::args::WebPublishArgs;
pub(crate) use self::web::web_publish;
use self::web::{Web, WebError};
use crate::attach::AttachFileError;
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

/// How a signing run ended: the release, and the site where the run has one. A site that failed leaves the release good.
#[derive(Debug)]
pub(crate) struct Signing {
    pub(crate) release: Ended,
    pub(crate) site: Option<Result<web::Ended, SignError>>,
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
    /// A file to attach.
    Attach(AttachFileError),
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
    /// A file or folder of the run: the work folder's or a kept download.
    Io { path: PathBuf, source: io::Error },
    /// The web build is not published.
    Web(WebError),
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
pub(crate) fn sign(args: &SignArgs) -> Result<Signing, SignError> {
    let channel = channel_of(&args.version)?;
    let keys = TrustedKeys::read(&args.keys).map_err(SignError::Secret)?;
    let key = Key::find(&args.key, &keys).map_err(SignError::Secret)?;
    let end = End::of(&args.end);
    let mut asker = Asker::new(end, &key)?;
    let work = work_dir()?;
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
        site: args.site.web_host.is_some().then_some(&args.site),
    };
    if args.wait {
        let step = Step::start(format!("Waiting for the workflow run of {}", job.tag));
        gh.wait_for_build(&job.tag).map_err(SignError::Forge)?;
        step.done(&format!("The workflow run of {} is done", job.tag));
    }
    run(&mut gh, &job, key, asker.person())
}

/// Who answers a run's questions: the person at the terminal, or nobody in a run that has none.
enum Asker {
    Terminal(Terminal),
    Nobody(Nobody),
}

impl Asker {
    /// The terminal where the run asks before it ends, or for the password of `key`.
    fn new(end: End, key: &Key) -> Result<Self, SignError> {
        if end == End::Ask || !matches!(key, Key::Opened(_)) {
            Terminal::new()
                .map(Self::Terminal)
                .map_err(SignError::Person)
        } else {
            Ok(Self::Nobody(Nobody))
        }
    }

    fn person(&mut self) -> &mut dyn Person {
        match self {
            Self::Terminal(terminal) => terminal,
            Self::Nobody(nobody) => nobody,
        }
    }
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

impl End {
    fn of(args: &EndArgs) -> Self {
        match (args.dry_run, args.yes) {
            (true, _) => Self::DryRun,
            (false, true) => Self::Publish,
            (false, false) => Self::Ask,
        }
    }
}

/// The run's work folder, which only this user can enter; it goes when it is dropped.
fn work_dir() -> Result<tempfile::TempDir, SignError> {
    tempfile::tempdir().map_err(|e| io_error(&std::env::temp_dir(), e))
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
    /// An empty folder for the manifest, its signature and the published ones; nothing secret is written there.
    work: &'a Path,
    end: End,
    /// Where the release's web build goes, if the run publishes one.
    site: Option<&'a SiteArgs>,
}

/// The channel's manifest and signature, ready to publish.
struct Signed {
    manifest: PathBuf,
    signature: PathBuf,
}

/// The draft's manifest, checked, with the serial it is signed with.
struct Draft {
    bytes: Vec<u8>,
    serial: u64,
    /// The serial of the channel's published manifest.
    published: Option<u64>,
    /// The commit the manifest names.
    commit: String,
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
            site: self.moving_site().and_then(|site| site.web_host.as_deref()),
            texts: None,
        }
    }

    /// The site this release moves: a beta moves none.
    fn moving_site(&self) -> Option<&SiteArgs> {
        self.site.filter(|_| self.channel == Channel::Stable)
    }

    /// The step that publishes the web build. A yes to the release was a yes to its site too.
    fn web<'a>(&'a self, site: &'a SiteArgs, release: &Ended, commit: &'a str) -> Web<'a> {
        let end = match (self.end, release) {
            (End::Ask, Ended::Published) => End::Publish,
            (end, _) => end,
        };
        Web {
            app: self.app,
            version: self.version,
            tag: &self.tag,
            commit: Some(commit),
            site,
            work: self.work,
            end,
        }
    }
}

/// Signs and publishes the release of `job` on `forge`.
fn run(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    key: Key,
    person: &mut dyn Person,
) -> Result<Signing, SignError> {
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
    let published = published(
        forge,
        job.app,
        &(job.channel, &job.json_name),
        job.keys,
        job.work,
    )?;
    let state = if release.draft { "draft" } else { "published" };
    step.done(&format!(
        "Read the release {tag}: {state}, {} files",
        release.assets.len()
    ));
    let kept = Kept::open(job.repo, tag, job.work)?;
    let (ended, commit) = if release.draft {
        let draft = check_draft(forge, job, &release, published.as_ref(), &kept)?;
        let ended = sign_draft(forge, job, &draft, key, person, &kept)?;
        (ended, draft.commit)
    } else {
        forget_packages(&kept, job);
        // the key is not needed: the release is signed
        drop(key);
        let (manifest, signed) = signed_release(forge, job, &release)?;
        let ended = resume(forge, job, &manifest, &signed, published.as_ref(), person)?;
        (ended, manifest.commit)
    };
    let site = match (job.site, job.moving_site()) {
        _ if matches!(ended, Ended::Declined(_)) => None,
        (_, Some(site)) => {
            let web = job.web(site, &ended, &commit);
            Some(web::publish(forge, &web, &release, &kept, person))
        }
        (Some(_), None) => Some(Ok(web::Ended::Beta)),
        (None, None) => None,
    };
    Ok(Signing {
        release: ended,
        site,
    })
}

/// Deletes the kept downloads of a published release, but the web build where the site still needs it.
fn forget_packages(kept: &Kept, job: &Job<'_>) {
    if job.moving_site().is_none() {
        return forget(kept);
    }
    let archive = web::archive_name(job.app, job.version);
    let checksum = format!("{archive}{}", check::CHECKSUM_SUFFIX);
    say_kept(kept.clear_but(&[&archive, &checksum]));
}

/// Deletes the kept downloads of a published release. A failure is said and the run goes on: they only take room.
fn forget(kept: &Kept) {
    say_kept(kept.clear());
}

fn say_kept(cleared: Result<(), SignError>) {
    if let Err(e) = cleared {
        let cause = std::error::Error::source(&e).map(|s| format!(": {s}"));
        let why = format!("{e}{}", cause.unwrap_or_default());
        Step::start("Deleting the kept downloads")
            .failed(&format!("The kept downloads are not deleted: {why}"));
    }
}

/// Downloads the draft, checks it and gives its manifest the serial to sign with.
fn check_draft(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    release: &Release,
    published: Option<&Manifest>,
    kept: &Kept,
) -> Result<Draft, SignError> {
    let sig_name = job.sig_name();
    let assets: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|a| a.name != sig_name)
        .collect();
    downloads::download(forge, &job.tag, &assets, kept)?;
    let dir = kept.dir();
    attest(forge, &job.tag, None, &assets, dir)?;

    let step = Step::start("Checking the checksums and the manifest");
    let names: BTreeSet<&str> = assets.iter().map(|a| a.name.as_str()).collect();
    for name in names.iter().filter(|n| n.ends_with(check::CHECKSUM_SUFFIX)) {
        check::checksum(dir, name, &names).map_err(SignError::Check)?;
    }
    let draft_bytes = read(&dir.join(&job.json_name))?;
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
        check::manifest(&draft_bytes, &expected, dir, &names).map_err(SignError::Check)?;
    let serial = serial_after(manifest.serial, published, job.version)?;
    let kept_texts = keep_texts(&mut manifest, published)?;
    let bytes = if serial == manifest.serial && !kept_texts {
        draft_bytes
    } else {
        manifest.serial = serial;
        rewritten(&manifest)?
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
        bytes,
        serial,
        published,
        commit: manifest.commit,
    })
}

/// Attaches the texts of the channel's published manifest that `manifest` has no other of: a release that forgets one
/// does not take it back. Whether there was one.
fn keep_texts(manifest: &mut Manifest, published: Option<&Manifest>) -> Result<bool, SignError> {
    let mut kept = false;
    for (name, text) in published.iter().flat_map(|p| p.attached.iter()) {
        if manifest.attached.get(name).is_none() {
            manifest
                .attached
                .put(name, text)
                .map_err(|e| SignError::Check(CheckError::Attached(e)))?;
            kept = true;
        }
    }
    Ok(kept)
}

/// The bytes of `manifest` as this tool writes one.
fn rewritten(manifest: &Manifest) -> Result<Vec<u8>, SignError> {
    let json = manifest
        .to_json()
        .map_err(|e| SignError::Check(CheckError::Manifest(Refused::Invalid(e))))?;
    Ok(format!("{json}\n").into_bytes())
}

/// Verifies the build attestation of each of `assets` in `dir`, but the checksums, which have none: a build of `tag`,
/// and of `commit` where it is given.
fn attest(
    forge: &mut dyn Forge,
    tag: &str,
    commit: Option<&str>,
    assets: &[&Asset],
    dir: &Path,
) -> Result<(), SignError> {
    let attested = |a: &&&Asset| !a.name.ends_with(check::CHECKSUM_SUFFIX);
    for asset in assets.iter().filter(attested) {
        let step = Step::start(format!("Verifying the attestation of {}", asset.name));
        forge
            .verify_attestation(&dir.join(&asset.name), tag, commit)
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
    kept: &Kept,
) -> Result<Ended, SignError> {
    let tag = &job.tag;
    let facts = job.facts(draft.serial, sha256(&draft.bytes, &job.json_name)?);
    let opened = person::open_key(key, job.keys, &facts, person).map_err(SignError::Secret)?;
    let signer = opened.signer;
    let signed = make_signed(job, opened, &draft.bytes, draft.published)?;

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
    forget_packages(kept, job);
    move_channel(forge, job, &signed)
}

/// Signs the manifest `bytes`, checks the signature as the app will after the serial `seen`, and writes both files.
/// `opened` is wiped here, before a question that may stay open for long.
fn make_signed(
    job: &Job<'_>,
    opened: Opened,
    bytes: &[u8],
    seen: Option<u64>,
) -> Result<Signed, SignError> {
    let signer = opened.signer;
    let sig_name = job.sig_name();
    let step = Step::start(format!("Signing {}", job.json_name));
    let signature = signature(&opened.secret, &job.json_name, bytes)?;
    drop(opened);
    self_check(job, bytes, &signature, seen)?;
    let dir = job.work.join(&job.tag);
    make_dir(&dir)?;
    let signed = Signed {
        manifest: dir.join(&job.json_name),
        signature: dir.join(&sig_name),
    };
    write(&signed.manifest, bytes)?;
    write(&signed.signature, &signature)?;
    step.done(&format!(
        "Signed with {signer} and checked as the app does: {sig_name}"
    ));
    Ok(signed)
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
    put_manifest(forge, signed)?;
    step.done(&format!(
        "Moved the {channel} channel to {}: {} is on the {MANIFEST_RELEASE} release",
        job.tag, job.json_name
    ));
    Ok(Ended::Published)
}

/// Uploads the signed manifest to the [`MANIFEST_RELEASE`], which is there.
fn put_manifest(forge: &mut dyn Forge, signed: &Signed) -> Result<(), SignError> {
    forge
        .upload(MANIFEST_RELEASE, &[&signed.manifest, &signed.signature])
        .map_err(SignError::Forge)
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
    app: &str,
    channel: &(Channel, &str),
    keys: &TrustedKeys,
    work: &Path,
) -> Result<Option<Manifest>, SignError> {
    let Some(release) = forge.release(MANIFEST_RELEASE).map_err(SignError::Forge)? else {
        return Ok(None);
    };
    if !release.assets.iter().any(|a| a.name == channel.1) {
        return Ok(None);
    }
    let dir = work.join(MANIFEST_RELEASE);
    signed_manifest(forge, app, channel, keys, (MANIFEST_RELEASE, &dir)).map(|(m, _)| Some(m))
}

/// The signed manifest of the published `release`, checked with the trusted keys: it is of the job's version.
fn signed_release(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    release: &Release,
) -> Result<(Manifest, Signed), SignError> {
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
    let (manifest, signed) = signed_manifest(
        forge,
        job.app,
        &(job.channel, &job.json_name),
        job.keys,
        (tag, &dir),
    )?;
    if manifest.version != *job.version {
        return Err(SignError::Check(CheckError::Field {
            field: "version",
            found: manifest.version.to_string(),
        }));
    }
    step.done(&format!("The signed manifest of {tag} is good"));
    Ok((manifest, signed))
}

/// A release that is published already: after a yes, its signed manifest goes on the manifest release, unless a
/// later one is there.
fn resume(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    manifest: &Manifest,
    signed: &Signed,
    published: Option<&Manifest>,
    person: &mut dyn Person,
) -> Result<Ended, SignError> {
    let tag = &job.tag;
    let is_same = |p: &&Manifest| p.version == manifest.version && p.serial >= manifest.serial;
    if published.filter(is_same).is_some() {
        return Ok(Ended::Already(format!(
            "{tag} is signed and published already, and the {} channel is at it. Nothing to do.",
            job.channel.name()
        )));
    }
    if let Some(published) = published.filter(|p| p.serial > manifest.serial) {
        return Err(SignError::Behind {
            serial: manifest.serial,
            published: published.serial,
        });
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
    move_channel(forge, job, signed)
}

/// Downloads the manifest of `channel`, named `CHANNEL.json`, and its signature from a tag into a folder and checks
/// them as `app` does.
fn signed_manifest(
    forge: &mut dyn Forge,
    app: &str,
    &(channel, json_name): &(Channel, &str),
    keys: &TrustedKeys,
    (tag, dir): (&str, &Path),
) -> Result<(Manifest, Signed), SignError> {
    let sig_name = format!("{json_name}{}", check::SIGNATURE_SUFFIX);
    make_dir(dir)?;
    for name in [json_name, &sig_name] {
        forge
            .download(tag, name, dir, &mut || ControlFlow::Continue(()))
            .map_err(SignError::Forge)?;
    }
    let signed = Signed {
        manifest: dir.join(json_name),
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
        &keys.keys,
        &expect(app, channel, None, target),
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
        now: std::time::SystemTime::now(),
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

/// `source` at `path`.
fn io_error(path: &Path, source: io::Error) -> SignError {
    SignError::Io {
        path: path.to_owned(),
        source,
    }
}

fn make_dir(path: &Path) -> Result<(), SignError> {
    fs::create_dir_all(path).map_err(|e| io_error(path, e))
}

fn read(path: &Path) -> Result<Vec<u8>, SignError> {
    fs::read(path).map_err(|e| io_error(path, e))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), SignError> {
    fs::write(path, bytes).map_err(|e| io_error(path, e))
}

impl fmt::Display for SignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(v) if Nightly::is_named_by(v) => write!(
                f,
                "{v} is a nightly: its workflow signs it with the nightly key, not a person"
            ),
            Self::Version(v) => write!(f, "{v} is neither a stable nor a -beta.N version"),
            Self::Secret(e) => e.fmt(f),
            Self::Attach(e) => e.fmt(f),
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
            Self::Web(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for SignError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // their texts are this error's text
            Self::Secret(e) => e.source(),
            Self::Attach(e) => e.source(),
            Self::Person(e) => e.source(),
            Self::Forge(e) => e.source(),
            Self::Check(e) => e.source(),
            Self::Refused { source, .. } => Some(source),
            Self::Sign(e) => Some(e),
            Self::Io { source, .. } => Some(source),
            Self::Web(e) => e.source(),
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
            "0.28.0-nightly.20261227.1",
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
            attached: ve_release::manifest::Attached::default(),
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
