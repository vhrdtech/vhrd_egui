//! The prefetch of a return: started once, from the UI thread or a desktop listener's thread, and claimed by the
//! return it serves.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::prefetch::{HotSet, Outcome, Prefetch, PrefetchSettings, Progress, Stage};

/// Where the prefetch of a return is, for [`super::Input::prefetch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefetchState {
    /// It reads.
    Running,
    /// It is over, whatever its outcome.
    Finished,
}

impl PrefetchState {
    /// Whether it is over.
    pub fn is_finished(self) -> bool {
        self == Self::Finished
    }

    /// Whether it reads.
    pub fn is_running(self) -> bool {
        self == Self::Running
    }
}

/// Whom a run serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// Started before the return was seen, from a listener's thread; the next return claims it.
    Early,
    /// The return now warming.
    Return,
    /// A return that ended, kept for the Debug window.
    Past,
}

#[derive(Debug)]
enum Handle {
    Real(Prefetch),
    #[cfg(any(test, feature = "fakes"))]
    Fake(u64),
}

#[derive(Debug)]
struct Run {
    handle: Handle,
    role: Role,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

struct Inner {
    settings: PrefetchSettings,
    hot: Option<Arc<HotSet>>,
    wake: Option<Wake>,
    run: Option<Run>,
    started: u64,
    #[cfg(any(test, feature = "fakes"))]
    fake: Option<u64>,
}

/// One prefetch at a time for the returns of an app ([`crate::prefetch`], OS-7), shared between the UI thread and a
/// desktop listener's thread: clones share it.
///
/// A listener that sees the window come back calls [`Self::start_early`] before the first frame; the return then
/// claims that run ([`Self::begin_return`]) rather than starting its own.
#[derive(Clone)]
pub struct Prefetcher {
    inner: Arc<Mutex<Inner>>,
}

impl std::fmt::Debug for Prefetcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.lock();
        f.debug_struct("Prefetcher")
            .field("settings", &inner.settings)
            .field("run", &inner.run)
            .field("started", &inner.started)
            .finish_non_exhaustive()
    }
}

impl Prefetcher {
    /// One that runs [`Prefetch`] with `settings`.
    pub fn new(settings: PrefetchSettings) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                settings,
                hot: None,
                wake: None,
                run: None,
                started: 0,
                #[cfg(any(test, feature = "fakes"))]
                fake: None,
            })),
        }
    }

    /// One whose runs read nothing and finish when the test says ([`FakePrefetch::finish`]).
    #[cfg(any(test, feature = "fakes"))]
    pub fn fake() -> (Self, FakePrefetch) {
        let this = Self::new(PrefetchSettings::default());
        this.lock().fake = Some(0);
        let fake = FakePrefetch { of: this.clone() };
        (this, fake)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .expect("the prefetcher's lock is held for a few loads, never across a panic")
    }

    /// What a new run does.
    pub fn set_settings(&self, settings: PrefetchSettings) {
        self.lock().settings = settings;
    }

    /// Run `wake` when a run is over: the host's repaint request.
    pub fn set_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.lock().wake = Some(Arc::new(wake));
    }

    /// The pages to read first, captured when the app went away; `None` forgets them.
    pub fn set_hot(&self, hot: Option<Arc<HotSet>>) {
        self.lock().hot = hot;
    }

    /// Start a run for a return not seen yet, from any thread; the next [`Self::begin_return`] claims it. Returns
    /// whether a run started: not while one runs or one waits to be claimed.
    pub fn start_early(&self) -> bool {
        let mut inner = self.lock();
        let busy = inner
            .role()
            .is_some_and(|role| role != Role::Past || !inner.finished());
        if busy {
            return false;
        }
        start(&mut inner, Role::Early);
        true
    }

    /// A return started: claim the early run, else start one. Returns whether a run started. A run of a past
    /// return that still reads serves this one too.
    pub fn begin_return(&self) -> bool {
        let mut inner = self.lock();
        let serves = inner
            .role()
            .is_some_and(|role| role != Role::Past || !inner.finished());
        if serves {
            inner.set_role(Role::Return);
            return false;
        }
        start(&mut inner, Role::Return);
        true
    }

    /// The return ended: its run, still reading or not, serves no return now.
    pub fn end_return(&self) {
        let mut inner = self.lock();
        if inner.role() == Some(Role::Return) {
            inner.set_role(Role::Past);
        }
    }

    /// No return warms: an early run that finished unclaimed came to nothing; the next return starts its own.
    pub fn settle(&self) {
        let mut inner = self.lock();
        if inner.role() == Some(Role::Early) && inner.finished() {
            inner.set_role(Role::Past);
        }
    }

    /// The state of the run the warming return claimed; `None` when it has none.
    pub fn state(&self) -> Option<PrefetchState> {
        let inner = self.lock();
        if inner.role() != Some(Role::Return) {
            return None;
        }
        Some(if inner.finished() {
            PrefetchState::Finished
        } else {
            PrefetchState::Running
        })
    }

    /// The runs started so far.
    pub fn started(&self) -> u64 {
        self.lock().started
    }

    /// The last run in a line for the Debug window; `None` before the first.
    pub fn describe(&self) -> Option<String> {
        let inner = self.lock();
        let run = inner.run.as_ref()?;
        let whom = match run.role {
            Role::Early => "early, not claimed yet",
            Role::Return => "this return",
            Role::Past => "a past return",
        };
        let what = match &run.handle {
            Handle::Real(p) => describe_real(&p.progress(), p.outcome()),
            #[cfg(any(test, feature = "fakes"))]
            Handle::Fake(n) => format!(
                "fake run {n}, {}",
                if inner.finished() {
                    "finished"
                } else {
                    "running"
                }
            ),
        };
        Some(format!("{what} ({whom})"))
    }
}

fn start(inner: &mut Inner, role: Role) {
    inner.started += 1;
    #[cfg(any(test, feature = "fakes"))]
    if inner.fake.is_some() {
        inner.run = Some(Run {
            handle: Handle::Fake(inner.started),
            role,
        });
        return;
    }
    let wake = inner.wake.clone();
    let handle = Prefetch::start(inner.settings, inner.hot.clone(), move || {
        if let Some(wake) = wake {
            wake();
        }
    });
    inner.run = Some(Run {
        handle: Handle::Real(handle),
        role,
    });
}

impl Inner {
    /// Whether the run is over.
    fn finished(&self) -> bool {
        match self.run.as_ref().map(|r| &r.handle) {
            None => true,
            Some(Handle::Real(p)) => p.outcome().is_some(),
            #[cfg(any(test, feature = "fakes"))]
            Some(Handle::Fake(n)) => self.fake.is_some_and(|done| done >= *n),
        }
    }

    /// The run's role; `None` before the first.
    fn role(&self) -> Option<Role> {
        self.run.as_ref().map(|r| r.role)
    }

    fn set_role(&mut self, role: Role) {
        if let Some(run) = &mut self.run {
            run.role = role;
        }
    }
}

fn describe_real(progress: &Progress, outcome: Option<&Outcome>) -> String {
    let mib = |b: u64| b >> 20;
    match (progress.stage, outcome) {
        (Stage::Planning, _) => "planning".to_owned(),
        (Stage::Reading, _) | (Stage::Finished, None) => format!(
            "reading, {} of {} MiB after {:.2} s",
            mib(progress.done_bytes),
            mib(progress.planned_bytes),
            progress.elapsed.as_secs_f64()
        ),
        (Stage::Finished, Some(Outcome::Done(r))) => format!(
            "read {} MiB at {:.0} MiB/s",
            mib(r.done_bytes),
            r.mib_per_s()
        ),
        (Stage::Finished, Some(Outcome::Cancelled(r))) => {
            format!("cancelled after {} MiB", mib(r.done_bytes))
        }
        (Stage::Finished, Some(Outcome::Skipped(skip))) => format!("skipped: {skip}"),
        (Stage::Finished, Some(Outcome::Failed(e))) => format!("failed: {e}"),
    }
}

/// The test's hand on a fake [`Prefetcher`]: its runs finish when it says.
#[cfg(any(test, feature = "fakes"))]
#[derive(Clone, Debug)]
pub struct FakePrefetch {
    of: Prefetcher,
}

#[cfg(any(test, feature = "fakes"))]
impl FakePrefetch {
    /// Finish every run started so far and run the wake, as a real run does when it is over.
    pub fn finish(&self) {
        let wake = {
            let mut inner = self.of.lock();
            inner.fake = Some(inner.started);
            inner.wake.clone()
        };
        if let Some(wake) = wake {
            wake();
        }
    }

    /// The runs started so far.
    pub fn started(&self) -> u64 {
        self.of.started()
    }

    /// Whether the last run started still runs.
    pub fn running(&self) -> bool {
        let inner = self.of.lock();
        inner.run.is_some() && !inner.finished()
    }
}
