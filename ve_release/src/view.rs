//! What an update bar shows of an install, as its installer tells it.

use std::path::PathBuf;
use std::sync::Arc;

use crate::manifest::{Channel, Version};

/// The installer behind an app: which release runs, which is installed, which are kept, and how to switch.
///
/// Every method is called from the UI thread each frame, so none may block: [`Releases::view`] hands out the last
/// snapshot, and [`Releases::switch`] only starts the work, whose progress and outcome show in later views.
pub trait Releases {
    /// The last snapshot of the releases.
    fn view(&self) -> Arc<View>;

    /// Starts switching the installed release to `id`, one of the view's [`Release::id`].
    fn switch(&self, id: &str);

    /// The program Restart starts: the installed one, never the running file (which is the old release).
    fn program(&self) -> Result<PathBuf, String>;

    /// Starts a check for a newer release now, where the installer has an update check ([`View::updates`]).
    fn check(&self) {}

    /// Starts the download of the newest release now, or goes on with a paused one; checks first where no check has
    /// found it yet.
    fn download(&self) {}

    /// Pauses the running download; what arrived is kept, and no download starts by itself until
    /// [`Releases::download`].
    fn pause(&self) {}

    /// Ends the hold of [`Updates::held`]: newer releases are installed by themselves again, from the newest on.
    fn follow(&self) {}
}

/// The releases at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// What this process runs.
    pub running: Running,
    /// The [`Release::id`] of the installed release, the one a start runs; `None`: nothing is installed.
    pub installed: Option<String>,
    /// Every kept release, newest first; the running and the installed one among them.
    pub releases: Vec<Release>,
    /// Work under way, such as "switching to 0.4.1".
    pub working: Option<String>,
    /// What went wrong last: a switch refused, the installer's state unreadable, a new release that failed its
    /// trial.
    pub problem: Option<String>,
    /// The installer's own update check; `None` where it has none.
    pub updates: Option<Updates>,
}

/// The installer's own update check: what it does now and what it saw last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Updates {
    /// The channel the check reads, shown after the version in the top bar's badge (CHR-60).
    pub channel: Channel,
    /// What the check does now.
    pub state: UpdateState,
    /// When the last check ended, in Unix seconds.
    pub last_checked_unix: Option<i64>,
    /// The newest release a check saw, such as `0.28.0`.
    pub newest_seen: Option<String>,
    /// The newest release seen, while it is newer than the installed one, and what happens to it.
    pub newest: Option<Newest>,
    /// The [`Release::id`] a person switched to: no download moves the install away from it by itself. `None`: a
    /// newer release is installed as it comes.
    pub held: Option<String>,
    /// `Ok`: "Check for updates" may be clicked; `Err`: why not, and what would allow it.
    pub check: Result<(), String>,
    /// What a check does and sends, for the menu: "Checks the stable channel once a day; sends one request and
    /// nothing else."
    pub about: String,
}

impl Updates {
    /// Whether a check or download runs, so another may not start.
    pub fn busy(&self) -> bool {
        matches!(
            self.state,
            UpdateState::Checking { .. }
                | UpdateState::Downloading { .. }
                | UpdateState::Verifying { .. }
        )
    }
}

/// The newest release, not installed yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newest {
    /// Its version.
    pub version: String,
    /// What happens to it while [`Updates::state`] does not speak of it.
    pub fate: Fate,
}

/// What happens to a newer release that is not downloading now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It downloads by itself at this time, in Unix seconds.
    DownloadsAt(i64),
    /// It waits for a person to ask for its download.
    Waits,
    /// It is kept under this [`Release::id`]: a switch installs it.
    Ready(String),
    /// It failed its trial here and is not fetched again.
    FailedTrial,
}

/// How a download goes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Line {
    /// Too early to tell a speed.
    #[default]
    Starting,
    /// Bytes arrive.
    Moving {
        /// Bytes per second over the last seconds.
        bytes_per_s: u64,
        /// The time left at that speed, in seconds.
        left_s: u64,
    },
    /// Nothing has arrived since this time, in Unix seconds.
    Stalled(i64),
    /// The connection failed; what arrived is kept.
    Retrying {
        /// When it goes on, in Unix seconds.
        at_unix: i64,
        /// Why the last try failed.
        reason: String,
    },
}

/// What an update check does now, as Zed's update states.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateState {
    /// Nothing under way and nothing to say.
    #[default]
    Idle,
    /// Asking for the newest release; `manual` when a person asked, the only time the bar shows it.
    Checking {
        /// A person asked for this check.
        manual: bool,
    },
    /// The running or installed release is the newest; `manual` when a person asked.
    UpToDate {
        /// A person asked for this check.
        manual: bool,
    },
    /// A newer release waits for a person to ask for its download.
    Available {
        /// Its version.
        version: String,
        /// Its download size in bytes.
        size: u64,
    },
    /// Downloading a newer release.
    Downloading {
        /// Its version.
        version: String,
        /// Bytes received.
        done: u64,
        /// Bytes in all.
        total: u64,
        /// Its speed, or why nothing arrives.
        line: Line,
    },
    /// A person paused the download; what arrived is kept, across restarts too.
    Paused {
        /// Its version.
        version: String,
        /// Bytes received.
        done: u64,
        /// Bytes in all.
        total: u64,
    },
    /// Checking and unpacking the downloaded release.
    Verifying {
        /// Its version.
        version: String,
    },
    /// The last check or download failed; what runs and what is installed stay as they were.
    Failed {
        /// Why, in words.
        reason: String,
    },
}

impl View {
    /// The release with `id`.
    pub fn release(&self, id: &str) -> Option<&Release> {
        self.releases.iter().find(|r| r.id == id)
    }

    /// The installed release, when it is not the one running: what Restart would start.
    pub fn newer(&self) -> Option<&Release> {
        let installed = self.installed.as_deref()?;
        match &self.running {
            Running::Release(id) if id == installed => None,
            _ => self.release(installed),
        }
    }

    /// Whether the installed release is an older one than the running: a person went back.
    pub fn went_back(&self) -> bool {
        let version = |r: &Release| Version::parse(&r.version).ok();
        let Running::Release(running) = &self.running else {
            return false;
        };
        self.release(running)
            .and_then(version)
            .zip(self.newer().and_then(version))
            .is_some_and(|(running, installed)| installed.cmp_precedence(&running).is_lt())
    }
}

/// What this process runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Running {
    /// One of the kept releases, by [`Release::id`].
    Release(String),
    /// A build the installer does not keep (a development build): what it is.
    Other(String),
}

impl Default for Running {
    fn default() -> Self {
        Self::Other("not known yet".to_owned())
    }
}

/// One kept release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The key the installer switches by.
    pub id: String,
    /// The version, such as `0.4.2`.
    pub version: String,
    /// The short git commit, where the release records one.
    pub commit: Option<String>,
    /// The build's own id (a linker build id), shown short where no commit is recorded.
    pub build: Option<String>,
    /// When it was installed, in Unix seconds.
    pub installed_unix: Option<i64>,
    /// The installer's word on it: "proved itself here", "failed its check: ...".
    pub note: Option<String>,
    /// The colour of that word.
    pub tone: Tone,
    /// `Ok`: "Switch to this one" may be clicked; `Err`: why not, and what would allow it.
    pub switch: Result<(), String>,
}

impl Release {
    /// `0.4.2 (a1b2c3d)`, or `0.4.2 (build 3f9a1c0e)` without a commit.
    pub fn label(&self) -> String {
        match (&self.commit, &self.build) {
            (Some(c), _) => format!("{} ({c})", self.version),
            (None, Some(b)) => format!("{} (build {})", self.version, short(b)),
            (None, None) => self.version.clone(),
        }
    }
}

/// How many characters of a build id the bar shows.
const BUILD_SHOWN: usize = 8;

fn short(id: &str) -> &str {
    id.char_indices()
        .nth(BUILD_SHOWN)
        .map_or(id, |(at, _)| &id[..at])
}

/// The colour of a release's note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Proved itself.
    Good,
    /// Failed; the installer will not take it back by itself.
    Bad,
    /// No verdict.
    #[default]
    Neutral,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(id: &str) -> Release {
        Release {
            id: id.to_owned(),
            version: "0.4.2".to_owned(),
            commit: None,
            build: Some("3f9a1c0e5b7d".to_owned()),
            installed_unix: None,
            note: None,
            tone: Tone::Neutral,
            switch: Ok(()),
        }
    }

    #[test]
    fn newer_is_the_installed_release_when_another_runs() {
        let mut v = View {
            running: Running::Release("a".to_owned()),
            installed: Some("a".to_owned()),
            releases: vec![release("b"), release("a")],
            ..View::default()
        };
        assert_eq!(v.newer(), None, "the installed one runs");
        v.installed = Some("b".to_owned());
        assert_eq!(v.newer().map(|r| r.id.as_str()), Some("b"));
        v.running = Running::Other("a development build".to_owned());
        assert_eq!(v.newer().map(|r| r.id.as_str()), Some("b"));
        v.installed = None;
        assert_eq!(
            v.newer(),
            None,
            "nothing installed: nothing to restart into"
        );
    }

    #[test]
    fn only_an_older_installed_release_is_a_way_back() {
        let mut older = release("a");
        older.version = "0.4.1".to_owned();
        let mut v = View {
            running: Running::Release("b".to_owned()),
            installed: Some("a".to_owned()),
            releases: vec![release("b"), older],
            ..View::default()
        };
        assert!(v.went_back());
        v.running = Running::Release("a".to_owned());
        assert!(!v.went_back(), "the installed one runs");
        v.installed = Some("b".to_owned());
        assert!(!v.went_back(), "a newer one is installed");
    }

    #[test]
    fn label_prefers_the_commit_and_cuts_the_build_id() {
        let mut r = release("a");
        assert_eq!(r.label(), "0.4.2 (build 3f9a1c0e)");
        r.commit = Some("a1b2c3d".to_owned());
        assert_eq!(r.label(), "0.4.2 (a1b2c3d)");
        r.commit = None;
        r.build = None;
        assert_eq!(r.label(), "0.4.2");
    }
}
