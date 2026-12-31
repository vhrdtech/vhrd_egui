//! The signed release manifest of a channel and its check (CHR-47).
//!
//! A release publishes `CHANNEL.json` and its minisign signature `CHANNEL.json.minisig`:
//!
//! ```json
//! { "schema": 1, "app": "scopewright", "channel": "stable", "serial": 41, "version": "0.28.0", "commit": "ef34aa0",
//!   "published": "2026-12-20T10:00:00Z", "notes_url": "https://example.org/notes/0.28.0",
//!   "launcher": { "version": 2 },
//!   "targets": { "x86_64-unknown-linux-gnu": { "url": "https://example.org/app-0.28.0.tar.gz",
//!                "size": 31457280, "sha256": "…64 hex digits…" } } }
//! ```
//!
//! [`check`] accepts it only when, in this order:
//!
//! 1. Both files are within [`MANIFEST_MAX`] and [`SIGNATURE_MAX`], and a key the app trusts for the channel asked
//!    for made the signature over the manifest's exact bytes: the release or the backup key for stable and beta, the
//!    nightly or the backup key for nightly ([`Keys`]).
//! 2. It is [`SCHEMA`] 1 and well formed: a semver version, a hex commit, at least one target, each with a URL, a
//!    size above zero and a SHA-256. A nightly has a [`Nightly`] version and that version's serial; no other channel
//!    carries a nightly version.
//! 3. It is for this app and the channel asked for. One key may sign the releases of several apps, so a manifest of
//!    another app, signed as well, cannot install that app's payload here.
//!    A nightly's day is at most 2 days after today.
//! 4. Its serial is no lower than the last one the app saw on that channel, so an older manifest replayed by a
//!    mirror or an attacker cannot push a downgrade. An equal serial is the same release seen again, as after a
//!    failed download.
//! 5. It has an entry for the app's target, whose size is at most the app's download limit.
//!
//! `"attached": { "NAME": "TEXT" }` may carry a few texts for the app ([`Attached`]): the updater reads none of them.
//!
//! The download is then held to that entry by [`PayloadCheck`]. Unknown fields are ignored, so a later schema 1
//! writer may add some; a change old readers must not misread raises [`SCHEMA`].
//!
//! ```no_run
//! # fn demo(manifest: &[u8], signature: &[u8], running: &ve_release::manifest::Version) -> Result<(), Box<dyn std::error::Error>> {
//! use ve_release::manifest::{Bytes, Channel, Expect, Keys, check};
//! # const RELEASE_KEY: &str = ""; const BACKUP_KEY: &str = "";
//! let keys = Keys::new(RELEASE_KEY, BACKUP_KEY)?;
//! let expect = Expect {
//!     app: "scopewright",
//!     channel: Channel::Stable,
//!     serial_seen: Some(40),
//!     target: "x86_64-unknown-linux-gnu",
//!     download_max: Bytes(512 << 20),
//!     now: std::time::SystemTime::now(),
//! };
//! let verified = check(manifest, signature, &keys, &expect)?;
//! if verified.is_newer_than(running) {
//!     let mut payload = verified.payload_check();
//!     // download verified.target().url, payload.update(chunk)? per chunk, then:
//!     payload.finish()?;
//! }
//! # Ok(()) }
//! ```

mod attached;
mod keys;
mod nightly;
mod payload;

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

pub use attached::{ATTACHED_MAX, ATTACHMENT_NAME_MAX, ATTACHMENTS_MAX, AttachError, Attached};
pub use keys::{KeyError, Keys, SignatureError, Signer};
pub use nightly::Nightly;
pub use payload::{Bytes, DigestParseError, PayloadCheck, PayloadError, Sha256Digest};
/// A release's version, as `semver` reads it.
pub use semver::Version;

/// The manifest schema this crate reads and writes.
pub const SCHEMA: u32 = 1;

/// The largest manifest accepted: a few hundred bytes per target leave room for far more targets than a release has.
pub const MANIFEST_MAX: Bytes = Bytes(64 << 10);

/// The largest signature file accepted: an Ed25519 `.minisig` is about 300 bytes, an SLH-DSA one about 10.5 KiB.
pub const SIGNATURE_MAX: Bytes = Bytes(16 << 10);

/// The longest URL accepted in a manifest.
pub const URL_MAX: usize = 2048;

/// A release channel. Each has its own manifest, `CHANNEL.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Releases cut for everyone.
    Stable,
    /// Pre-releases (`X.Y.Z-beta.N`) cut ahead of the next stable release.
    Beta,
    /// The newest work, built when somebody starts a build (`X.Y.Z-nightly.YYYYMMDD.N`) and signed by the build
    /// service with a key of its own. Only an app that embeds that key ([`Keys::with_nightly`]) has this channel.
    Nightly,
}

/// A release manifest of schema 1: the newest release of a channel and its payload per target.
///
/// Read with [`check`], which verifies the signature first. [`Manifest::parse`] and [`Manifest::to_json`] are for
/// the tools that write and sign manifests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The app this manifest is for: lowercase ASCII letters, digits, `_` and `-`.
    pub app: String,
    /// The channel this manifest is for.
    pub channel: Channel,
    /// Raised by one with every manifest signed for the channel.
    pub serial: u64,
    /// The release's version.
    pub version: Version,
    /// The git commit the release was built from, 7 to 64 lowercase hex digits.
    pub commit: String,
    /// When the release was published (RFC 3339), shown as given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// Where the release notes are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_url: Option<String>,
    /// The launcher the payloads carry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher: Option<Launcher>,
    /// Texts for the app, which the updater hands on unread. A reader from before this field ignores it.
    #[serde(default, skip_serializing_if = "Attached::is_empty")]
    pub attached: Attached,
    /// The payload per target triple (`x86_64-unknown-linux-gnu`).
    pub targets: BTreeMap<String, Target>,
}

/// The launcher a release's payloads carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Launcher {
    /// Raised whenever the launcher changes, so the updater knows to replace the installed one.
    pub version: u32,
}

/// The payload of one target: an archive of the release folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// Where to download it.
    pub url: String,
    /// Its exact size.
    pub size: Bytes,
    /// Its SHA-256.
    pub sha256: Sha256Digest,
}

/// What the app expects of a manifest.
#[derive(Clone, Copy, Debug)]
pub struct Expect<'a> {
    /// The app's name as its manifests give it.
    pub app: &'a str,
    /// The channel whose manifest this is.
    pub channel: Channel,
    /// The highest serial seen on that channel before, if any.
    pub serial_seen: Option<u64>,
    /// The app's target triple.
    pub target: &'a str,
    /// The largest payload the app downloads.
    pub download_max: Bytes,
    /// The time of the check, which a nightly's day is held to.
    pub now: SystemTime,
}

/// A manifest that passed [`check`], with the entry of the app's target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    manifest: Manifest,
    target: Target,
    signer: Signer,
}

/// Why a manifest was refused. Nothing of a refused manifest may be acted on.
#[derive(Debug)]
pub enum Refused {
    /// The manifest or its signature is larger than its limit.
    TooLarge {
        /// Which file.
        file: File,
        /// Its length.
        len: Bytes,
        /// The limit.
        max: Bytes,
    },
    /// No embedded key made the signature.
    Signature(SignatureError),
    /// The manifest is no JSON of the expected shape.
    Parse(serde_json::Error),
    /// The manifest is of another schema.
    Schema {
        /// The manifest's schema.
        found: u32,
    },
    /// A field of the manifest has a value it may not have.
    Invalid(Invalid),
    /// The manifest is for another app.
    App {
        /// The app asked for.
        expected: String,
        /// The manifest's app.
        found: String,
    },
    /// The manifest is for another channel.
    Channel {
        /// The channel asked for.
        expected: Channel,
        /// The manifest's channel.
        found: Channel,
    },
    /// The nightly is of a day more than 2 days ahead of the check: it would outrank every nightly until then.
    Ahead {
        /// The nightly's version.
        version: Version,
    },
    /// The serial is lower than one seen before: an older manifest replayed.
    Replayed {
        /// The manifest's serial.
        serial: u64,
        /// The highest serial seen before.
        seen: u64,
    },
    /// The manifest has no entry for the app's target.
    NoTarget {
        /// The app's target triple.
        target: String,
    },
    /// The target's payload is larger than the app downloads.
    Oversized {
        /// The payload's size.
        size: Bytes,
        /// The app's limit.
        max: Bytes,
    },
}

/// Which file of a release's pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum File {
    /// `CHANNEL.json`.
    Manifest,
    /// `CHANNEL.json.minisig`.
    Signature,
}

/// A field value a manifest may not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// The app's name is empty, longer than 64 bytes, or holds a character other than lowercase ASCII letters,
    /// digits, `_` and `-`.
    App,
    /// The commit is not 7 to 64 lowercase hex digits.
    Commit,
    /// The version is not one of the manifest's channel: a nightly's is `X.Y.Z-nightly.YYYYMMDD.N`, and no other
    /// channel carries a nightly version.
    Version(Channel),
    /// A nightly's serial is not the one that follows from its version ([`Nightly::serial`]).
    NightlySerial,
    /// The manifest lists no target.
    NoTargets,
    /// A target triple is empty or holds a character other than ASCII letters, digits, `_`, `-` and `.`.
    TargetName(String),
    /// A target's URL is empty, longer than [`URL_MAX`], or holds whitespace or a control character.
    Url(String),
    /// A target's size is zero.
    EmptyPayload(String),
    /// The notes URL is empty, longer than [`URL_MAX`], or holds whitespace or a control character.
    NotesUrl,
}

/// The shape of a manifest on the wire: the schema beside the fields.
#[derive(Serialize)]
struct Wire<'a> {
    schema: u32,
    #[serde(flatten)]
    manifest: &'a Manifest,
}

/// The first read of a manifest: only its schema, so another schema is named as such and not as a parse error.
#[derive(Deserialize)]
struct Head {
    schema: u32,
}

/// Checks a manifest and its signature as described in the [module docs](self).
///
/// `manifest` is the exact bytes of `CHANNEL.json`, `signature` those of `CHANNEL.json.minisig`.
///
/// # Errors
///
/// The first check that fails, as a [`Refused`].
pub fn check(
    manifest: &[u8],
    signature: &[u8],
    keys: &Keys,
    expect: &Expect<'_>,
) -> Result<Verified, Refused> {
    within(File::Signature, signature, SIGNATURE_MAX)?;
    within(File::Manifest, manifest, MANIFEST_MAX)?;
    let signer = keys
        .verify(manifest, signature, expect.channel)
        .map_err(Refused::Signature)?;
    let manifest = Manifest::parse(manifest)?;
    if manifest.app != expect.app {
        return Err(Refused::App {
            expected: expect.app.to_owned(),
            found: manifest.app,
        });
    }
    if manifest.channel != expect.channel {
        return Err(Refused::Channel {
            expected: expect.channel,
            found: manifest.channel,
        });
    }
    if manifest.channel == Channel::Nightly
        && Nightly::of(&manifest.version).is_some_and(|n| n.is_ahead_of(expect.now))
    {
        return Err(Refused::Ahead {
            version: manifest.version,
        });
    }
    if let Some(seen) = expect.serial_seen
        && manifest.serial < seen
    {
        return Err(Refused::Replayed {
            serial: manifest.serial,
            seen,
        });
    }
    let target = manifest
        .targets
        .get(expect.target)
        .ok_or_else(|| Refused::NoTarget {
            target: expect.target.to_owned(),
        })?
        .clone();
    if target.size > expect.download_max {
        return Err(Refused::Oversized {
            size: target.size,
            max: expect.download_max,
        });
    }
    Ok(Verified {
        manifest,
        target,
        signer,
    })
}

/// The newest of manifests checked for one app, by version precedence; a tie goes to the stable one.
///
/// The beta channel reads both the beta and the stable manifest ([`Channel::manifests`]) and offers the newer, so a
/// beta user never stays behind stable.
#[must_use]
pub fn newest(verified: impl IntoIterator<Item = Verified>) -> Option<Verified> {
    verified.into_iter().max_by(|a, b| {
        a.manifest
            .version
            .cmp_precedence(&b.manifest.version)
            .then_with(|| b.manifest.channel.cmp(&a.manifest.channel))
    })
}

fn within(file: File, bytes: &[u8], max: Bytes) -> Result<(), Refused> {
    // a length past u64 is past any limit
    let len = Bytes(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    if len > max {
        return Err(Refused::TooLarge { file, len, max });
    }
    Ok(())
}

impl Channel {
    /// The manifests an app on this channel reads, its own first: beta reads stable too. Nightly reads only its own, so
    /// no update moves an app off the channel its user chose.
    #[must_use]
    pub fn manifests(self) -> &'static [Channel] {
        match self {
            Self::Stable => &[Self::Stable],
            Self::Beta => &[Self::Beta, Self::Stable],
            Self::Nightly => &[Self::Nightly],
        }
    }

    /// The channel's name, as in the manifest and its file name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
            Self::Nightly => "nightly",
        }
    }
}

impl Manifest {
    /// Reads and validates a manifest without its signature: for tools that write or sign manifests. An app reads
    /// with [`check`].
    ///
    /// # Errors
    ///
    /// [`Refused::TooLarge`], [`Refused::Parse`], [`Refused::Schema`] or [`Refused::Invalid`].
    pub fn parse(bytes: &[u8]) -> Result<Self, Refused> {
        within(File::Manifest, bytes, MANIFEST_MAX)?;
        let head: Head = serde_json::from_slice(bytes).map_err(Refused::Parse)?;
        if head.schema != SCHEMA {
            return Err(Refused::Schema { found: head.schema });
        }
        let manifest: Self = serde_json::from_slice(bytes).map_err(Refused::Parse)?;
        manifest.validate().map_err(Refused::Invalid)?;
        Ok(manifest)
    }

    /// The manifest as JSON of schema [`SCHEMA`], the bytes to sign.
    ///
    /// # Errors
    ///
    /// The first field value a reader would refuse.
    pub fn to_json(&self) -> Result<String, Invalid> {
        self.validate()?;
        let wire = Wire {
            schema: SCHEMA,
            manifest: self,
        };
        Ok(serde_json::to_string_pretty(&wire)
            .expect("a manifest has string keys and no failing serializer"))
    }

    fn validate(&self) -> Result<(), Invalid> {
        let app_ok = self
            .app
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'));
        if !(1..=64).contains(&self.app.len()) || !app_ok {
            return Err(Invalid::App);
        }
        let commit_hex = self
            .commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !(7..=64).contains(&self.commit.len()) || !commit_hex {
            return Err(Invalid::Commit);
        }
        if self.channel == Channel::Nightly {
            let nightly = Nightly::of(&self.version).ok_or(Invalid::Version(Channel::Nightly))?;
            if self.serial != nightly.serial() {
                return Err(Invalid::NightlySerial);
            }
        } else if Nightly::is_named_by(&self.version) {
            return Err(Invalid::Version(self.channel));
        }
        if self.notes_url.as_deref().is_some_and(|url| !url_ok(url)) {
            return Err(Invalid::NotesUrl);
        }
        if self.targets.is_empty() {
            return Err(Invalid::NoTargets);
        }
        for (name, target) in &self.targets {
            let name_ok = name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
            if name.is_empty() || !name_ok {
                return Err(Invalid::TargetName(name.clone()));
            }
            if !url_ok(&target.url) {
                return Err(Invalid::Url(name.clone()));
            }
            if target.size == Bytes(0) {
                return Err(Invalid::EmptyPayload(name.clone()));
            }
        }
        Ok(())
    }
}

fn url_ok(url: &str) -> bool {
    !url.is_empty()
        && url.len() <= URL_MAX
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl Verified {
    /// The manifest.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The entry of the app's target.
    #[must_use]
    pub fn target(&self) -> &Target {
        &self.target
    }

    /// Which key signed the manifest.
    #[must_use]
    pub fn signer(&self) -> Signer {
        self.signer
    }

    /// Whether the manifest's release is newer than `running`, by semver precedence (build metadata ignored).
    #[must_use]
    pub fn is_newer_than(&self, running: &Version) -> bool {
        self.manifest.version.cmp_precedence(running) == Ordering::Greater
    }

    /// The check of the target's download.
    #[must_use]
    pub fn payload_check(&self) -> PayloadCheck {
        PayloadCheck::new(&self.target)
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Manifest => "the manifest",
            Self::Signature => "the signature",
        })
    }
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::App => f.write_str("the app's name is not a lowercase name"),
            Self::Commit => f.write_str("the commit is not 7 to 64 lowercase hex digits"),
            Self::Version(Channel::Nightly) => {
                f.write_str("the version is not X.Y.Z-nightly.YYYYMMDD.N, as a nightly's is")
            }
            Self::Version(channel) => {
                write!(
                    f,
                    "a manifest of the {channel} channel names a nightly version"
                )
            }
            Self::NightlySerial => {
                f.write_str("the nightly's serial does not follow from its version")
            }
            Self::NoTargets => f.write_str("the manifest lists no target"),
            Self::TargetName(name) => write!(f, "the target name {name:?} is not a target triple"),
            Self::Url(name) => write!(f, "the URL of {name} is not a URL"),
            Self::EmptyPayload(name) => write!(f, "the payload of {name} is empty"),
            Self::NotesUrl => f.write_str("the notes URL is not a URL"),
        }
    }
}

impl std::error::Error for Invalid {}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { file, len, max } => write!(f, "{file} has {len}, more than {max}"),
            Self::Signature(_) => f.write_str("the manifest's signature is not valid"),
            Self::Parse(_) => f.write_str("the manifest is not readable"),
            Self::Schema { found } => write!(
                f,
                "the manifest is of schema {found}, this app reads {SCHEMA}"
            ),
            Self::Invalid(_) => f.write_str("the manifest holds an invalid value"),
            Self::App { expected, found } => {
                write!(f, "the manifest is for {found}, not {expected}")
            }
            Self::Channel { expected, found } => {
                write!(f, "the manifest is for {found}, not {expected}")
            }
            Self::Ahead { version } => {
                write!(f, "{version} is of a day still to come by this PC's clock")
            }
            Self::Replayed { serial, seen } => {
                write!(
                    f,
                    "the manifest's serial {serial} is older than the {seen} seen before"
                )
            }
            Self::NoTarget { target } => write!(f, "the release has no build for {target}"),
            Self::Oversized { size, max } => {
                write!(f, "the download has {size}, more than the {max} allowed")
            }
        }
    }
}

impl std::error::Error for Refused {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Signature(e) => Some(e),
            Self::Parse(e) => Some(e),
            Self::Invalid(e) => Some(e),
            Self::TooLarge { .. }
            | Self::Schema { .. }
            | Self::App { .. }
            | Self::Channel { .. }
            | Self::Ahead { .. }
            | Self::Replayed { .. }
            | Self::NoTarget { .. }
            | Self::Oversized { .. } => None,
        }
    }
}
