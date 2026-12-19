//! What `state.toml` and a release's `release.toml` hold.

use std::fmt;
use std::time::{Duration, SystemTime};

use crate::flat::Flat;

/// The schema of `state.toml` and `release.toml` this crate writes and reads.
pub const SCHEMA: u64 = 1;

/// Longest release id.
const ID_BYTES_MAX: usize = 64;

/// The name of a kept release, which is also its folder's name: `0.28.0-ef34aa1`, `0.28.0-ef34aa1-local2`.
///
/// Letters, digits and `. _ + -`, not starting with a dot, at most 64 bytes, so it is a safe folder name on every
/// system and never one of the crate's own hidden folders.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReleaseId(String);

impl ReleaseId {
    /// Checks `id`.
    ///
    /// # Errors
    ///
    /// The id back, when it breaks the rules above.
    pub fn new(id: &str) -> Result<Self, String> {
        let chars_ok = id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b));
        if id.is_empty() || id.len() > ID_BYTES_MAX || id.starts_with('.') || !chars_ok {
            return Err(id.to_owned());
        }
        Ok(Self(id.to_owned()))
    }

    /// The id of a release of `version` built from `commit`: `0.28.0-ef34aa1`, the commit cut to 7 characters.
    ///
    /// # Errors
    ///
    /// The id back, when the version or commit holds characters an id may not.
    pub fn of(version: &str, commit: Option<&str>) -> Result<Self, String> {
        match commit {
            Some(c) => Self::new(&format!("{version}-{}", c.get(..COMMIT_SHOWN).unwrap_or(c))),
            None => Self::new(version),
        }
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Characters of a commit an id keeps.
const COMMIT_SHOWN: usize = 7;

impl fmt::Display for ReleaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The install's state: which release a start runs, which is on trial, which proved itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The release a start runs; `None` before the first install.
    pub current: Option<ReleaseId>,
    /// The last release that proved itself: the one a failed trial goes back to.
    pub good: Option<ReleaseId>,
    /// The release on trial, always the current one while set.
    pub trial: Option<ReleaseId>,
    /// Starts of the release on trial so far.
    pub trial_starts: u32,
    /// Releases that failed their trial here, oldest first.
    pub failed: Vec<ReleaseId>,
    /// The last fall back to the good release, until the app has shown it.
    pub fallback: Option<Fallback>,
    /// The name of the last crash note, until the app has shown it (see [`crate::crash`]).
    pub crash: Option<String>,
}

/// A start that went back to the good release, as the update bar says it once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fallback {
    /// The release that failed.
    pub from: ReleaseId,
    /// The release started instead.
    pub to: ReleaseId,
    /// Why, in words.
    pub reason: String,
}

/// Most failed releases `state.toml` remembers.
const FAILED_MAX: usize = 16;

impl State {
    pub(crate) fn from_flat(flat: &Flat) -> Result<Self, &'static str> {
        check_schema(flat)?;
        let id = |key| -> Result<Option<ReleaseId>, &'static str> {
            flat.str(key)?
                .map(|s| ReleaseId::new(s).map_err(|_| "a malformed release id"))
                .transpose()
        };
        let fallback = match (id("fallback_from")?, id("fallback_to")?) {
            (Some(from), Some(to)) => Some(Fallback {
                from,
                to,
                reason: flat.str("fallback_reason")?.unwrap_or_default().to_owned(),
            }),
            _ => None,
        };
        let failed = flat
            .list("failed")?
            .iter()
            .map(|s| ReleaseId::new(s).map_err(|_| "a malformed release id"))
            .collect::<Result<_, _>>()?;
        let state = Self {
            current: id("current")?,
            good: id("good")?,
            trial: id("trial")?,
            trial_starts: u32::try_from(flat.int("trial_starts")?.unwrap_or(0))
                .map_err(|_| "too many trial starts")?,
            failed,
            fallback,
            crash: flat
                .str("crash")?
                .map(|s| {
                    ReleaseId::new(s)
                        .map(|n| n.0)
                        .map_err(|_| "a malformed crash note name")
                })
                .transpose()?,
        };
        if state.trial.is_some() && state.trial != state.current {
            return Err("a release on trial that is not the current one");
        }
        Ok(state)
    }

    pub(crate) fn to_flat(&self) -> Flat {
        let mut flat = Flat::default();
        flat.set_int("schema", SCHEMA);
        let id = |id: &Option<ReleaseId>| id.as_ref().map(ReleaseId::as_str).map(str::to_owned);
        flat.set_str("current", id(&self.current).as_deref());
        flat.set_str("good", id(&self.good).as_deref());
        flat.set_str("trial", id(&self.trial).as_deref());
        if self.trial.is_some() {
            flat.set_int("trial_starts", u64::from(self.trial_starts));
        }
        let skip = self.failed.len().saturating_sub(FAILED_MAX);
        flat.set_list(
            "failed",
            self.failed.iter().skip(skip).map(|f| f.0.clone()).collect(),
        );
        if let Some(f) = &self.fallback {
            flat.set_str("fallback_from", Some(f.from.as_str()));
            flat.set_str("fallback_to", Some(f.to.as_str()));
            flat.set_str("fallback_reason", Some(&f.reason));
        }
        flat.set_str("crash", self.crash.as_deref());
        flat
    }
}

/// Where a release came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A published release, from the manifest with this serial.
    Manifest {
        /// The manifest's serial.
        serial: u64,
    },
    /// A build added on this machine, not published.
    Local,
    /// The release a person installed by hand, such as from a downloaded archive.
    Installer,
}

/// The header of `release.toml`.
const RELEASE_HEADER: &str =
    "This release, as ve_release added it. The folder is never changed after.";

/// What a release folder's `release.toml` says about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// The version, such as `0.28.0`.
    pub version: String,
    /// The full git commit, where known.
    pub commit: Option<String>,
    /// Where it came from.
    pub source: Source,
    /// When it was added here.
    pub installed: SystemTime,
}

impl ReleaseInfo {
    pub(crate) fn from_flat(flat: &Flat) -> Result<Self, &'static str> {
        check_schema(flat)?;
        let source = match flat.str("source")? {
            Some("manifest") => Source::Manifest {
                serial: flat
                    .int("serial")?
                    .ok_or("a manifest source without serial")?,
            },
            Some("local") => Source::Local,
            Some("installer") => Source::Installer,
            _ => return Err("no known source"),
        };
        Ok(Self {
            version: flat.str("version")?.ok_or("no version")?.to_owned(),
            commit: flat.str("commit")?.map(str::to_owned),
            source,
            installed: SystemTime::UNIX_EPOCH
                + Duration::from_secs(flat.int("installed")?.unwrap_or(0)),
        })
    }

    /// The text of a `release.toml` that says this.
    pub fn to_toml(&self) -> String {
        self.to_flat().render(RELEASE_HEADER)
    }

    pub(crate) fn to_flat(&self) -> Flat {
        let mut flat = Flat::default();
        flat.set_int("schema", SCHEMA);
        flat.set_str("version", Some(&self.version));
        flat.set_str("commit", self.commit.as_deref());
        let source = match self.source {
            Source::Manifest { serial } => {
                flat.set_int("serial", serial);
                "manifest"
            }
            Source::Local => "local",
            Source::Installer => "installer",
        };
        flat.set_str("source", Some(source));
        let secs = self
            .installed
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        flat.set_int("installed", secs);
        flat
    }
}

fn check_schema(flat: &Flat) -> Result<(), &'static str> {
    match flat.int("schema")? {
        Some(SCHEMA) => Ok(()),
        Some(_) => Err("a schema this version does not know"),
        None => Err("no schema"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> ReleaseId {
        ReleaseId::new(s).expect("a test id")
    }

    #[test]
    fn ids_are_safe_folder_names() {
        assert!(ReleaseId::new("0.28.0-ef34aa1-local2").is_ok());
        assert!(ReleaseId::new("1.0.0-beta.1+b").is_ok());
        for bad in [
            "",
            ".staging-0",
            "..",
            "a/b",
            "a\\b",
            "a b",
            "\u{e9}",
            &"x".repeat(65),
        ] {
            assert!(ReleaseId::new(bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            ReleaseId::of("0.28.0", Some("ef34aa1d2c")).map(|i| i.0),
            Ok("0.28.0-ef34aa1".to_owned())
        );
        assert_eq!(
            ReleaseId::of("0.28.0", Some("ab")).map(|i| i.0),
            Ok("0.28.0-ab".to_owned())
        );
        assert_eq!(
            ReleaseId::of("0.28.0", None).map(|i| i.0),
            Ok("0.28.0".to_owned())
        );
        assert!(ReleaseId::of("../x", None).is_err());
    }

    #[test]
    fn state_round_trips_and_keeps_failed_short() {
        let state = State {
            current: Some(id("b")),
            good: Some(id("a")),
            trial: Some(id("b")),
            trial_starts: 1,
            failed: (0..20).map(|i| id(&format!("f{i}"))).collect(),
            fallback: Some(Fallback {
                from: id("c"),
                to: id("a"),
                reason: "crashed \"twice\"".to_owned(),
            }),
            crash: Some("000000000000001-b".to_owned()),
        };
        let back = State::from_flat(&Flat::parse(&state.to_flat().render("")).expect("parses"))
            .expect("a state");
        assert_eq!(back.failed.len(), FAILED_MAX);
        assert_eq!(
            back.failed.first(),
            Some(&id("f4")),
            "the oldest are dropped"
        );
        assert_eq!(
            State {
                failed: state.failed[4..].to_vec(),
                ..state
            },
            back
        );
    }

    #[test]
    fn a_state_with_a_stray_trial_or_schema_is_refused() {
        let flat = Flat::parse("schema = 1\ncurrent = \"a\"\ntrial = \"b\"\n").expect("parses");
        assert!(State::from_flat(&flat).is_err());
        let flat = Flat::parse("schema = 2\n").expect("parses");
        assert!(State::from_flat(&flat).is_err());
        let flat = Flat::parse("schema = 1\ncurrent = \"../x\"\n").expect("parses");
        assert!(State::from_flat(&flat).is_err());
        let flat = Flat::parse("schema = 1\nfuture_key = \"kept\"\n").expect("parses");
        assert_eq!(
            State::from_flat(&flat),
            Ok(State::default()),
            "unknown keys are ignored"
        );
    }

    #[test]
    fn release_info_round_trips() {
        for source in [
            Source::Manifest { serial: 7 },
            Source::Local,
            Source::Installer,
        ] {
            let info = ReleaseInfo {
                version: "0.28.0".to_owned(),
                commit: Some("ef34aa1d".to_owned()),
                source,
                installed: SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_659_787),
            };
            let flat = Flat::parse(&info.to_flat().render("")).expect("parses");
            assert_eq!(ReleaseInfo::from_flat(&flat), Ok(info));
        }
    }
}
