//! The web build of a release, published to its site from the owner's PC (CHR-70).
//!
//! The release workflow leaves the web build on the release as `APP-VERSION-web.tar.gz` with its `.sha256` and an
//! attestation. No workflow and no secret of one can write to the site: only the upload key on this PC can. The step:
//!
//! 1. finds the upload key ([`site`]), so a PC without one is told so before anything else happens;
//! 2. takes the commit from the release's manifest, which the owner's key signed. The archive's attestation must name
//!    the same commit, so the site needs the same signature as an update of the app. A dry run on a draft, which has
//!    no signature yet, looks at the tag alone;
//! 3. downloads the archive as the other assets are, verifies its attestation, digest and checksum, unpacks it and
//!    checks every file ([`bundle`]);
//! 4. asks the server which files it has. A file of the version's own folder that is another one there ends the step:
//!    a published version never changes;
//! 5. sends what is missing and compares again, so every file is there before anything points to it;
//! 6. moves the entry points ([`entry`]) to the version, each with one rename on the server. One whose API needs a newer
//!    library than the build holds stays as it is, and the reason is said.
//!
//! A run after a broken one does the rest: what is there already is not sent again. An older version is published in the
//! same way, which moves the site back: its folder is there, so only the entry points change. An entry point the version
//! does not have stays as it is, and the person is told so: the server lists nothing, so none can be named.

pub(crate) mod args;
mod bundle;
mod entry;
mod site;

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use vc_prompt::{Frame, Person, Terminal, confirm};
use vc_steps::{Bar, Step};
use ve_release::manifest::{Bytes, Version};

use self::args::{SiteArgs, WebPublishArgs};
pub(crate) use self::bundle::archive_name;
use self::bundle::{Bundle, BundleError};
use self::site::{Site, State};
use super::check::{self, CHECKSUM_SUFFIX};
use super::forge::{Asset, Forge, Release};
use super::gh::Gh;
use super::kept::Kept;
use super::person::Nobody;
use super::secret::TrustedKeys;
use super::{End, Job, SignError, channel_of, downloads, forget, signed_release};

/// What a move does not change.
const STAYS: &str = "An address that this version does not have stays as it is.";

/// The web build to publish and where to.
pub(crate) struct Web<'a> {
    pub(crate) app: &'a str,
    pub(crate) version: &'a Version,
    pub(crate) tag: &'a str,
    /// The commit the signed manifest names; `None` for a draft, which only a dry run looks at.
    pub(crate) commit: Option<&'a str>,
    pub(crate) site: &'a SiteArgs,
    /// The run's private folder.
    pub(crate) work: &'a Path,
    pub(crate) end: End,
}

/// How the web step ended well.
#[derive(Debug)]
pub(crate) enum Ended {
    /// The site is at the version.
    Moved(Report),
    /// It was before; nothing changed.
    Already(Report),
    /// What a run without `--dry-run` would do.
    DryRun(Report),
    /// The person said no; the site is as it was.
    Declined,
    /// A pre-release does not move the site by itself.
    Beta,
}

/// What the step does, or did, to the site.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) host: String,
    pub(crate) version: Version,
    /// The files the site did not have, and their size.
    pub(crate) files: usize,
    pub(crate) bytes: Bytes,
    /// The addresses that move to the version.
    pub(crate) moves: Vec<String>,
    /// The addresses that are at it already.
    pub(crate) stay: Vec<String>,
    /// The addresses that may not move, with the reason.
    pub(crate) refused: Vec<(String, String)>,
}

/// Why the web build is not published. The release is not touched by any of it.
#[derive(Debug)]
pub(crate) enum WebError {
    /// No host or upload user was given.
    NoSite,
    /// This PC has no upload key; the text says where it was looked for.
    NoKey(String),
    /// The release has no web build.
    NoBuild(String),
    /// The release is a draft still.
    Draft(String),
    /// The web build is refused.
    Bundle(BundleError),
    /// The site has another file under a published version.
    Changed(String),
    /// Files are missing or damaged on the site after an upload that ended well.
    NotThere(String),
    /// ssh or rsync could not be run.
    Start { program: PathBuf, source: io::Error },
    /// ssh or rsync failed.
    Failed { what: &'static str, stderr: String },
    /// A file of the run's work folder.
    Io { path: PathBuf, source: io::Error },
}

impl WebError {
    fn start(program: &Path, source: io::Error) -> Self {
        Self::Start {
            program: program.to_owned(),
            source,
        }
    }
}

impl From<WebError> for SignError {
    fn from(e: WebError) -> Self {
        Self::Web(e)
    }
}

/// `ve-release web-publish`: moves the site to a published release, a newer or an older one.
pub(crate) fn web_publish(args: &WebPublishArgs) -> Result<Ended, SignError> {
    let channel = channel_of(&args.version)?;
    let end = End::of(&args.end);
    // before anything slow
    site::find_key(&args.site)?;
    let keys = TrustedKeys::read(&args.keys).map_err(SignError::Secret)?;
    let (mut terminal, mut nobody);
    let person: &mut dyn Person = if end == End::Ask {
        terminal = Terminal::new().map_err(SignError::Person)?;
        &mut terminal
    } else {
        nobody = Nobody;
        &mut nobody
    };
    let work = super::work_dir()?;
    let tag = format!("v{}", args.version);
    let mut gh = Gh::new(args.gh.clone(), args.repo.clone(), args.workflow.clone());
    let step = Step::start(format!("Reading the release {tag}"));
    let release =
        gh.release(&tag)
            .map_err(SignError::Forge)?
            .ok_or_else(|| SignError::Release {
                tag: tag.clone(),
                why: "has no release",
            })?;
    if release.draft && end != End::DryRun {
        return Err(WebError::Draft(tag.clone()).into());
    }
    let archive = archive_name(&args.app, &args.version);
    if !release.assets.iter().any(|asset| asset.name == archive) {
        return Err(WebError::NoBuild(archive).into());
    }
    check::release(&release, channel, &archive).map_err(SignError::Check)?;
    step.done(&format!("Read the release {tag}"));
    let job = Job {
        app: &args.app,
        repo: &args.repo,
        version: &args.version,
        tag,
        channel,
        json_name: format!("{}.json", channel.name()),
        keys: &keys,
        work: work.path(),
        end,
        site: Some(&args.site),
    };
    let signed = if release.draft {
        None
    } else {
        Some(signed_release(&mut gh, &job, &release)?.0)
    };
    let web = Web {
        app: job.app,
        version: job.version,
        tag: &job.tag,
        commit: signed.as_ref().map(|manifest| manifest.commit.as_str()),
        site: &args.site,
        work: job.work,
        end,
    };
    let kept = Kept::open(job.repo, &job.tag, job.work)?;
    publish(&mut gh, &web, &release, &kept, person)
}

impl Web<'_> {
    /// The web build's name on the release.
    fn archive(&self) -> String {
        archive_name(self.app, self.version)
    }

    fn host(&self) -> &str {
        self.site.web_host.as_deref().unwrap_or_default()
    }
}

/// Publishes the web build of `release`. The kept downloads go once the site is at it.
pub(crate) fn publish(
    forge: &mut dyn Forge,
    web: &Web<'_>,
    release: &Release,
    kept: &Kept,
    person: &mut dyn Person,
) -> Result<Ended, SignError> {
    let key = site::find_key(web.site)?;
    let bundle = fetch(forge, web, release, kept)?;

    let host = web.host();
    let asks = Terminal::new().is_ok();
    let doing = format!("Signing in to {host}");
    let step = if asks {
        Step::start_with_output(format!(
            "{doing}; ssh asks for the upload key's passphrase if it has one"
        ))
    } else {
        Step::start(doing)
    };
    let site = Site::connect(web.site, &key, web.work, asks)?;
    step.done(&format!("Signed in to {host}"));

    let step = Step::start(format!("Comparing with {host}"));
    let mut missing = bundle.versioned.clone();
    let there = site.compare(&bundle.dir, &bundle.versioned)?;
    if let Some((path, _)) = there.iter().find(|(_, state)| **state == State::Other) {
        return Err(WebError::Changed(path.clone()).into());
    }
    missing.retain(|path, _| there.contains_key(path));
    let mut moving = bundle.entries.clone();
    let differ = site.compare(&bundle.dir, &bundle.entries)?;
    moving.retain(|path, _| differ.contains_key(path));
    let report = report(web, &bundle, &missing, &moving);
    step.done(&format!(
        "Compared with {host}: {} of {} files to send, {} of {} addresses to move",
        missing.len(),
        bundle.versioned.len(),
        moving.len(),
        bundle.entries.len()
    ));

    if web.end == End::DryRun {
        return Ok(Ended::DryRun(report));
    }
    if missing.is_empty() && moving.is_empty() {
        forget(kept);
        return Ok(Ended::Already(report));
    }
    if web.end == End::Ask && !ask(&report, person)? {
        return Ok(Ended::Declined);
    }
    send(&site, &bundle, &missing, &report)?;
    move_entries(&site, &bundle, &moving, &report)?;
    forget(kept);
    Ok(Ended::Moved(report))
}

/// Downloads the web build of `release` or takes the kept one, verifies it as every asset is, and unpacks it.
fn fetch(
    forge: &mut dyn Forge,
    web: &Web<'_>,
    release: &Release,
    kept: &Kept,
) -> Result<Bundle, SignError> {
    let archive = web.archive();
    let checksum = format!("{archive}{CHECKSUM_SUFFIX}");
    let mut assets: Vec<&Asset> = Vec::new();
    for name in [&archive, &checksum] {
        let asset = release.assets.iter().find(|asset| asset.name == *name);
        assets.push(asset.ok_or_else(|| WebError::NoBuild(name.clone()))?);
    }
    downloads::download(forge, web.tag, &assets, kept)?;
    super::attest(forge, web.tag, web.commit, &assets, kept.dir())?;
    let step = Step::start(format!("Unpacking and checking {archive}"));
    let names = assets.iter().map(|asset| asset.name.as_str()).collect();
    check::checksum(kept.dir(), &checksum, &names).map_err(SignError::Check)?;
    let bundle = bundle::open(
        &kept.dir().join(&archive),
        web.work.join("web"),
        web.version,
        &web.site.web_entry,
    )
    .map_err(WebError::Bundle)?;
    step.done(&format!(
        "Checked {archive}: {} files of the version, {} addresses",
        bundle.versioned.len(),
        bundle.entries.len() + bundle.refused.len()
    ));
    Ok(bundle)
}

fn report(
    web: &Web<'_>,
    bundle: &Bundle,
    missing: &BTreeMap<String, Bytes>,
    moving: &BTreeMap<String, Bytes>,
) -> Report {
    let addresses = |move_: bool| {
        let paths = bundle.entries.keys();
        let chosen = paths.filter(|path| moving.contains_key(*path) == move_);
        chosen.map(|path| entry::address(path)).collect()
    };
    let refused = bundle.refused.iter();
    Report {
        host: web.host().to_owned(),
        version: web.version.clone(),
        files: missing.len(),
        bytes: total(missing),
        moves: addresses(true),
        stay: addresses(false),
        refused: refused
            .map(|(path, why)| (entry::address(path), why.clone()))
            .collect(),
    }
}

fn total(files: &BTreeMap<String, Bytes>) -> Bytes {
    // the unpacker's limit is far below what overflows
    Bytes(files.values().map(|size| size.0).sum())
}

/// Whether to change the site. No by default.
fn ask(report: &Report, person: &mut dyn Person) -> Result<bool, SignError> {
    let title = format!("Your turn: move {} to {}?", report.host, report.version);
    let mut frame = Frame::new(title)
        .text("The web build is checked. A yes gives this version to everyone who opens the site or a device's page.")
        .text(STAYS)
        .text("Only y or yes changes the site. Any other answer leaves it as it is.")
        .field("Site", &report.host)
        .field("Version", report.version.to_string())
        .field("To send", format!("{} files, {}", report.files, size(report.bytes)));
    if !report.moves.is_empty() {
        frame = frame.field("Move", report.moves.join(" "));
    }
    for (address, why) in &report.refused {
        frame = frame.field("Not moved", format!("{address}: {why}"));
    }
    person.show(&frame);
    let question = format!("Move {} to {}?", report.host, report.version);
    confirm(person, &question).map_err(SignError::Person)
}

/// Sends the version's missing files, then has the server compare all of them.
fn send(
    site: &Site<'_>,
    bundle: &Bundle,
    missing: &BTreeMap<String, Bytes>,
    report: &Report,
) -> Result<(), SignError> {
    if missing.is_empty() {
        return Ok(());
    }
    let what = format!("{} files of {}", report.files, report.version);
    let mut bar = Bar::start(
        format!("Uploading {what}"),
        Some(vc_steps::Bytes(report.bytes.0)),
    );
    site.send(&bundle.dir, missing, true, &mut bar)?;
    bar.done(&format!("Uploaded {what} ({})", size(report.bytes)));
    let step = Step::start("Checking the uploaded files");
    let differ = site.compare(&bundle.dir, &bundle.versioned)?;
    if let Some((path, _)) = differ.first_key_value() {
        return Err(WebError::NotThere(path.clone()).into());
    }
    step.done(&format!("The site has every file of {}", report.version));
    Ok(())
}

/// Moves the entry points: each is one small file, which the server renames into place.
fn move_entries(
    site: &Site<'_>,
    bundle: &Bundle,
    moving: &BTreeMap<String, Bytes>,
    report: &Report,
) -> Result<(), SignError> {
    if moving.is_empty() {
        return Ok(());
    }
    let what = format!("{} to {}", report.moves.join(" "), report.version);
    let mut bar = Bar::start(
        format!("Moving {what}"),
        Some(vc_steps::Bytes(total(moving).0)),
    );
    site.send(&bundle.dir, moving, false, &mut bar)?;
    bar.done(&format!("Moved {what}"));
    Ok(())
}

fn size(bytes: Bytes) -> vc_steps::Bytes {
    vc_steps::Bytes(bytes.0)
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { host, version, .. } = self;
        writeln!(f, "{host}, version {version}:")?;
        writeln!(f, "  to send    {} files, {}", self.files, size(self.bytes))?;
        for address in &self.moves {
            writeln!(f, "  move       {address}")?;
        }
        for address in &self.stay {
            writeln!(f, "  as it is   {address}")?;
        }
        for (address, why) in &self.refused {
            writeln!(f, "  not moved  {address}: {why}")?;
        }
        writeln!(f, "{STAYS}")
    }
}

impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let refused = |report: &Report, f: &mut fmt::Formatter<'_>| {
            report
                .refused
                .iter()
                .try_for_each(|(address, why)| write!(f, "\n{address} is not moved: {why}"))
        };
        match self {
            Self::Moved(report) => {
                write!(f, "{} is at {}. {STAYS}", report.host, report.version)?;
                refused(report, f)
            }
            Self::Already(report) => {
                write!(f, "{} is at {} already.", report.host, report.version)?;
                refused(report, f)
            }
            Self::DryRun(report) => write!(f, "{report}Dry run: the site is as it was."),
            Self::Declined => f.write_str("The site is as it was."),
            Self::Beta => f.write_str("A beta release does not move the site."),
        }
    }
}

impl fmt::Display for WebError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSite => f.write_str("no site is given: --web-host and --web-user name it"),
            Self::NoKey(looked) => write!(f, "this PC has no upload key for the site: {looked}"),
            Self::NoBuild(name) => write!(f, "the release has no {name}"),
            Self::Draft(tag) => write!(f, "{tag} is a draft: sign and publish it first"),
            Self::Bundle(e) => e.fmt(f),
            Self::Changed(path) => write!(
                f,
                "the site has another {path} than the release; a published version never changes"
            ),
            Self::NotThere(path) => write!(f, "the site does not have {path} as it was sent"),
            Self::Start { program, .. } => write!(f, "{} could not be run", program.display()),
            Self::Failed { what, stderr } => write!(
                f,
                "{what} failed: {stderr} (another run sends only what is missing)"
            ),
            Self::Io { path, .. } => write!(f, "{}", path.display()),
        }
    }
}

impl std::error::Error for WebError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            // its text is this error's text
            Self::Bundle(e) => e.source(),
            Self::Start { source, .. } | Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
