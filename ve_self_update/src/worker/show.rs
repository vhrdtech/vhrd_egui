//! What the updater shows: its state as the bar's [`View`].

use ve_release::layout::Source as From;
use ve_release::layout::{Kept, ReleaseId, State};
use ve_release::manifest::Version;
use ve_release::view::{Fate, Newest, Release, Running, Tone, Updates, View};

use super::{Worker, unix};
use crate::settings::{ChannelFrom, Mode};

/// Why a build without release keys never checks, as the bar's menu says.
const NO_KEYS: &str = "This build carries no release keys, so it cannot check for updates.";

/// Why a build without the nightly key never checks on that channel.
const NO_NIGHTLY: &str =
    "This build has no nightly channel: choose another channel to get updates.";

impl Worker {
    /// Shows the updater as it stands.
    pub(super) fn publish(&self) {
        self.shared.publish(self.view());
    }

    fn view(&self) -> View {
        let problem = match (&self.fallback, &self.problem) {
            (Some(a), Some(b)) => Some(format!("{a} {b}")),
            (a, b) => a.clone().or_else(|| b.clone()),
        };
        View {
            running: Running::Release(self.running.as_str().to_owned()),
            installed: self.installed.clone(),
            releases: self.releases.clone(),
            working: None,
            problem,
            updates: Some(Updates {
                channel: self.settings.channel,
                state: self.state.clone(),
                last_checked_unix: self.record.last_checked_unix,
                newest_seen: self.record.newest_seen.clone(),
                newest: self.newest().map(|(version, fate)| Newest {
                    version: version.to_string(),
                    fate,
                }),
                held: self.choice.release.clone(),
                check: match (self.keys(), self.settings.mode) {
                    (None, _) => Err(self.why_no_keys().to_owned()),
                    (Some(_), Mode::Off) => Err(
                        "Updates are off: set updates.mode in the settings to check.".to_owned(),
                    ),
                    (Some(_), Mode::Download | Mode::Notify) => Ok(()),
                },
                about: match self.keys() {
                    None => self.why_no_keys().to_owned(),
                    Some(_) => self.about(),
                },
            }),
        }
    }

    /// What a check does, and why the install follows another channel than the settings name.
    fn about(&self) -> String {
        let about = self.settings.about();
        let follows = self.settings.channel;
        match self.asked() {
            None if self.named.1 == ChannelFrom::Elsewhere => format!(
                "{about} The channel {} is in no settings file, so this install stays on {follows} until one names \
                 another channel.",
                self.named.0
            ),
            None => format!(
                "{about} The channel in the settings could not be read, so this install stays on {follows}."
            ),
            Some(asked) if asked != follows => format!(
                "{about} The settings say {asked}, but a release of {follows} was installed by hand, so this install \
                 follows {follows} until you choose another channel."
            ),
            Some(_) => about,
        }
    }

    /// Why the channel has no keys.
    fn why_no_keys(&self) -> &'static str {
        match self.source.keys {
            None => NO_KEYS,
            Some(_) => NO_NIGHTLY,
        }
    }

    /// The newest release seen, while it [supersedes](Self::supersedes) the installed one, and what happens to it.
    pub(super) fn newest(&self) -> Option<(Version, Fate)> {
        let seen = self.record.newest_seen.as_deref()?;
        let version = Version::parse(seen).ok()?;
        let installed = self.version_of(self.installed.as_deref()?)?;
        if !self.supersedes(&version, &installed) {
            return None;
        }
        let kept = self.kept.iter().find(
            |k| matches!(&k.info, Ok(info) if info.version == seen && info.source != From::Local),
        );
        let fate = if self.has_failed(seen) {
            Fate::FailedTrial
        } else if let Some(k) = kept {
            Fate::Ready(k.id.as_str().to_owned())
        } else {
            match self.next_check_unix {
                Some(at) if self.settings.mode == Mode::Download && !self.choice.paused => {
                    Fate::DownloadsAt(at)
                }
                _ => Fate::Waits,
            }
        };
        Some((version, fate))
    }
}

/// Characters of a commit the bar shows.
const COMMIT_SHOWN: usize = 7;

/// A kept release as the bar shows it, with the trial's word on it.
pub(super) fn release(kept: &Kept, state: &State) -> Release {
    let id = kept.id.as_str().to_owned();
    match &kept.info {
        Ok(info) => {
            let is = |r: &Option<ReleaseId>| r.as_ref() == Some(&kept.id);
            let (note, tone) = if state.failed.contains(&kept.id) {
                (Some("failed its trial here"), Tone::Bad)
            } else if is(&state.good) {
                (Some("proved itself here"), Tone::Good)
            } else if is(&state.trial) {
                (Some("on trial"), Tone::Neutral)
            } else {
                (None, Tone::Neutral)
            };
            Release {
                id,
                version: info.version.clone(),
                commit: info
                    .commit
                    .as_deref()
                    .map(|c| c.get(..COMMIT_SHOWN).unwrap_or(c).to_owned()),
                build: None,
                installed_unix: unix(info.installed),
                note: note.map(str::to_owned),
                tone,
                switch: Ok(()),
            }
        }
        Err(e) => Release {
            version: id.clone(),
            id,
            commit: None,
            build: None,
            installed_unix: None,
            note: Some(format!("unreadable: {e}")),
            tone: Tone::Bad,
            switch: Err(format!(
                "Its {} is unreadable: {e}",
                ve_release::layout::RELEASE_TOML
            )),
        },
    }
}
