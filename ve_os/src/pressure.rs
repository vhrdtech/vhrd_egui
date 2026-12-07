//! Memory pressure from the kernel's PSI (OS-6): a trigger on `/proc/pressure/memory` and on the own cgroup's
//! `memory.pressure`, watched by a thread that counts each edge and wakes the UI.
//!
//! A PSI trigger is a line written into the file (`some 150000 2000000`: tasks stalled on memory for 150 ms within
//! a 2 s window), with the file kept open; the kernel then marks it `POLLPRI` at most once per window while the
//! stall goes on. An unprivileged process may set one with a window of a multiple of 2 s.
//!
//! [`Pressure::start`] opens both files and sets the trigger; a file it cannot open or arm is reported in
//! [`Snapshot::sources`] with the reason. Between edges the thread reads each file's averages every
//! [`PressureSettings::read_every`], for the Debug window. Dropping [`Pressure`] stops the thread. With the feature
//! `fakes`, `Pressure::fake` watches a `FakePsi` instead, which a test fires by hand.

use std::fs::{File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec};

use crate::error::{ParseError, number};

/// The machine's memory pressure file.
pub const SYSTEM_FILE: &str = "/proc/pressure/memory";

/// The most read of a pressure file: two lines of about 70 bytes.
pub const PSI_BYTES_MAX: u64 = 4096;

/// Which tasks a stall counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stall {
    /// At least one task stalled on memory.
    #[default]
    Some,
    /// All non-idle tasks stalled at once.
    Full,
}

impl Stall {
    /// The word PSI uses.
    pub fn word(self) -> &'static str {
        match self {
            Self::Some => "some",
            Self::Full => "full",
        }
    }
}

/// When the kernel reports pressure: `stall` within `window`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsiTrigger {
    /// Which stalls count.
    pub stall: Stall,
    /// Stalled at least this long within the window.
    pub threshold: Duration,
    /// The window, 0.5 s to 10 s; a multiple of 2 s without privileges.
    pub window: Duration,
}

impl Default for PsiTrigger {
    fn default() -> Self {
        Self {
            stall: Stall::Some,
            threshold: Duration::from_millis(150),
            window: Duration::from_secs(2),
        }
    }
}

impl PsiTrigger {
    /// The line written into the pressure file: `some 150000 2000000`.
    pub fn line(&self) -> String {
        format!(
            "{} {} {}",
            self.stall.word(),
            self.threshold.as_micros(),
            self.window.as_micros()
        )
    }

    /// The bytes written: the line and a NUL. `/proc/pressure/*` replaces the last byte written with a NUL, so
    /// without one it would cut the window's last digit.
    fn bytes(&self) -> Vec<u8> {
        let mut bytes = self.line().into_bytes();
        bytes.push(0);
        bytes
    }
}

/// The watcher's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressureSettings {
    /// The trigger set on every file.
    pub trigger: PsiTrigger,
    /// How often the averages are read between edges.
    pub read_every: Duration,
}

impl Default for PressureSettings {
    fn default() -> Self {
        Self {
            trigger: PsiTrigger::default(),
            read_every: Duration::from_secs(5),
        }
    }
}

/// Which pressure a file measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The whole machine.
    System,
    /// The process's own cgroup.
    Cgroup,
    /// A test source.
    Fake,
}

impl Scope {
    /// One word for the Debug window.
    pub fn name(self) -> &'static str {
        match self {
            Self::System => "machine",
            Self::Cgroup => "own cgroup",
            Self::Fake => "fake",
        }
    }
}

/// One line of a pressure file: the share of time stalled, in percent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Averages {
    /// Over the last 10 s.
    pub avg10_percent: f32,
    /// Over the last 60 s.
    pub avg60_percent: f32,
    /// Over the last 300 s.
    pub avg300_percent: f32,
    /// Stalled in all, since boot or since the cgroup was made.
    pub total_us: u64,
}

/// A pressure file's text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Some task stalled.
    pub some: Averages,
    /// All tasks stalled; `None` where the kernel does not report it.
    pub full: Option<Averages>,
}

/// Parse a percentage PSI writes with two decimals (`12.34`).
fn percent(field: &'static str, text: Option<&str>) -> Result<f32, ParseError> {
    let text = text.ok_or(ParseError::Missing(field))?;
    let (whole, hundredths) = text.split_once('.').unwrap_or((text, "0"));
    let whole = number(field, Some(whole))?;
    let hundredths = number(field, Some(hundredths))?;
    #[expect(clippy::cast_precision_loss, reason = "a percentage of at most 100.00")]
    Ok(whole as f32 + hundredths as f32 / 100.0)
}

fn averages(line: &str) -> Result<Averages, ParseError> {
    let field = |key: &str| {
        line.split_ascii_whitespace()
            .find_map(|word| word.strip_prefix(key)?.strip_prefix('='))
    };
    Ok(Averages {
        avg10_percent: percent("avg10", field("avg10"))?,
        avg60_percent: percent("avg60", field("avg60"))?,
        avg300_percent: percent("avg300", field("avg300"))?,
        total_us: number("total", field("total"))?,
    })
}

/// Parse a pressure file: a `some` line and, from Linux 5.13 on for every resource, a `full` line.
///
/// # Errors
///
/// A missing `some` line or a field that is not a number.
pub fn parse_reading(text: &str) -> Result<Reading, ParseError> {
    let line = |word: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(word)?.strip_prefix(' '))
    };
    Ok(Reading {
        some: averages(line("some").ok_or(ParseError::Missing("some"))?)?,
        full: line("full").map(averages).transpose()?,
    })
}

/// What became of one source.
#[derive(Clone, Debug, PartialEq)]
pub enum Watch {
    /// The trigger is set and watched.
    Armed,
    /// It could not be opened or armed: why.
    Off(String),
    /// It was armed, then the kernel closed it (the cgroup went away) or reported an error.
    Closed(String),
}

/// One source as the Debug window shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceState {
    /// Which pressure.
    pub scope: Scope,
    /// The file, or the fake's name.
    pub path: String,
    /// Whether it is watched.
    pub watch: Watch,
    /// The edges it reported.
    pub edges: u64,
    /// The last averages read, with what went wrong reading them.
    pub reading: Option<Result<Reading, String>>,
}

/// What the watcher knows now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// Every source, armed or not.
    pub sources: Vec<SourceState>,
    /// The edges of all sources together; a new edge raises it by one, however many sources reported it.
    pub edges: u64,
    /// When the last edge came.
    pub last_edge: Option<Instant>,
    /// The thread could not start or ended on an error: why.
    pub failure: Option<String>,
}

impl Snapshot {
    /// At least one source is armed.
    pub fn watching(&self) -> bool {
        self.sources.iter().any(|s| s.watch == Watch::Armed)
    }
}

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Shared {
    snapshot: Mutex<Snapshot>,
    wake: Mutex<Option<Wake>>,
}

impl Shared {
    fn update(&self, f: impl FnOnce(&mut Snapshot)) {
        f(&mut self.snapshot.lock().unwrap_or_else(PoisonError::into_inner));
    }

    fn wake(&self) {
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }
}

/// How the thread waits on a source.
#[derive(Clone, Copy)]
enum Wait {
    /// A PSI trigger: `POLLPRI`.
    Priority,
    /// A fake: a byte to read.
    #[cfg(any(test, feature = "fakes"))]
    Readable,
}

struct Source {
    file: File,
    wait: Wait,
    /// The file to read the averages from.
    averages: Option<PathBuf>,
}

/// Memory pressure, watched by a thread. Dropping it stops the thread.
pub struct Pressure {
    shared: Arc<Shared>,
    /// Its other end is in the thread's poll set: dropping this one hangs it up.
    _stop: Option<UnixStream>,
}

impl Pressure {
    /// Set `settings.trigger` on the machine's and the own cgroup's pressure file and watch them.
    pub fn start(settings: &PressureSettings) -> Self {
        let cgroup = crate::Cgroup::of_self()
            .map(|c| c.dir().join("memory.pressure"))
            .map_err(|e| e.to_string());
        let mut states = Vec::new();
        let mut sources = Vec::new();
        for (scope, path) in [
            (Scope::System, Ok(PathBuf::from(SYSTEM_FILE))),
            (Scope::Cgroup, cgroup),
        ] {
            let (state, source) = arm(scope, path, &settings.trigger);
            states.push(state);
            sources.extend(source);
        }
        Self::watch(states, sources, settings.read_every)
    }

    /// Watch `sources`, the armed ones of `states` in their order.
    fn watch(states: Vec<SourceState>, sources: Vec<Source>, read_every: Duration) -> Self {
        let slots: Vec<usize> = (0..states.len())
            .filter(|&i| states[i].watch == Watch::Armed)
            .collect();
        assert_eq!(slots.len(), sources.len(), "one source per armed state");
        let shared = Arc::new(Shared::default());
        shared.update(|s| s.sources = states);
        let failed = |shared: Arc<Shared>, why: String| {
            shared.update(|s| s.failure = Some(why));
            Self {
                shared,
                _stop: None,
            }
        };
        if sources.is_empty() {
            return Self {
                shared,
                _stop: None,
            };
        }
        let (stop, stopped) = match UnixStream::pair() {
            Ok(pair) => pair,
            Err(e) => return failed(shared, format!("no stop socket: {e}")),
        };
        let thread_shared = shared.clone();
        let spawned = std::thread::Builder::new()
            .name("ve_os pressure".to_owned())
            .spawn(move || listen(&thread_shared, &stopped, sources, slots, read_every));
        match spawned {
            Ok(_) => Self {
                shared,
                _stop: Some(stop),
            },
            Err(e) => failed(shared, format!("no thread: {e}")),
        }
    }

    /// Call `wake` on every edge from now on (an edge before it is counted all the same).
    pub fn set_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        *self
            .shared
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(wake));
    }

    /// What the watcher knows now.
    pub fn snapshot(&self) -> Snapshot {
        self.shared
            .snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The edges so far, without copying the rest.
    pub fn edges(&self) -> u64 {
        self.shared
            .snapshot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .edges
    }

    /// Watch a [`FakePsi`] through the real thread instead of the kernel's files.
    #[cfg(any(test, feature = "fakes"))]
    pub fn fake(read_every: Duration) -> (Self, FakePsi) {
        let (ours, theirs) = match UnixStream::pair() {
            Ok(pair) => pair,
            Err(e) => {
                let shared = Arc::new(Shared::default());
                shared.update(|s| s.failure = Some(format!("no fake socket: {e}")));
                return (
                    Self {
                        shared,
                        _stop: None,
                    },
                    FakePsi { stream: None },
                );
            }
        };
        let state = SourceState {
            scope: Scope::Fake,
            path: "fake".to_owned(),
            watch: Watch::Armed,
            edges: 0,
            reading: None,
        };
        let source = Source {
            file: File::from(std::os::fd::OwnedFd::from(ours)),
            wait: Wait::Readable,
            averages: None,
        };
        (
            Self::watch(vec![state], vec![source], read_every),
            FakePsi {
                stream: Some(theirs),
            },
        )
    }
}

/// A pressure source a test fires by hand ([`Pressure::fake`]); dropping it closes the source.
#[cfg(any(test, feature = "fakes"))]
pub struct FakePsi {
    stream: Option<UnixStream>,
}

#[cfg(any(test, feature = "fakes"))]
impl FakePsi {
    /// Report one edge.
    ///
    /// # Panics
    ///
    /// When the watcher is gone.
    pub fn fire(&mut self) {
        let stream = self.stream.as_mut().expect("the fake socket was made");
        stream.write_all(b"!").expect("the watcher reads the fake");
    }
}

/// Open `path` and write the trigger into it.
fn arm(
    scope: Scope,
    path: Result<PathBuf, String>,
    trigger: &PsiTrigger,
) -> (SourceState, Option<Source>) {
    let mut state = SourceState {
        scope,
        path: String::new(),
        watch: Watch::Armed,
        edges: 0,
        reading: None,
    };
    let path = match path {
        Ok(path) => path,
        Err(why) => {
            state.path = "?".to_owned();
            state.watch = Watch::Off(why);
            return (state, None);
        }
    };
    state.path = path.display().to_string();
    let armed = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| format!("cannot open: {e}"))
        .and_then(|mut file| {
            file.write_all(&trigger.bytes())
                .map_err(|e| format!("trigger `{}` refused: {e}", trigger.line()))?;
            Ok(file)
        });
    match armed {
        Ok(file) => {
            state.reading = Some(read(&path));
            (
                state,
                Some(Source {
                    file,
                    wait: Wait::Priority,
                    averages: Some(path),
                }),
            )
        }
        Err(why) => {
            state.watch = Watch::Off(why);
            (state, None)
        }
    }
}

fn read(path: &PathBuf) -> Result<Reading, String> {
    let mut text = String::new();
    File::open(path)
        .and_then(|f| f.take(PSI_BYTES_MAX).read_to_string(&mut text))
        .map_err(|e| e.to_string())?;
    parse_reading(&text).map_err(|e| e.to_string())
}

fn timespec(d: Duration) -> Timespec {
    Timespec {
        tv_sec: i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        tv_nsec: i64::from(d.subsec_nanos()),
    }
}

/// The thread: poll the sources and the stop socket, count edges, read averages on time. `slots` holds each
/// source's index into the snapshot's sources.
fn listen(
    shared: &Shared,
    stop: &UnixStream,
    mut sources: Vec<Source>,
    mut slots: Vec<usize>,
    read_every: Duration,
) {
    let mut next_read = Instant::now() + read_every;
    let gone = PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL;
    while !sources.is_empty() {
        let timeout = timespec(next_read.saturating_duration_since(Instant::now()));
        let mut fds: Vec<PollFd<'_>> = Vec::with_capacity(sources.len() + 1);
        fds.push(PollFd::new(stop, PollFlags::IN));
        for source in &sources {
            let events = match source.wait {
                Wait::Priority => PollFlags::PRI,
                #[cfg(any(test, feature = "fakes"))]
                Wait::Readable => PollFlags::IN,
            };
            fds.push(PollFd::new(&source.file, events));
        }
        if let Err(e) = rustix::event::poll(&mut fds, Some(&timeout)) {
            if e == rustix::io::Errno::INTR {
                continue;
            }
            shared.update(|s| s.failure = Some(format!("poll: {e}")));
            return;
        }
        if !fds[0].revents().is_empty() {
            return;
        }
        let revents: Vec<PollFlags> = fds[1..].iter().map(PollFd::revents).collect();
        drop(fds);
        let mut edge = false;
        let mut closed = Vec::new();
        for (i, (source, events)) in sources.iter_mut().zip(revents).enumerate() {
            let fired = match source.wait {
                Wait::Priority => events.contains(PollFlags::PRI),
                #[cfg(any(test, feature = "fakes"))]
                Wait::Readable => events.contains(PollFlags::IN) && drain(&mut source.file),
            };
            if fired {
                edge = true;
                let slot = slots[i];
                shared.update(|s| s.sources[slot].edges += 1);
            } else if events.intersects(gone) || events.contains(PollFlags::IN) {
                closed.push(i);
            }
        }
        for &i in closed.iter().rev() {
            let slot = slots.remove(i);
            sources.remove(i);
            shared.update(|s| {
                s.sources[slot].watch = Watch::Closed("the kernel closed it".to_owned());
            });
        }
        if edge {
            shared.update(|s| {
                s.edges += 1;
                s.last_edge = Some(Instant::now());
            });
            shared.wake();
        }
        if Instant::now() >= next_read {
            next_read = Instant::now() + read_every;
            for (source, &slot) in sources.iter().zip(&slots) {
                if let Some(path) = &source.averages {
                    let reading = read(path);
                    shared.update(|s| s.sources[slot].reading = Some(reading));
                }
            }
        }
    }
}

/// Read what a fake sent; `false` when it hung up.
#[cfg(any(test, feature = "fakes"))]
fn drain(file: &mut File) -> bool {
    let mut buf = [0_u8; 64];
    matches!(file.read(&mut buf), Ok(n) if n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trigger_line() {
        assert_eq!(PsiTrigger::default().line(), "some 150000 2000000");
        let full = PsiTrigger {
            stall: Stall::Full,
            threshold: Duration::from_millis(500),
            window: Duration::from_secs(4),
        };
        assert_eq!(full.line(), "full 500000 4000000");
        assert_eq!(
            PsiTrigger::default().bytes(),
            b"some 150000 2000000\0",
            "procfs overwrites the last byte with a NUL"
        );
    }

    #[test]
    fn parses_a_pressure_file() {
        let text = "some avg10=1.25 avg60=0.40 avg300=0.08 total=123456\n\
                    full avg10=0.00 avg60=12.00 avg300=100.00 total=99\n";
        let r = parse_reading(text).expect("parses");
        assert!((r.some.avg10_percent - 1.25).abs() < 1e-6);
        assert!((r.some.avg300_percent - 0.08).abs() < 1e-6);
        assert_eq!(r.some.total_us, 123_456);
        let full = r.full.expect("a full line");
        assert!((full.avg300_percent - 100.0).abs() < 1e-6);
        assert_eq!(full.total_us, 99);

        let old =
            parse_reading("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n").expect("parses");
        assert_eq!(old.full, None, "no full line before Linux 5.13");
        assert_eq!(
            parse_reading("full avg10=0.00"),
            Err(ParseError::Missing("some"))
        );
        assert!(parse_reading("some avg10=x avg60=0 avg300=0 total=0").is_err());
    }

    #[test]
    fn an_unreadable_path_is_off_with_the_reason() {
        let (state, source) = arm(
            Scope::Cgroup,
            Err("not in a cgroup v2".to_owned()),
            &PsiTrigger::default(),
        );
        assert!(source.is_none());
        assert_eq!(state.watch, Watch::Off("not in a cgroup v2".to_owned()));

        let dir = std::env::temp_dir().join(format!("ve_os_psi_{}", std::process::id()));
        let (state, source) = arm(
            Scope::System,
            Ok(dir.join("missing")),
            &PsiTrigger::default(),
        );
        assert!(source.is_none());
        assert!(matches!(state.watch, Watch::Off(ref why) if why.starts_with("cannot open")));
    }

    #[cfg(any(test, feature = "fakes"))]
    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out waiting: {what}"
            );
            std::thread::yield_now();
        }
    }

    #[cfg(any(test, feature = "fakes"))]
    #[test]
    fn a_fake_source_edges_through_the_thread() {
        use std::sync::atomic::{AtomicU32, Ordering};
        let (pressure, mut fake) = Pressure::fake(Duration::from_secs(3600));
        let woken = Arc::new(AtomicU32::new(0));
        let counter = woken.clone();
        pressure.set_wake(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        });
        assert!(pressure.snapshot().watching());
        assert_eq!(pressure.edges(), 0);

        fake.fire();
        wait_until("one edge", || pressure.edges() == 1);
        wait_until("one wake", || woken.load(Ordering::Relaxed) == 1);
        let s = pressure.snapshot();
        assert!(s.last_edge.is_some());
        assert_eq!(s.sources[0].edges, 1);

        fake.fire();
        wait_until("a second edge", || pressure.edges() == 2);

        drop(fake);
        wait_until("closed", || {
            matches!(pressure.snapshot().sources[0].watch, Watch::Closed(_))
        });
        assert!(!pressure.snapshot().watching());
    }

    /// The real files on this machine, when the kernel has PSI: arming works or says why.
    #[test]
    fn the_real_files_arm_or_say_why() {
        let pressure = Pressure::start(&PressureSettings::default());
        let s = pressure.snapshot();
        assert_eq!(s.sources.len(), 2);
        for source in &s.sources {
            match &source.watch {
                Watch::Armed => assert!(source.reading.is_some(), "read once when armed"),
                Watch::Off(why) => assert!(!why.is_empty()),
                Watch::Closed(why) => panic!("closed before any poll: {why}"),
            }
        }
    }
}
