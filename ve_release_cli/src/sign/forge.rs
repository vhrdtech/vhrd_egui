//! Where releases live: the steps `ve-release sign` takes on the release host, and their errors.

use std::fmt;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use ve_release::manifest::{Bytes, Sha256Digest};

/// A release as the host lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Release {
    /// Not published yet: only the repository's writers see it.
    pub(crate) draft: bool,
    /// Marked as a pre-release.
    pub(crate) prerelease: bool,
    /// Its files.
    pub(crate) assets: Vec<Asset>,
}

/// A file of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asset {
    /// Its file name.
    pub(crate) name: String,
    /// Its size as the host gives it.
    pub(crate) size: Bytes,
    /// Its SHA-256 as the host gives it, `None` where the host or its command does not list one.
    pub(crate) digest: Option<Sha256Digest>,
}

/// The steps of signing a release on its host. [`super::gh::Gh`] takes them with the `gh` command.
///
/// Several threads download at once, so it is `Sync`.
pub(crate) trait Forge: Sync {
    /// Waits until the workflow run that builds the draft of `tag` has finished, and fails when it failed.
    fn wait_for_build(&mut self, tag: &str) -> Result<(), ForgeError>;
    /// The release of `tag`, `None` when there is none.
    fn release(&mut self, tag: &str) -> Result<Option<Release>, ForgeError>;
    /// Downloads the asset `name` of `tag` into `dir`, keeping its name. The file there grows as the data comes, and
    /// may stay incomplete when this fails. `going` is called a few times a second; its break ends the download with
    /// [`ForgeError::Stopped`].
    fn download(
        &self,
        tag: &str,
        name: &str,
        dir: &Path,
        going: &mut dyn FnMut() -> ControlFlow<()>,
    ) -> Result<(), ForgeError>;
    /// Checks the build attestation of `file`: made by the release workflow, from `tag`, on a hosted runner, and where
    /// `commit` is given, from that commit.
    fn verify_attestation(
        &mut self,
        file: &Path,
        tag: &str,
        commit: Option<&str>,
    ) -> Result<(), ForgeError>;
    /// Uploads `files` to `tag`, replacing assets of the same names.
    fn upload(&mut self, tag: &str, files: &[&Path]) -> Result<(), ForgeError>;
    /// Publishes the draft `tag`; `latest` marks it as the repository's latest release.
    fn publish(&mut self, tag: &str, latest: bool) -> Result<(), ForgeError>;
    /// Creates the published release `tag` with no assets, never marked as the latest release.
    fn create(&mut self, tag: &str, title: &str, notes: &str) -> Result<(), ForgeError>;
}

/// Why a step on the release host failed.
#[derive(Debug)]
pub(crate) enum ForgeError {
    /// The host's command could not be started or waited for.
    Start {
        /// The program.
        program: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The host's command failed.
    Failed {
        /// The command, without its paths.
        command: String,
        /// The end of what it wrote to stderr.
        stderr: String,
    },
    /// The host's command answered with something unreadable.
    Output {
        /// The command.
        command: String,
        /// Why it is unreadable.
        source: serde_json::Error,
    },
    /// The download was ended by its caller.
    Stopped,
    /// No workflow run builds the draft of the tag.
    NoBuild {
        /// The tag.
        tag: String,
    },
}

impl fmt::Display for ForgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start { program, .. } => write!(f, "{} could not be run", program.display()),
            Self::Failed { command, stderr } => write!(f, "{command} failed: {stderr}"),
            Self::Output { command, .. } => write!(f, "{command} gave an unreadable answer"),
            Self::Stopped => f.write_str("the download was stopped"),
            Self::NoBuild { tag } => write!(f, "no workflow run builds the release of {tag}"),
        }
    }
}

impl std::error::Error for ForgeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start { source, .. } => Some(source),
            Self::Output { source, .. } => Some(source),
            Self::Failed { .. } | Self::Stopped | Self::NoBuild { .. } => None,
        }
    }
}
