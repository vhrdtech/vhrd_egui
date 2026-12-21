//! Bring the process's memory back from swap before the UI thread needs it (OS-7).
//!
//! On a return after swapping, the first frame faults its pages in one by one on the UI thread. With zram and
//! `vm.page-cluster` 0 each page is one fault and one decompression, and no system call brings a range back
//! as one batch. A [`Prefetch`] started on the first sign of the return reads those pages on worker threads
//! instead, several over disjoint pieces, so decompression runs on several cores, while the UI thread draws a
//! light frame.
//!
//! - Which pages: the swapped pages of the private mappings (`/proc/self/maps`, the swapped bit of
//!   `/proc/self/pagemap`), and the absent pages of mapped code, read from the file (readahead). Pages of a
//!   [`HotSet`] captured before the app went away come first.
//! - How: plain reads of `/proc/self/mem` (safe code; the kernel faults each page in for the read), no
//!   `madvise`.
//! - Bounds: at most [`PrefetchSettings::bytes_max`], never more than `MemAvailable` minus a reserve; skipped
//!   while the machine thrashes (PSI).
//! - Progress, cancel, and a wake when done, for the host to repaint.

mod pages;
mod plan;
pub mod trial;
mod worker;

use std::fs::File;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub use pages::{
    HOT_SPANS_MAX, HotSet, MAPS, PAGEMAP, PageFlags, SCAN_BYTES_MAX, Span, span_of, swapped_bytes,
};
pub use plan::{Bound, CHUNK_BYTES, Plan};
use web_time::Instant;
pub use worker::{MEM, READ_BYTES};

use crate::error::ReadError;
use crate::psi::{Pressure, memory_pressure};
use crate::status::{MemInfo, meminfo};

use plan::Limits;
use worker::Counters;

/// The most worker threads.
pub const THREADS_MAX: u32 = 16;

/// What a prefetch does; every field has its default and a range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrefetchSettings {
    /// The most it brings back in all (512 MiB).
    pub bytes_max: u64,
    /// The most of it read from mapped code files (128 MiB); 0 turns file readahead off.
    pub file_bytes_max: u64,
    /// Threads reading, 1 to [`THREADS_MAX`] (4: on zram the gain levels off there, see the crate's README).
    pub threads: u32,
    /// `MemAvailable` it leaves untouched: it brings back at most what is available above this (256 MiB).
    pub available_reserve_bytes: u64,
    /// It is skipped while every task of the machine stalled on memory for more than this share of the last
    /// 10 s (PSI `full avg10`, 10 %): the machine thrashes, and bringing pages back would push others out.
    pub pressure_full_max_pct: f32,
}

impl Default for PrefetchSettings {
    fn default() -> Self {
        Self {
            bytes_max: 512 << 20,
            file_bytes_max: 128 << 20,
            threads: 4,
            available_reserve_bytes: 256 << 20,
            pressure_full_max_pct: 10.0,
        }
    }
}

impl PrefetchSettings {
    /// `Ok` when every field is in its range; else what is not.
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=THREADS_MAX).contains(&self.threads) {
            return Err(format!(
                "{} threads is not 1 to {THREADS_MAX}",
                self.threads
            ));
        }
        if !(0.0..=100.0).contains(&self.pressure_full_max_pct) {
            return Err(format!(
                "pressure {} % is not 0 to 100",
                self.pressure_full_max_pct
            ));
        }
        Ok(())
    }
}

/// Why a prefetch did not run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skip {
    /// The machine thrashes (PSI `full avg10` over [`PrefetchSettings::pressure_full_max_pct`]).
    Pressure(Pressure),
    /// `MemAvailable` is at or below [`PrefetchSettings::available_reserve_bytes`].
    LowMemory {
        /// `MemAvailable`.
        available_bytes: u64,
    },
}

impl std::fmt::Display for Skip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pressure(p) => write!(
                f,
                "the machine thrashes: every task stalled on memory {:.1} % of the last 10 s",
                p.full_avg10_pct
            ),
            Self::LowMemory { available_bytes } => write!(
                f,
                "only {} MiB of memory available, at or below the reserve",
                available_bytes >> 20
            ),
        }
    }
}

/// A prefetch that failed.
#[derive(Debug)]
pub enum PrefetchError {
    /// The settings are out of range.
    Settings(String),
    /// `/proc/meminfo` could not be read.
    MemInfo(ReadError),
    /// `/proc/self/maps` could not be read.
    Maps(ReadError),
    /// `/proc/self/pagemap` could not be read.
    Pagemap(std::io::Error),
    /// `/proc/self/mem` could not be opened.
    Mem(std::io::Error),
    /// The prefetch's thread could not be started.
    Thread(std::io::Error),
}

impl std::fmt::Display for PrefetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Settings(e) => write!(f, "settings out of range: {e}"),
            Self::MemInfo(e) => write!(f, "cannot read the machine's memory: {e}"),
            Self::Maps(e) => write!(f, "cannot read the mappings: {e}"),
            Self::Pagemap(e) => write!(f, "cannot read {PAGEMAP}: {e}"),
            Self::Mem(e) => write!(f, "cannot open {MEM}: {e}"),
            Self::Thread(e) => write!(f, "cannot start the prefetch's thread: {e}"),
        }
    }
}

impl std::error::Error for PrefetchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Settings(_) => None,
            Self::MemInfo(e) | Self::Maps(e) => Some(e),
            Self::Pagemap(e) | Self::Mem(e) | Self::Thread(e) => Some(e),
        }
    }
}

/// What a prefetch that ran did.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// What it planned to read.
    pub plan: Plan,
    /// What it read.
    pub done_bytes: u64,
    /// What it could not read (unmapped since the plan, past a file's end).
    pub skipped_bytes: u64,
    /// The threads that read.
    pub threads: u32,
    /// `MemAvailable` at the start.
    pub available_bytes: u64,
    /// The pressure at the start; `None` without PSI.
    pub pressure: Option<Pressure>,
    /// How long the plan took.
    pub plan_took: Duration,
    /// How long the reads took.
    pub read_took: Duration,
}

impl Report {
    /// Bytes read per second, in MiB.
    pub fn mib_per_s(&self) -> f64 {
        let secs = self.read_took.as_secs_f64();
        if secs > 0.0 {
            #[expect(clippy::cast_precision_loss, reason = "a rate shown in MiB/s")]
            let b = self.done_bytes as f64;
            b / f64::from(1 << 20) / secs
        } else {
            0.0
        }
    }
}

/// How a prefetch ended.
#[derive(Debug)]
pub enum Outcome {
    /// It read its plan.
    Done(Report),
    /// It was cancelled; the report says how far it got.
    Cancelled(Report),
    /// It did not run.
    Skipped(Skip),
    /// It failed.
    Failed(PrefetchError),
}

/// Where a running prefetch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Checking the gates and reading the page tables.
    Planning,
    /// The threads read.
    Reading,
    /// Over: see [`Prefetch::outcome`].
    Finished,
}

/// A snapshot of a running prefetch, cheap enough for every frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Where it is.
    pub stage: Stage,
    /// What it plans to read; 0 while planning.
    pub planned_bytes: u64,
    /// What it has read.
    pub done_bytes: u64,
    /// The time since the start.
    pub elapsed: Duration,
}

impl Progress {
    /// The share read, 0 to 1; 1 once finished.
    pub fn fraction(&self) -> f32 {
        match self.stage {
            Stage::Finished => 1.0,
            _ if self.planned_bytes == 0 => 0.0,
            _ => {
                #[expect(clippy::cast_precision_loss, reason = "a share for a progress bar")]
                let f = self.done_bytes as f32 / self.planned_bytes as f32;
                f.min(1.0)
            }
        }
    }
}

/// The state the handle and the prefetch's thread share.
#[derive(Debug)]
struct Shared {
    started: Instant,
    stage: AtomicU8,
    planned_bytes: AtomicU64,
    counters: Counters,
    outcome: OnceLock<Outcome>,
}

impl Shared {
    fn stage(&self) -> Stage {
        match self.stage.load(Ordering::Acquire) {
            0 => Stage::Planning,
            1 => Stage::Reading,
            _ => Stage::Finished,
        }
    }

    fn cancelled(&self) -> bool {
        self.counters.cancel.load(Ordering::Relaxed)
    }
}

/// Whether to run, and the most to bring back: [`PrefetchSettings::bytes_max`] or what `MemAvailable` leaves
/// above the reserve, the smaller. `pressure` is `None` without PSI: no gate then.
pub fn gate(
    settings: &PrefetchSettings,
    pressure: Option<Pressure>,
    mem: MemInfo,
) -> Result<u64, Skip> {
    if let Some(p) = pressure
        && p.full_avg10_pct > settings.pressure_full_max_pct
    {
        return Err(Skip::Pressure(p));
    }
    let room = mem
        .available_bytes
        .saturating_sub(settings.available_reserve_bytes);
    if room == 0 {
        return Err(Skip::LowMemory {
            available_bytes: mem.available_bytes,
        });
    }
    Ok(settings.bytes_max.min(room))
}

/// A prefetch running on its own thread (and its workers); the host polls [`Prefetch::progress`].
///
/// Dropping it cancels it without waiting: the threads stop within one read.
#[derive(Debug)]
pub struct Prefetch {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Prefetch {
    /// Start one: gates, plan, reads. Returns at once, from any thread: the UI thread on the first sign of a
    /// return, or a desktop listener's thread before the first frame. `hot` is a [`HotSet`] captured when the
    /// app went away: its pages come first. `wake` runs on the prefetch's thread when it is over (the host's
    /// repaint request).
    pub fn start(
        settings: PrefetchSettings,
        hot: Option<Arc<HotSet>>,
        wake: impl FnOnce() + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            started: Instant::now(),
            stage: AtomicU8::new(0),
            planned_bytes: AtomicU64::new(0),
            counters: Counters::default(),
            outcome: OnceLock::new(),
        });
        let theirs = Arc::clone(&shared);
        let spawned = std::thread::Builder::new()
            .name("ve_os prefetch".to_owned())
            .spawn(move || {
                let outcome = run(&settings, hot.as_deref(), &theirs);
                finish(&theirs, outcome);
                wake();
            });
        let thread = match spawned {
            Ok(t) => Some(t),
            Err(e) => {
                finish(&shared, Outcome::Failed(PrefetchError::Thread(e)));
                None
            }
        };
        Self { shared, thread }
    }

    /// Where it is now.
    pub fn progress(&self) -> Progress {
        let s = &self.shared;
        // Stage first: once Reading is seen, planned_bytes is set.
        let stage = s.stage();
        Progress {
            stage,
            planned_bytes: s.planned_bytes.load(Ordering::Relaxed),
            done_bytes: s.counters.done_bytes.load(Ordering::Relaxed),
            elapsed: s.started.elapsed(),
        }
    }

    /// How it ended; `None` while it runs.
    pub fn outcome(&self) -> Option<&Outcome> {
        self.shared.outcome.get()
    }

    /// Stop it: the threads stop within one read ([`READ_BYTES`]); the outcome is then
    /// [`Outcome::Cancelled`].
    pub fn cancel(&self) {
        self.shared.counters.cancel.store(true, Ordering::Relaxed);
    }

    /// Wait for the end, blocking: for tests and commands, never the UI thread. A panic on the prefetch's
    /// thread goes on here.
    pub fn wait(mut self) -> Outcome {
        if let Some(t) = self.thread.take()
            && let Err(panic) = t.join()
        {
            std::panic::resume_unwind(panic);
        }
        let shared = Arc::clone(&self.shared);
        drop(self);
        Arc::try_unwrap(shared)
            .expect("the thread ended, so only this handle holds the state")
            .outcome
            .into_inner()
            .expect("the thread sets the outcome before it ends")
    }
}

impl Drop for Prefetch {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn finish(shared: &Shared, outcome: Outcome) {
    // Set once, here; a second set cannot happen.
    let _first = shared.outcome.set(outcome);
    shared.stage.store(2, Ordering::Release);
}

fn run(settings: &PrefetchSettings, hot: Option<&HotSet>, shared: &Shared) -> Outcome {
    if let Err(e) = settings.validate() {
        return Outcome::Failed(PrefetchError::Settings(e));
    }
    let pressure = memory_pressure().ok();
    let mem = match meminfo() {
        Ok(m) => m,
        Err(e) => return Outcome::Failed(PrefetchError::MemInfo(e)),
    };
    let budget = match gate(settings, pressure, mem) {
        Ok(b) => b,
        Err(skip) => return Outcome::Skipped(skip),
    };
    let t0 = Instant::now();
    let limits = Limits {
        bytes_max: budget,
        file_bytes_max: settings.file_bytes_max.min(budget),
    };
    let plan = match Plan::of_self(limits, hot) {
        Ok(p) => p,
        Err(e) => return Outcome::Failed(e),
    };
    let mem_file = match File::open(MEM) {
        Ok(f) => f,
        Err(e) => return Outcome::Failed(PrefetchError::Mem(e)),
    };
    let plan_took = t0.elapsed();
    shared.planned_bytes.store(plan.bytes(), Ordering::Relaxed);
    shared.stage.store(1, Ordering::Release);
    let t1 = Instant::now();
    let threads = if shared.cancelled() {
        0
    } else {
        worker::read_all(
            &mem_file,
            &plan.chunks,
            settings.threads,
            pages::page_bytes(),
            &shared.counters,
        )
    };
    let report = Report {
        plan,
        done_bytes: shared.counters.done_bytes.load(Ordering::Relaxed),
        skipped_bytes: shared.counters.skipped_bytes.load(Ordering::Relaxed),
        threads,
        available_bytes: mem.available_bytes,
        pressure,
        plan_took,
        read_took: t1.elapsed(),
    };
    if shared.cancelled() {
        Outcome::Cancelled(report)
    } else {
        Outcome::Done(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1 << 20;

    fn mem(available_mib: u64) -> MemInfo {
        MemInfo {
            available_bytes: available_mib * MIB,
            ..MemInfo::default()
        }
    }

    #[test]
    fn the_gate_bounds_by_settings_and_available_memory() {
        let s = PrefetchSettings::default();
        assert_eq!(gate(&s, None, mem(16_000)), Ok(512 * MIB));
        assert_eq!(gate(&s, None, mem(300)), Ok(44 * MIB), "300 - 256 reserve");
        assert_eq!(
            gate(&s, None, mem(256)),
            Err(Skip::LowMemory {
                available_bytes: 256 * MIB
            })
        );
    }

    #[test]
    fn the_gate_skips_while_the_machine_thrashes() {
        let s = PrefetchSettings::default();
        let calm = Pressure {
            some_avg10_pct: 40.0,
            full_avg10_pct: 2.0,
        };
        assert!(
            gate(&s, Some(calm), mem(16_000)).is_ok(),
            "some alone is the app's own faults too"
        );
        let thrash = Pressure {
            full_avg10_pct: 25.0,
            ..calm
        };
        assert_eq!(
            gate(&s, Some(thrash), mem(16_000)),
            Err(Skip::Pressure(thrash))
        );
    }

    #[test]
    fn settings_out_of_range_are_named() {
        assert!(PrefetchSettings::default().validate().is_ok());
        for threads in [0, THREADS_MAX + 1] {
            let s = PrefetchSettings {
                threads,
                ..PrefetchSettings::default()
            };
            assert!(s.validate().unwrap_err().contains("threads"));
        }
        let s = PrefetchSettings {
            threads: 0,
            ..PrefetchSettings::default()
        };
        let Outcome::Failed(PrefetchError::Settings(_)) = Prefetch::start(s, None, || {}).wait()
        else {
            panic!("refused");
        };
    }

    #[test]
    fn progress_is_a_share_of_the_plan() {
        let p = |stage, planned_bytes, done_bytes| Progress {
            stage,
            planned_bytes,
            done_bytes,
            elapsed: Duration::ZERO,
        };
        assert!(p(Stage::Planning, 0, 0).fraction().abs() < f32::EPSILON);
        assert!((p(Stage::Reading, 4, 1).fraction() - 0.25).abs() < f32::EPSILON);
        assert!((p(Stage::Finished, 0, 0).fraction() - 1.0).abs() < f32::EPSILON);
    }

    /// The live process: whatever it plans (absent code pages at least), it reads no more than the bound and
    /// wakes the host once at the end.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_prefetch_of_this_process_keeps_its_bound_and_wakes_once() {
        let (tx, woke) = std::sync::mpsc::sync_channel(2);
        let settings = PrefetchSettings {
            bytes_max: 256 * 1024,
            file_bytes_max: 64 * 1024,
            threads: 2,
            available_reserve_bytes: 0,
            pressure_full_max_pct: 100.0,
        };
        let p = Prefetch::start(settings, None, move || tx.send(()).expect("the test waits"));
        let outcome = p.wait();
        assert_eq!(woke.try_iter().count(), 1);
        let Outcome::Done(r) = outcome else {
            panic!("{outcome:?}");
        };
        assert!(r.plan.bytes() <= 256 * 1024, "{r:?}");
        assert!(r.plan.file_bytes <= 64 * 1024, "{r:?}");
        assert!(r.done_bytes + r.skipped_bytes <= r.plan.bytes(), "{r:?}");
    }

    /// A cancel that lands before the reads: nothing is read, and the outcome says cancelled.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_cancelled_prefetch_reads_nothing_and_says_so() {
        let shared = Shared {
            started: Instant::now(),
            stage: AtomicU8::new(0),
            planned_bytes: AtomicU64::new(0),
            counters: Counters::default(),
            outcome: OnceLock::new(),
        };
        shared.counters.cancel.store(true, Ordering::Relaxed);
        let settings = PrefetchSettings {
            available_reserve_bytes: 0,
            pressure_full_max_pct: 100.0,
            ..PrefetchSettings::default()
        };
        let Outcome::Cancelled(r) = run(&settings, None, &shared) else {
            panic!("cancelled");
        };
        assert_eq!(r.done_bytes, 0);
        assert_eq!(r.threads, 0);
    }
}
