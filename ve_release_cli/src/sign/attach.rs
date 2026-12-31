//! `ve-release attach`: other texts for the app in a channel's published manifest, without a release.
//!
//! The manifest stays that of the same release. It gets the next serial, so no two signed manifests of a channel share
//! one, and goes on the fixed `manifest` release alone: the release's own copy stays as it was signed.

use std::path::PathBuf;

use clap::ValueEnum;
use vc_steps::Step;
use ve_release::manifest::{Attached, Channel, Manifest};

use super::args::{EndArgs, KeyArgs};
use super::forge::Forge;
use super::gh::Gh;
use super::secret::{Key, TrustedKeys};
use super::{
    Asker, CheckError, End, Ended, Job, MANIFEST_RELEASE, SignError, make_signed, person,
    published, put_manifest, rewritten, sha256, work_dir,
};
use crate::attach::{attach, parse_attachment};

/// `ve-release attach`'s arguments.
#[derive(clap::Args)]
pub(crate) struct AttachArgs {
    /// The app the manifest is for
    #[arg(long)]
    pub(crate) app: String,
    /// The GitHub repository, OWNER/NAME
    #[arg(long)]
    pub(crate) repo: String,
    /// The channel whose published manifest gets the texts
    #[arg(long, value_enum)]
    pub(crate) channel: SignedChannel,
    /// The folder with release.pub and backup.pub, the public keys the app embeds
    #[arg(long)]
    pub(crate) keys: PathBuf,
    #[command(flatten)]
    pub(crate) key: KeyArgs,
    #[command(flatten)]
    pub(crate) end: EndArgs,
    /// The gh command
    #[arg(long, default_value = "gh")]
    pub(crate) gh: PathBuf,
    /// A text for the app: its name, "=", and its file. It takes the place of the one of that name
    #[arg(value_name = "NAME=FILE", required = true, num_args = 1.., value_parser = parse_attachment)]
    pub(crate) texts: Vec<(String, PathBuf)>,
}

/// A channel a person signs. A nightly's serial follows from its version, so its texts come with the next nightly.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum SignedChannel {
    Stable,
    Beta,
}

impl From<SignedChannel> for Channel {
    fn from(channel: SignedChannel) -> Self {
        match channel {
            SignedChannel::Stable => Self::Stable,
            SignedChannel::Beta => Self::Beta,
        }
    }
}

/// `ve-release attach`: reads the files and finds the key, then signs the channel's manifest anew with the texts.
pub(crate) fn attach_published(args: &AttachArgs) -> Result<Ended, SignError> {
    let mut given = Attached::default();
    attach(&mut given, &args.texts).map_err(SignError::Attach)?;
    let keys = TrustedKeys::read(&args.keys).map_err(SignError::Secret)?;
    let key = Key::find(&args.key, &keys).map_err(SignError::Secret)?;
    let end = End::of(&args.end);
    let mut asker = Asker::new(end, &key)?;
    let work = work_dir()?;
    let mut gh = Gh::new(args.gh.clone(), args.repo.clone(), String::new());
    let channel = Channel::from(args.channel);
    let json_name = format!("{}.json", channel.name());
    let step = Step::start(format!("Reading the published {json_name}"));
    let manifest = published(
        &mut gh,
        &args.app,
        &(channel, &json_name),
        &keys,
        work.path(),
    )?
    .ok_or_else(|| SignError::Release {
        tag: MANIFEST_RELEASE.to_owned(),
        why: "has no manifest of this channel yet: texts come with the first release",
    })?;
    step.done(&format!(
        "Read the published {json_name}: {}, serial {}",
        manifest.version, manifest.serial
    ));
    let job = Job {
        app: &args.app,
        repo: &args.repo,
        version: &manifest.version,
        tag: format!("v{}", manifest.version),
        channel,
        json_name,
        keys: &keys,
        work: work.path(),
        end,
        site: None,
    };
    replace(&mut gh, &job, &manifest, &given, key, asker.person())
}

/// Signs `manifest` with `given` attached and the next serial and, after a yes, puts it in its place.
fn replace(
    forge: &mut dyn Forge,
    job: &Job<'_>,
    manifest: &Manifest,
    given: &Attached,
    key: Key,
    person: &mut dyn vc_prompt::Person,
) -> Result<Ended, SignError> {
    let mut next = manifest.clone();
    for (name, text) in given.iter() {
        next.attached
            .put(name, text)
            .map_err(|e| SignError::Check(CheckError::Attached(e)))?;
    }
    if next == *manifest {
        return Ok(Ended::Already(format!(
            "The {} channel carries these texts already. Nothing to do.",
            job.channel.name()
        )));
    }
    next.serial = manifest.serial.checked_add(1).ok_or(SignError::Serial)?;
    let bytes = rewritten(&next)?;
    let names: Vec<&str> = given.iter().map(|(name, _)| name).collect();
    let mut facts = job.facts(next.serial, sha256(&bytes, &job.json_name)?);
    facts.texts = Some(names.join(", "));
    let opened = person::open_key(key, job.keys, &facts, person).map_err(SignError::Secret)?;
    let signer = opened.signer;
    let signed = make_signed(job, opened, &bytes, Some(manifest.serial))?;
    let yes = match job.end {
        End::DryRun => return Ok(Ended::DryRun),
        End::Publish => true,
        End::Ask => person::replace_texts(&facts, signer, person).map_err(SignError::Person)?,
    };
    if !yes {
        return Ok(Ended::Declined(format!(
            "The {} channel is as it was.",
            job.channel.name()
        )));
    }
    let step = Step::start(format!("Uploading {}", job.json_name));
    put_manifest(forge, &signed)?;
    step.done(&format!(
        "Uploaded {} with serial {}: apps read its texts at their next check",
        job.json_name, next.serial
    ));
    Ok(Ended::Published)
}
