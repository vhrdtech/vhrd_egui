//! The updater's thread: it takes commands over a bounded channel, owns the install's files and hands the UI a fresh
//! [`View`] after each change. It never waits for the network: a check and a download each run on a thread of their
//! own ([`update`]) and report over the same channel, so a command is handled at once whatever the line does.

mod part;
mod show;
mod update;

pub use update::UpdateError;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ve_release::layout::{Kept, Layout, LayoutError, ReleaseId, Source as From};
use ve_release::manifest::{Channel, Keys, Nightly, Verified, Version};
use ve_release::trial;
use ve_release::view::{Fate, Line, Release, Running, UpdateState, View};

use crate::choice::Choice;
use crate::fetch::DownloadError;
use crate::managed::Source;
use crate::pace::Pace;
use crate::record::Record;
use crate::schedule::Schedule;
use crate::settings::{ChannelFrom, Mode, Settings};
use crate::stored::Stored;
use update::{Found, Job, Work, release_id};

/// Bytes a download must gain before its tries are counted anew.
const RETRIES_ANEW: u64 = 1 << 20;

/// What the UI asks of the updater.
pub(crate) enum Command {
    /// Check for a newer release; `manual` when a person asked.
    Check { manual: bool },
    /// Download the newest release, or go on with it.
    Download,
    /// Pause the download.
    Pause,
    /// Make this kept release the installed one.
    Switch(String),
    /// Install newer releases by itself again, after a switch to an older one.
    Follow,
    /// The running release passed its self-check.
    MarkGood,
    /// The running release failed its self-check, in these words.
    Fail(String),
    /// New settings.
    Settings(Box<Settings>),
}

/// What wakes the updater's thread.
pub(crate) enum Event {
    /// The UI asks.
    Ask(Command),
    /// The app dropped its updater.
    Quit,
    /// A check ended.
    Checked(Box<Result<Found, UpdateError>>),
    /// Bytes of the download arrived, or it is being unpacked now.
    Arrived,
    /// The download's thread ended: this release is kept now, or why not.
    Added(Result<ReleaseId, UpdateError>),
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

    /// Replaces the view and tells the app, if anything in it changed.
    pub(crate) fn publish(&self, view: View) {
        if *self.view() == view {
            return;
        }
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

/// The wait before a broken download goes on by itself.
struct Retry {
    at: Instant,
    at_unix: i64,
    reason: String,
}

/// The download a person or the mode wants, from its start to the added release.
struct Wanted {
    pace: Pace,
    /// Since when nothing arrives, in Unix seconds.
    stalled: Option<i64>,
    retry: Option<Retry>,
    /// Tries since the download last gained [`RETRIES_ANEW`].
    retries: u32,
    /// Bytes received when the tries were counted anew.
    counted_at: u64,
}

/// A check that runs.
struct Checking {
    /// Its answer no longer counts, such as after a change of the channel: check again.
    stale: bool,
    manual: bool,
}

/// The updater of a managed install, run on its own thread.
pub(crate) struct Worker {
    layout: Layout,
    running: ReleaseId,
    source: Arc<Source>,
    /// With the channel the install follows, which [`Self::follow_channel`] finds.
    settings: Settings,
    /// The channel of the settings, and what it comes from.
    named: (Channel, ChannelFrom),
    schedule: Schedule,
    /// When the next check is due, in Unix seconds.
    next_check_unix: Option<i64>,
    shared: Arc<Shared>,
    /// For the threads of a check and a download.
    events: SyncSender<Event>,
    /// What the check or download does now.
    state: UpdateState,
    checking: Option<Checking>,
    /// A person asked for the download of what the running check finds.
    then_download: bool,
    /// The release the last check found, until it is added.
    found: Option<Verified>,
    /// Set while [`Self::found`] is to be downloaded.
    wanted: Option<Wanted>,
    /// The download's thread, which outlives a pause until its read returns.
    job: Option<(ReleaseId, Job)>,
    /// What the record said after the last read or write.
    record: Record,
    /// What the person chose, as last read or written.
    choice: Choice,
    /// The choice's file did not read: it stays as it is until the person chooses again.
    choice_unread: bool,
    /// The install's releases, as last read.
    installed: Option<String>,
    good: Option<String>,
    kept: Vec<Kept>,
    failed: Vec<ReleaseId>,
    releases: Vec<Release>,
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
        events: SyncSender<Event>,
    ) -> Self {
        let schedule = Schedule::new(
            Instant::now(),
            settings.start_delay.duration(),
            settings.check_interval.duration(),
            settings.mode != Mode::Off && keys_for(&source, settings.channel).is_some(),
        );
        let mut worker = Self {
            layout,
            running,
            source: Arc::new(source),
            named: (settings.channel, settings.channel_from),
            settings,
            schedule,
            next_check_unix: None,
            shared,
            events,
            state: UpdateState::Idle,
            checking: None,
            then_download: false,
            found: None,
            wanted: None,
            job: None,
            record: Record::default(),
            choice: Choice::default(),
            choice_unread: false,
            installed: None,
            good: None,
            kept: Vec::new(),
            failed: Vec::new(),
            releases: Vec::new(),
            fallback: None,
            problem: None,
        };
        worker.plan();
        worker
    }

    /// Runs until the app drops its updater: reads the install, then waits for an event or the next thing due.
    pub(crate) fn run(mut self, events: &Receiver<Event>) {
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
        self.reload();
        self.reschedule();
        self.read_record();
        self.publish();
        while !self.shared.stop.load(Ordering::Relaxed) {
            let event = match self.next_due(Instant::now()) {
                Some(wait) => events.recv_timeout(wait),
                None => events.recv().map_err(RecvTimeoutError::from),
            };
            if self.shared.stop.load(Ordering::Relaxed) {
                return;
            }
            match event {
                Ok(event) => self.handle(event),
                Err(RecvTimeoutError::Timeout) => self.due(Instant::now()),
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.publish();
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Ask(command) => self.command(command),
            Event::Quit => {}
            Event::Checked(answer) => self.checked(*answer),
            Event::Arrived => {
                if let Some((_, job)) = &self.job {
                    job.meter.waiting.store(false, Ordering::Release);
                }
                self.arrived(Instant::now());
            }
            Event::Added(answer) => self.added(answer),
        }
    }

    /// How long until something is due at `now`: the next check, the next try, the word that the line stalls.
    fn next_due(&self, now: Instant) -> Option<Duration> {
        let retry = self.retry().map(|r| r.at.saturating_duration_since(now));
        let stall = self
            .wanted
            .as_ref()
            .filter(|w| w.retry.is_none() && w.stalled.is_none() && self.fetching() == Some(true))
            .map(|w| w.pace.stalls_in(now));
        [self.schedule.wait(now), retry, stall]
            .into_iter()
            .flatten()
            .min()
    }

    fn due(&mut self, now: Instant) {
        if self.retry().is_some_and(|r| r.at <= now) {
            self.go();
        }
        if self.schedule.wait(now) == Some(Duration::ZERO) {
            self.check(false);
        }
        self.arrived(now);
    }

    fn retry(&self) -> Option<&Retry> {
        self.wanted.as_ref()?.retry.as_ref()
    }

    /// The download's thread, when it works on the release found and not on one let go of.
    fn job(&self) -> Option<&Job> {
        let (its, job) = self.job.as_ref()?;
        (release_id(self.found.as_ref()?).ok()? == *its).then_some(job)
    }

    /// Whether the download's thread still fetches; `None` without one.
    fn fetching(&self) -> Option<bool> {
        Some(!self.job()?.meter.unpacking.load(Ordering::Relaxed))
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Check { manual } => self.check(manual),
            Command::Download => self.download(),
            Command::Pause => self.pause(),
            Command::Switch(id) => self.switch(&id),
            Command::Follow => self.follow(),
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
            Command::Settings(settings) => self.set(*settings),
        }
    }

    /// New settings. Off ends a check and a download, which keeps what arrived; another channel ends them too and
    /// checks that channel at once; Download starts the download that waits for a click. A download that runs goes
    /// on under Notify, and takes the other settings at its next try.
    fn set(&mut self, settings: Settings) {
        self.named = (settings.channel, settings.channel_from);
        let before = std::mem::replace(&mut self.settings, settings);
        self.follow_channel();
        self.reschedule();
        let off = self.settings.mode == Mode::Off;
        let channel = self.settings.channel != before.channel;
        // to or from nightly nothing seen before counts, so the way there does not wait for the next check
        let kind = channel && [before.channel, self.settings.channel].contains(&Channel::Nightly);
        if off || kind || (channel && (self.checking.is_some() || self.found.is_some())) {
            self.let_go();
            self.found = None;
            self.then_download = false;
            self.state = UpdateState::Idle;
            if kind {
                self.read_record();
            }
            match &mut self.checking {
                Some(checking) => checking.stale = true,
                None => self.check(false),
            }
        } else if self.settings.mode == Mode::Download
            && before.mode != Mode::Download
            && self.found.is_some()
            && self.wanted.is_none()
            && self.checking.is_none()
            && !self.choice.paused
        {
            self.go();
        }
    }

    /// Plans the next check by the settings.
    fn reschedule(&mut self) {
        self.schedule.set(
            Instant::now(),
            self.settings.check_interval.duration(),
            self.settings.mode != Mode::Off && self.keys().is_some(),
        );
        self.plan();
    }

    /// The channel the settings ask for. `None` when they did not read, or when they would take the install off nightly
    /// without a file that says so; a nightly a person switched to for a look follows the settings all the same.
    fn asked(&self) -> Option<Channel> {
        let (channel, from) = self.named;
        let installed = self.installed.as_deref().and_then(|i| self.version_of(i));
        // an unreadable choice holds the install, which is no switch of a person
        let follows_updates = self.choice.release.is_none() || self.choice_unread;
        let on_nightly = self.choice.channel == Some(Channel::Nightly)
            || (follows_updates && installed.is_some_and(|v| is_nightly(&v)));
        let counts = match from {
            ChannelFrom::File => true,
            ChannelFrom::Elsewhere => channel == Channel::Nightly || !on_nightly,
            ChannelFrom::Unread => false,
        };
        counts.then_some(channel)
    }

    /// Finds the channel the install follows: the one the settings name, unless they do not read or the installed
    /// release is of the other side, nightly or not, and nobody chose to go there. Such a release was installed by hand,
    /// and the install follows that release's channel.
    fn follow_channel(&mut self) {
        let installed = self.installed.as_deref().and_then(|i| self.version_of(i));
        let on_nightly = installed.as_ref().is_some_and(is_nightly);
        let named = self.asked();
        // a nightly over an app that kept no channel was installed by hand: what the settings say was said before it
        let kept = match self.choice.channel {
            Some(kept) => kept,
            None if on_nightly => named.unwrap_or(Channel::Nightly),
            None => Settings::default().channel,
        };
        let asked = named.unwrap_or(kept);
        let is_there = |v: &Version| is_nightly(v) == (asked == Channel::Nightly);
        let crosses = installed.as_ref().is_some_and(|v| !is_there(v));
        let mut moves = self.choice.moves;
        if asked != kept {
            moves = crosses;
        }
        let good = self.good.as_deref().and_then(|g| self.version_of(g));
        if !crosses && good.as_ref().is_some_and(is_there) {
            moves = false;
        }
        let stays = self.named.1 == ChannelFrom::Elsewhere && on_nightly && !moves;
        let channel = match named {
            None if stays => Some(Channel::Nightly),
            None => self.choice.channel,
            named => named,
        };
        if self.choice.channel != channel || self.choice.moves != moves {
            let change = |c: &mut Choice| {
                c.channel = channel;
                c.moves = moves;
            };
            if self.choice_unread {
                change(&mut self.choice);
            } else {
                self.choose(change);
            }
        }
        self.settings.channel = match installed {
            Some(v) if crosses && !self.may_cross() => channel_of(&v),
            _ => asked,
        };
    }

    /// Whether a release of the other side, nightly or not, may come: the person chose to go there, or switched to a
    /// release that holds against it.
    fn may_cross(&self) -> bool {
        self.choice.moves || self.choice.release.is_some()
    }

    /// Whether the channel's newest release `new` replaces `installed`: a newer one does, and one of the other side,
    /// nightly or not, whatever the order of their versions, but only where the person chose to go there.
    fn supersedes(&self, new: &Version, installed: &Version) -> bool {
        if is_nightly(new) == is_nightly(installed) {
            new.cmp_precedence(installed).is_gt()
        } else {
            self.may_cross()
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

    /// Starts a check, unless one or a download runs: the next one by itself is then an interval later.
    fn check(&mut self, manual: bool) {
        let Some(keys) = self.keys().cloned() else {
            return;
        };
        if self.settings.mode == Mode::Off {
            return;
        }
        if self.checking.is_some() || self.wanted.is_some() {
            self.schedule.checked(Instant::now());
            self.plan();
            return;
        }
        self.state = match self.work().check(keys) {
            Ok(()) => {
                self.checking = Some(Checking {
                    stale: false,
                    manual,
                });
                UpdateState::Checking { manual }
            }
            Err(e) => {
                self.schedule.checked(Instant::now());
                failed(&UpdateError::Thread(e))
            }
        };
        self.plan();
    }

    fn checked(&mut self, answer: Result<Found, UpdateError>) {
        let Some(checking) = self.checking.take() else {
            return;
        };
        self.schedule.checked(Instant::now());
        self.plan();
        if checking.stale {
            self.check(false);
            return;
        }
        let channel = self.settings.channel;
        self.reload();
        if self.settings.channel != channel {
            // a release installed by hand meanwhile moved the install to another channel
            self.read_record();
            self.check(false);
            return;
        }
        let then_download = std::mem::take(&mut self.then_download);
        let newest = answer.and_then(|found| {
            self.record = found.record;
            found.newest.map_or(Ok(None), |v| self.offer(v))
        });
        self.found = match newest {
            Ok(newest) => newest,
            Err(e) => {
                self.state = failed(&e);
                return;
            }
        };
        if self.found.is_none()
            && let Err(e) = self.move_to_kept()
        {
            self.state = failed(&e);
            return;
        }
        let Some(v) = &self.found else {
            // a newer release that is kept already is offered, not "up to date"
            self.state = match self.newest() {
                Some((_, Fate::Ready(_))) => UpdateState::Idle,
                _ => UpdateState::UpToDate {
                    manual: checking.manual,
                },
            };
            return;
        };
        let (version, size) = (v.manifest().version.to_string(), v.target().size.0);
        let download = self.settings.mode == Mode::Download;
        let done = self.kept_bytes();
        if self.choice.paused && !then_download && (download || done > 0) {
            self.state = UpdateState::Paused {
                version,
                done,
                total: size,
            };
        } else if download || then_download {
            self.go();
        } else {
            self.state = UpdateState::Available { version, size };
        }
    }

    /// Reads what was seen on the channel; a failure shows as the check's state.
    fn read_record(&mut self) {
        match Record::read_of(self.layout.root(), self.settings.channel) {
            Ok(record) => self.record = record,
            Err(e) => {
                self.record = Record::default();
                self.state = failed(&e);
            }
        }
    }

    /// The keys, when the build has the channel chosen.
    fn keys(&self) -> Option<&Keys> {
        keys_for(&self.source, self.settings.channel)
    }

    /// Ends a person's move to or from nightly when the newest release there is kept already, so nothing is left to
    /// download: under Download it is switched to, as a downloaded one is. Any other kept release waits.
    fn move_to_kept(&mut self) -> Result<(), UpdateError> {
        let Some((version, Fate::Ready(id))) = self.newest() else {
            return Ok(());
        };
        let installed = self.installed.as_deref().and_then(|i| self.version_of(i));
        let moves = installed.is_some_and(|i| is_nightly(&i) != is_nightly(&version));
        if !moves || self.settings.mode != Mode::Download || self.choice.release.is_some() {
            return Ok(());
        }
        let id = ReleaseId::new(&id).map_err(|bad| UpdateError::Layout(LayoutError::BadId(bad)))?;
        let settled = self.settle(&id, true);
        self.reload();
        settled
    }

    /// `v` when it [supersedes](Self::supersedes) the installed release, is not kept already, and did not fail its trial here.
    fn offer(&self, v: Verified) -> Result<Option<Verified>, UpdateError> {
        let id = release_id(&v)?;
        if self.failed.contains(&id) || self.layout.release_dir(&id).exists() {
            return Ok(None);
        }
        let installed = self.installed.as_deref().unwrap_or(self.running.as_str());
        Ok(match self.version_of(installed) {
            Some(version) if !self.supersedes(&v.manifest().version, &version) => None,
            _ => Some(v),
        })
    }

    /// The version of the kept release `id`.
    fn version_of(&self, id: &str) -> Option<Version> {
        let kept = self.kept.iter().find(|k| k.id.as_str() == id)?;
        Version::parse(&kept.info.as_ref().ok()?.version).ok()
    }

    /// Bytes kept of the release found, from a download that ended early.
    fn kept_bytes(&self) -> u64 {
        self.found
            .as_ref()
            .and_then(|v| Some((release_id(v).ok()?, v)))
            .map_or(0, |(id, v)| {
                part::kept(self.layout.root(), &id, v.target()).0
            })
    }

    /// A person asks for the download: it starts or goes on, after a check where none has found a release yet.
    fn download(&mut self) {
        if self.keys().is_none() || self.settings.mode == Mode::Off {
            return;
        }
        if self.choice.paused {
            self.choose(|c| c.paused = false);
        }
        if self.checking.is_some() {
            self.then_download = true;
        } else if self.found.is_some() {
            if let Some(w) = &mut self.wanted {
                w.retries = 0;
            }
            self.go();
        } else {
            self.then_download = true;
            self.check(true);
        }
    }

    /// Starts the download of the release found, or lets it go on.
    fn go(&mut self) {
        let Some((v, id)) = self
            .found
            .as_ref()
            .and_then(|v| Some((v.clone(), release_id(v).ok()?)))
        else {
            return;
        };
        if self.job.is_none() {
            match self.work().download(v.clone()) {
                Ok(job) => self.job = Some((id.clone(), job)),
                Err(e) => {
                    self.wanted = None;
                    self.state = failed(&UpdateError::Thread(e));
                    return;
                }
            }
        }
        if let Some((its, job)) = &self.job {
            // a thread that still waits for its paused download just goes on; another release's ends first
            job.stop.store(*its != id, Ordering::Relaxed);
        }
        let done = self.kept_bytes();
        let pace = Pace::new(Instant::now(), done, v.target().size.0);
        let wanted = self.wanted.get_or_insert_with(|| Wanted {
            pace: pace.clone(),
            stalled: None,
            retry: None,
            retries: 0,
            counted_at: done,
        });
        wanted.pace = pace;
        wanted.stalled = None;
        wanted.retry = None;
        self.show_download();
    }

    /// Ends the download without a word on why; what arrived is kept.
    fn let_go(&mut self) {
        self.wanted = None;
        if let Some((_, job)) = &self.job {
            job.stop.store(true, Ordering::Relaxed);
        }
    }

    fn pause(&mut self) {
        let UpdateState::Downloading {
            version,
            done,
            total,
            ..
        } = self.state.clone()
        else {
            return;
        };
        self.let_go();
        self.choose(|c| c.paused = true);
        self.state = UpdateState::Paused {
            version,
            done,
            total,
        };
    }

    /// Looks how far the download is at `now`.
    fn arrived(&mut self, now: Instant) {
        // 0 until the server answers: the kept bytes stand meanwhile
        let done = self.job().map(|job| job.meter.done.load(Ordering::Relaxed));
        let (Some(w), Some(done)) = (&mut self.wanted, done) else {
            return;
        };
        if done > 0 && done != w.pace.done() {
            w.pace.arrived(now, done);
            w.stalled = None;
        } else if w.stalled.is_none() && w.pace.stalled(now) {
            let quiet = i64::try_from(w.pace.quiet(now).as_secs()).unwrap_or(i64::MAX);
            w.stalled = Some(now_unix().saturating_sub(quiet));
        }
        self.show_download();
    }

    /// The state of the download that runs.
    fn show_download(&mut self) {
        let (Some(w), Some(v)) = (&self.wanted, &self.found) else {
            return;
        };
        let version = v.manifest().version.to_string();
        if self.fetching() == Some(false) {
            self.state = UpdateState::Verifying { version };
            return;
        }
        let line = match (&w.retry, w.stalled, w.pace.told()) {
            (Some(r), _, _) => Line::Retrying {
                at_unix: r.at_unix,
                reason: r.reason.clone(),
            },
            (None, Some(since), _) => Line::Stalled(since),
            (None, None, Some(told)) => Line::Moving {
                bytes_per_s: told.bytes_per_s,
                left_s: told.left_s,
            },
            (None, None, None) => Line::Starting,
        };
        self.state = UpdateState::Downloading {
            version,
            done: w.pace.done(),
            total: v.target().size.0,
            line,
        };
    }

    /// The download's thread ended.
    fn added(&mut self, answer: Result<ReleaseId, UpdateError>) {
        self.arrived(Instant::now());
        let ours = self.job().is_some();
        self.job = None;
        let wanted = self.found.as_ref().and_then(|v| release_id(v).ok());
        match answer {
            Ok(id) if wanted.as_ref() == Some(&id) => {
                // paused or let go while it was unpacked: kept and offered, not switched to
                let wants = self.wanted.take().is_some();
                self.reload();
                let version = |id| self.version_of(id);
                let replaces = match (
                    version(id.as_str()),
                    self.installed.as_deref().and_then(version),
                ) {
                    (Some(new), Some(installed)) => self.supersedes(&new, &installed),
                    _ => true,
                };
                let install = wants && replaces;
                self.found = None;
                self.state = match self.settle(&id, install) {
                    Ok(()) => UpdateState::Idle,
                    Err(e) => failed(&e),
                };
                self.reload();
            }
            Err(e) if ours && self.wanted.is_some() => self.broke(&e),
            Ok(_) | Err(_) => {
                self.reload();
                if self.wanted.is_some() {
                    self.go();
                }
            }
        }
    }

    /// The download that is still wanted ended with `e`: it goes on at once, after a wait, or not by itself.
    fn broke(&mut self, e: &UpdateError) {
        if matches!(e, UpdateError::Download(DownloadError::Stopped)) {
            // it was asked to go on after its thread had seen the pause
            self.go();
            return;
        }
        let now = Instant::now();
        if let Some(w) = &mut self.wanted {
            if w.pace.done() >= w.counted_at.saturating_add(RETRIES_ANEW) {
                w.retries = 0;
                w.counted_at = w.pace.done();
            }
            if e.may_pass() && w.retries < self.settings.retries_max {
                let wait = self.settings.wait_before(w.retries);
                w.retries = w.retries.saturating_add(1);
                w.retry = Some(Retry {
                    at: now.checked_add(wait).unwrap_or(now),
                    at_unix: in_unix(wait),
                    reason: e.to_string(),
                });
                self.show_download();
                return;
            }
        }
        self.wanted = None;
        self.state = failed(e);
        self.schedule.checked(now);
        self.plan();
    }

    /// The release `id` is kept now: switches to it when `install` says so and the person chose no other one, and
    /// prunes.
    fn settle(&mut self, id: &ReleaseId, install: bool) -> Result<(), UpdateError> {
        let root = self.layout.root().to_owned();
        // read while the state is locked, after any switch of the person's: that one writes its choice first
        let follows = || Choice::read(&root).is_ok_and(|c| c.release.is_none());
        let switched = self
            .layout
            .switch_if(id, || install && follows())
            .map_err(UpdateError::Layout)?;
        // the new release is the newest of the others: keep it while it waits for a switch
        let keep = self.settings.keep_releases.max(usize::from(!switched));
        // what cannot be removed now is tried again by the next prune
        self.layout
            .prune(keep, Some(&self.running))
            .map_err(UpdateError::Layout)?;
        #[cfg(target_os = "linux")]
        if switched && let Some(place) = &self.source.place {
            ve_release::install::place(&place.home, &place.app(), id)
                .map_err(UpdateError::Install)?;
        }
        Ok(())
    }

    /// A person's switch. One to anything but the newest release holds: updates come but wait.
    fn switch(&mut self, id: &str) {
        let id = match ReleaseId::new(id) {
            Ok(id) => id,
            Err(bad) => {
                self.problem = Some(format!("{bad:?} is no kept release"));
                return;
            }
        };
        self.reload();
        self.problem = None;
        let before = self.choice.release.clone();
        let held = (!self.is_newest(&id)).then(|| id.as_str().to_owned());
        // first the choice, then the switch: a download that ends between the two sees it
        self.choose(|c| c.release.clone_from(&held));
        if let Err(e) = self.layout.switch(&id) {
            self.choose(|c| c.release.clone_from(&before));
            self.problem = Some(format!("The switch to {id} was refused: {e}"));
        }
        self.reload();
    }

    /// Updates are followed again: on to the newest release if it is kept, else a check for it.
    fn follow(&mut self) {
        let asked = self
            .asked()
            .or(self.choice.channel)
            .unwrap_or(self.settings.channel);
        let installed = self.installed.as_deref().and_then(|i| self.version_of(i));
        let crosses = installed.is_some_and(|v| is_nightly(&v) != (asked == Channel::Nightly));
        self.choose(|c| {
            c.release = None;
            c.moves = crosses;
        });
        if let Some((_, Fate::Ready(id))) = self.newest() {
            self.switch(&id);
        } else {
            self.check(true);
        }
    }

    /// Changes and keeps what the person chose.
    fn choose(&mut self, change: impl Fn(&mut Choice)) {
        match Choice::update(self.layout.root(), &change) {
            Ok(choice) => {
                self.choice = choice;
                self.choice_unread = false;
            }
            Err(e) => {
                change(&mut self.choice);
                self.problem = Some(format!("Your choice could not be kept: {e}"));
            }
        }
    }

    /// Whether `id` is a published release of the channel at least as new as every one known here, the failed ones
    /// aside. A nightly is none of another channel, nor another release one of nightly: a switch to it holds.
    fn is_newest(&self, id: &ReleaseId) -> bool {
        let published = |k: &&Kept| {
            !matches!(&k.info, Ok(info) if info.source == From::Local)
                && !self.failed.contains(&k.id)
        };
        let Some(version) = self
            .kept
            .iter()
            .find(|k| k.id == *id && !matches!(&k.info, Ok(i) if i.source == From::Local))
            .and_then(|k| self.version_of(k.id.as_str()))
        else {
            return false;
        };
        let nightly = self.settings.channel == Channel::Nightly;
        if is_nightly(&version) != nightly {
            return false;
        }
        let seen = self
            .record
            .newest_seen
            .as_deref()
            .filter(|seen| !self.has_failed(seen))
            .and_then(|seen| Version::parse(seen).ok());
        let newest = seen.or_else(|| {
            self.kept
                .iter()
                .filter(published)
                .filter_map(|k| self.version_of(k.id.as_str()))
                .filter(|v| is_nightly(v) == nightly)
                .max_by(Version::cmp_precedence)
        });
        newest.is_none_or(|n| version.cmp_precedence(&n).is_ge())
    }

    /// Whether a release of `version` failed its trial here.
    fn has_failed(&self, version: &str) -> bool {
        self.failed.iter().any(|f| {
            f.as_str()
                .rsplit_once('-')
                .is_some_and(|(v, _)| v == version)
        })
    }

    /// Reads the install's state, its releases and the person's choice again.
    fn reload(&mut self) {
        let read = self
            .layout
            .state()
            .map_err(LayoutError::from)
            .and_then(|state| Ok((self.layout.releases()?, state)));
        match read {
            Ok((kept, state)) => {
                self.installed = state.current.as_ref().map(|c| c.as_str().to_owned());
                self.good = state.good.as_ref().map(|g| g.as_str().to_owned());
                self.releases = kept.iter().map(|k| show::release(k, &state)).collect();
                self.kept = kept;
                self.failed = state.failed;
            }
            Err(e) => self.problem = Some(format!("The install's state is unreadable: {e}")),
        }
        match Choice::read(self.layout.root()) {
            Ok(choice) => {
                self.choice = choice;
                self.choice_unread = false;
            }
            Err(e) => {
                // unreadable: nothing is switched by itself until the person chooses
                self.choice.release = self.installed.clone();
                self.choice_unread = true;
                self.problem = Some(format!("Your choice of a release is unreadable: {e}"));
            }
        }
        self.follow_channel();
    }

    /// What a new thread works with.
    fn work(&self) -> Work {
        Work {
            layout: self.layout.clone(),
            source: Arc::clone(&self.source),
            settings: self.settings.clone(),
            shared: Arc::clone(&self.shared),
            events: self.events.clone(),
        }
    }

    /// Notes when the next check is due, once per change, so the time shown holds still.
    fn plan(&mut self) {
        self.next_check_unix = self.schedule.wait(Instant::now()).map(in_unix);
    }
}

/// The keys of `source`, when its build has `channel`.
fn keys_for(source: &Source, channel: Channel) -> Option<&Keys> {
    source.keys.as_ref().filter(|keys| keys.has(channel))
}

/// Whether `version` is a nightly's.
fn is_nightly(version: &Version) -> bool {
    Nightly::is_named_by(version)
}

/// The channel a release of `version` belongs to.
fn channel_of(version: &Version) -> Channel {
    if is_nightly(version) {
        Channel::Nightly
    } else if version.pre.is_empty() {
        Channel::Stable
    } else {
        Channel::Beta
    }
}

/// A failed check's or download's state.
fn failed(e: &impl std::fmt::Display) -> UpdateState {
    UpdateState::Failed {
        reason: e.to_string(),
    }
}

/// `t` in Unix seconds; `None` before 1970 or past `i64`.
pub(crate) fn unix(t: SystemTime) -> Option<i64> {
    let secs = t.duration_since(UNIX_EPOCH).ok()?.as_secs();
    i64::try_from(secs).ok()
}

fn now_unix() -> i64 {
    unix(SystemTime::now()).unwrap_or(0)
}

/// The time `wait` from now, in Unix seconds.
fn in_unix(wait: Duration) -> i64 {
    now_unix().saturating_add(i64::try_from(wait.as_secs()).unwrap_or(i64::MAX))
}
