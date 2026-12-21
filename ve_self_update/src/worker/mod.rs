//! The updater's thread: it owns every file and network step, takes commands over a bounded channel and hands the
//! UI a fresh [`View`] after each change.

mod update;

pub use update::UpdateError;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use ve_release::layout::{Kept, Layout, LayoutError, ReleaseId, State};
use ve_release::manifest::Verified;
use ve_release::trial;
use ve_release::view::{Release, Running, Tone, UpdateState, Updates, View};

use crate::fetch::Fetch;
use crate::managed::Source;
use crate::record::{Record, RecordError};
use crate::schedule::Schedule;
use crate::settings::{Mode, Settings};

/// Why a build without release keys never checks, as the bar's menu says.
const NO_KEYS: &str = "This build carries no release keys, so it cannot check for updates.";

/// What the UI asks of the updater.
pub(crate) enum Command {
    /// Check for a newer release; `manual` when a person asked.
    Check { manual: bool },
    /// Download the release a check found.
    Download,
    /// Make this kept release the installed one.
    Switch(String),
    /// The running release passed its self-check.
    MarkGood,
    /// The running release failed its self-check, in these words.
    Fail(String),
    /// New settings.
    Settings(Box<Settings>),
}

/// What the updater's thread and the UI share.
pub(crate) struct Shared {
    view: Mutex<Arc<View>>,
    /// Set when the app drops its updater: the thread ends at its next look.
    pub(crate) stop: AtomicBool,
    notify: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    pub(crate) fn new(view: View, notify: Box<dyn Fn() + Send + Sync>) -> Self {
        Self {
            view: Mutex::new(Arc::new(view)),
            stop: AtomicBool::new(false),
            notify,
        }
    }

    /// The last view; the lock is held only for the clone of an `Arc`.
    pub(crate) fn view(&self) -> Arc<View> {
        Arc::clone(
            &self
                .view
                .lock()
                .expect("the view's lock is never held across a panic"),
        )
    }

    /// Replaces the view and tells the app.
    pub(crate) fn publish(&self, view: View) {
        *self
            .view
            .lock()
            .expect("the view's lock is never held across a panic") = Arc::new(view);
        (self.notify)();
    }

    /// Changes the view in place and tells the app.
    pub(crate) fn edit(&self, change: impl FnOnce(&mut View)) {
        let mut view = (*self.view()).clone();
        change(&mut view);
        self.publish(view);
    }
}

/// The updater of a managed install, run on its own thread.
pub(crate) struct Worker {
    layout: Layout,
    running: ReleaseId,
    source: Source,
    settings: Settings,
    fetch: Fetch,
    schedule: Schedule,
    shared: Arc<Shared>,
    /// What the check does now.
    state: UpdateState,
    /// The release a check found, waiting for a person's Download.
    available: Option<Verified>,
    /// What the record said after the last read or write.
    record: Record,
    /// The install's releases, as last read.
    installed: Option<String>,
    releases: Vec<Release>,
    /// Work under way.
    working: Option<String>,
    /// The fall back of the last start, shown for the whole session.
    fallback: Option<String>,
    /// What went wrong last, besides a check.
    problem: Option<String>,
}

impl Worker {
    pub(crate) fn new(
        layout: Layout,
        running: ReleaseId,
        source: Source,
        settings: Settings,
        shared: Arc<Shared>,
    ) -> Self {
        let schedule = Schedule::new(
            Instant::now(),
            settings.start_delay.duration(),
            settings.check_interval.duration(),
            settings.mode != Mode::Off && source.keys.is_some(),
        );
        Self {
            layout,
            running,
            source,
            fetch: Fetch::new(&settings),
            settings,
            schedule,
            shared,
            state: UpdateState::Idle,
            available: None,
            record: Record::default(),
            installed: None,
            releases: Vec::new(),
            working: None,
            fallback: None,
            problem: None,
        }
    }

    /// Runs until the app drops its updater: reads the install, then waits for a command or the next check.
    pub(crate) fn run(mut self, commands: &Receiver<Command>) {
        if !self.layout.state_path().is_file() {
            self.shared.publish(View {
                running: Running::Other(format!(
                    "{} is not installed by its installer (no {})",
                    self.running,
                    self.layout.state_path().display()
                )),
                ..View::default()
            });
            return;
        }
        match trial::take_fallback(&self.layout) {
            Ok(Some(f)) => {
                self.fallback = Some(format!(
                    "{} failed its trial ({}); {} runs instead.",
                    f.from, f.reason, f.to
                ));
            }
            Ok(None) => {}
            Err(e) => self.problem = Some(e.to_string()),
        }
        match Record::read(self.layout.root()) {
            Ok(record) => self.record = record,
            Err(e) => self.state = failed(&e),
        }
        self.reload();
        self.publish();
        while !self.shared.stop.load(Ordering::Relaxed) {
            let command = match self.schedule.wait(Instant::now()) {
                Some(wait) => match commands.recv_timeout(wait) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => Command::Check { manual: false },
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match commands.recv() {
                    Ok(command) => command,
                    Err(_) => return,
                },
            };
            if self.shared.stop.load(Ordering::Relaxed) {
                return;
            }
            self.handle(command);
            self.publish();
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Check { manual } => self.check(manual),
            Command::Download => {
                if let Some(verified) = self.available.take() {
                    self.install(&verified);
                }
            }
            Command::Switch(id) => self.switch(&id),
            Command::MarkGood => {
                match trial::mark_good(&self.layout, &self.running) {
                    Ok(()) => self.place_launcher(),
                    Err(e) => {
                        self.problem = Some(format!("This release could not be marked good: {e}"));
                    }
                }
                self.reload();
            }
            Command::Fail(why) => {
                match trial::fail(&self.layout, &self.running, &why) {
                    Ok(Some(f)) => {
                        self.problem = Some(format!(
                            "This release failed its self-check ({why}); the next start runs {}.",
                            f.to
                        ));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.problem = Some(format!("The failed self-check was not recorded: {e}"))
                    }
                }
                self.reload();
            }
            Command::Settings(settings) => {
                self.schedule.set(
                    Instant::now(),
                    settings.check_interval.duration(),
                    settings.mode != Mode::Off && self.source.keys.is_some(),
                );
                self.fetch = Fetch::new(&settings);
                self.settings = *settings;
            }
        }
    }

    /// Puts the running release's launcher in place, once that release is the good one: a launcher in the install's
    /// root (Windows) has no other way to a new version but the installer.
    fn place_launcher(&mut self) {
        let Some((launcher, file)) = &self.source.launcher else {
            return;
        };
        let placed = self.layout.state().and_then(|state| {
            if state.good.as_ref() != Some(&self.running) {
                return Ok(false);
            }
            self.layout.place_launcher(&self.running, file, launcher)
        });
        if let Err(e) = placed {
            self.problem = Some(format!("The launcher could not be updated: {e}"));
        }
    }

    fn switch(&mut self, id: &str) {
        let id = match ReleaseId::new(id) {
            Ok(id) => id,
            Err(bad) => {
                self.problem = Some(format!("{bad:?} is no kept release"));
                return;
            }
        };
        self.working = Some(format!("switching to {id}"));
        self.publish();
        self.problem = self
            .layout
            .switch(&id)
            .err()
            .map(|e| format!("The switch to {id} was refused: {e}"));
        self.working = None;
        self.reload();
    }

    /// Reads the install's state and releases again.
    fn reload(&mut self) {
        let read = self
            .layout
            .state()
            .map_err(LayoutError::from)
            .and_then(|state| Ok((self.layout.releases()?, state)));
        match read {
            Ok((kept, state)) => {
                self.installed = state.current.as_ref().map(|c| c.as_str().to_owned());
                self.releases = kept.iter().map(|k| release(k, &state)).collect();
            }
            Err(e) => self.problem = Some(format!("The install's state is unreadable: {e}")),
        }
    }

    /// The view as it stands, with the check in `state`.
    fn view(&self, state: UpdateState) -> View {
        let problem = match (&self.fallback, &self.problem) {
            (Some(a), Some(b)) => Some(format!("{a} {b}")),
            (a, b) => a.clone().or_else(|| b.clone()),
        };
        View {
            running: Running::Release(self.running.as_str().to_owned()),
            installed: self.installed.clone(),
            releases: self.releases.clone(),
            working: self.working.clone(),
            problem,
            updates: Some(Updates {
                channel: self.settings.channel,
                state,
                last_checked_unix: self.record.last_checked_unix,
                newest_seen: self.record.newest_seen.clone(),
                check: match (&self.source.keys, self.settings.mode) {
                    (None, _) => Err(NO_KEYS.to_owned()),
                    (Some(_), Mode::Off) => Err(
                        "Updates are off: set updates.mode in the settings to check.".to_owned(),
                    ),
                    (Some(_), Mode::Download | Mode::Notify) => Ok(()),
                },
                about: match self.source.keys {
                    None => NO_KEYS.to_owned(),
                    Some(_) => self.settings.about(),
                },
            }),
        }
    }

    fn publish(&self) {
        self.shared.publish(self.view(self.state.clone()));
    }
}

/// A failed check's state.
fn failed(e: &RecordError) -> UpdateState {
    UpdateState::Failed {
        reason: e.to_string(),
    }
}

/// Characters of a commit the bar shows.
const COMMIT_SHOWN: usize = 7;

/// A kept release as the bar shows it, with the trial's word on it.
fn release(kept: &Kept, state: &State) -> Release {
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

/// `t` in Unix seconds; `None` before 1970 or past `i64`.
pub(crate) fn unix(t: SystemTime) -> Option<i64> {
    let secs = t.duration_since(UNIX_EPOCH).ok()?.as_secs();
    i64::try_from(secs).ok()
}
