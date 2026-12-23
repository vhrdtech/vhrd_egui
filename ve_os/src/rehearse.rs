//! The swap rehearsal: push this process's memory out to swap through its own cgroup's `memory.reclaim`, as
//! real memory pressure would, then wake the app and record the frames that bring it back.
//!
//! It is a measuring tool, not a fix: it shows what a switch-back after swapping costs. The kernel takes the
//! pages of every process in the cgroup, so it runs only when the cgroup holds this process alone (an app
//! started as its own scope, `systemd-run --user --scope APP`, or by a launcher that gives each app one). A
//! systemd user scope is delegated to the user, so no root is needed.
//!
//! [`Rehearsal::start`] runs the steps on a thread of its own: check, a quiet [`settle`](RehearsalSettings::settle)
//! so the app's last frames are over, the reclaim, a [`hold`](RehearsalSettings::hold) with the pages out, then
//! the wake. The host then records [`RehearsalSettings::frames`] frames into a [`SwitchBack`], asking for each,
//! and gives up after [`RehearsalSettings::record_limit`].

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

use crate::cgroup::{Cgroup, CgroupError, Reclaimed};
use crate::error::ReadError;
use crate::stat::Faults;
use crate::status::{MemInfo, Status, meminfo, self_status};

/// The longest [`RehearsalSettings::settle`], [`RehearsalSettings::hold`] and
/// [`RehearsalSettings::record_limit`].
pub const WAIT_MAX: Duration = Duration::from_secs(600);

/// The most frames a rehearsal records.
pub const FRAMES_MAX: u32 = 600;

/// What a rehearsal does; every field has its default and a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RehearsalSettings {
    /// How much to ask the kernel to reclaim; more than the cgroup holds takes what it can (16 GiB).
    pub reclaim_bytes: u64,
    /// The swappiness of the reclaim, 0 to 200 (200: anonymous memory first, as with zram under pressure).
    pub swappiness: u32,
    /// Quiet time before the reclaim, so the app's last frames and the shell's idle wake-up are over (2 s).
    pub settle: Duration,
    /// How long the pages stay out before the app is woken (3 s).
    pub hold: Duration,
    /// Frames recorded after the wake, 1 to [`FRAMES_MAX`] (20).
    pub frames: u32,
    /// How long after the wake the host waits for those frames before it gives up with the ones it has, more
    /// than zero (30 s).
    pub record_limit: Duration,
}

impl Default for RehearsalSettings {
    fn default() -> Self {
        Self {
            reclaim_bytes: 16 << 30,
            swappiness: 200,
            settle: Duration::from_secs(2),
            hold: Duration::from_secs(3),
            frames: 20,
            record_limit: Duration::from_secs(30),
        }
    }
}

impl RehearsalSettings {
    /// `Ok` when every field is in its range; else what is not.
    pub fn validate(&self) -> Result<(), String> {
        if self.reclaim_bytes == 0 {
            return Err("reclaim of 0 bytes".to_owned());
        }
        if self.swappiness > 200 {
            return Err(format!("swappiness {} is over 200", self.swappiness));
        }
        if self.record_limit.is_zero() {
            return Err("a record limit of zero".to_owned());
        }
        if [self.settle, self.hold, self.record_limit]
            .iter()
            .any(|&d| d > WAIT_MAX)
        {
            return Err(format!("a wait is longer than {WAIT_MAX:?}"));
        }
        if !(1..=FRAMES_MAX).contains(&self.frames) {
            return Err(format!("{} frames is not 1 to {FRAMES_MAX}", self.frames));
        }
        Ok(())
    }
}

/// Why the rehearsal cannot run here.
#[derive(Debug)]
pub enum Refusal {
    /// The process's cgroup is not known.
    Cgroup(CgroupError),
    /// The cgroup's processes could not be read.
    Procs(ReadError),
    /// Other processes share the cgroup: the reclaim would swap them out too.
    NotAlone {
        /// The cgroup's path.
        cgroup: String,
        /// The other processes in it.
        others: Vec<u32>,
    },
    /// `memory.reclaim` is missing or not writable (no memory controller, a cgroup not delegated to the user).
    NotWritable {
        /// The file.
        file: PathBuf,
        /// What opening it for writing said.
        source: std::io::Error,
    },
    /// The machine's memory could not be read.
    MemInfo(ReadError),
    /// The machine has no swap: reclaimed anonymous memory has nowhere to go.
    NoSwap,
    /// The settings are out of range.
    Settings(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cgroup(e) => write!(f, "no cgroup to reclaim in: {e}"),
            Self::Procs(e) => write!(f, "cannot read who shares the cgroup: {e}"),
            Self::NotAlone { cgroup, others } => write!(
                f,
                "{} other processes share the cgroup {cgroup}, and the reclaim would swap them out too; start \
                 the app in a scope of its own (systemd-run --user --scope APP)",
                others.len()
            ),
            Self::NotWritable { file, source } => write!(
                f,
                "cannot write {}: {source}; the cgroup needs the memory controller and must belong to the user",
                file.display()
            ),
            Self::MemInfo(e) => write!(f, "cannot read the machine's memory: {e}"),
            Self::NoSwap => {
                f.write_str("the machine has no swap, so there is nowhere to push pages to")
            }
            Self::Settings(e) => write!(f, "settings out of range: {e}"),
        }
    }
}

impl std::error::Error for Refusal {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Cgroup(e) => Some(e),
            Self::Procs(e) | Self::MemInfo(e) => Some(e),
            Self::NotWritable { source, .. } => Some(source),
            Self::NotAlone { .. } | Self::NoSwap | Self::Settings(_) => None,
        }
    }
}

/// Whether a cgroup holding `procs` holds `me` alone; the others when not.
pub fn alone(procs: &[u32], me: u32) -> Result<(), Vec<u32>> {
    let others: Vec<u32> = procs.iter().copied().filter(|&p| p != me).collect();
    if others.is_empty() {
        Ok(())
    } else {
        Err(others)
    }
}

/// This process's cgroup, checked for a rehearsal: alone in it, `memory.reclaim` writable, swap present.
#[derive(Clone, Debug)]
pub struct Target {
    cgroup: Cgroup,
    meminfo: MemInfo,
}

impl Target {
    /// Check that a rehearsal can run in this process's cgroup.
    pub fn check() -> Result<Self, Refusal> {
        let cgroup = Cgroup::of_self().map_err(Refusal::Cgroup)?;
        let procs = cgroup.procs().map_err(Refusal::Procs)?;
        alone(&procs, std::process::id()).map_err(|others| Refusal::NotAlone {
            cgroup: cgroup.path().to_owned(),
            others,
        })?;
        cgroup
            .check_reclaim()
            .map_err(|source| Refusal::NotWritable {
                file: cgroup.reclaim_file(),
                source,
            })?;
        let meminfo = meminfo().map_err(Refusal::MemInfo)?;
        if meminfo.swap_total_bytes == 0 {
            return Err(Refusal::NoSwap);
        }
        Ok(Self { cgroup, meminfo })
    }

    /// The cgroup.
    pub fn cgroup(&self) -> &Cgroup {
        &self.cgroup
    }

    /// The machine's memory and swap at the check.
    pub fn meminfo(&self) -> MemInfo {
        self.meminfo
    }

    /// Reclaim as `settings` say; blocks for as long as the kernel takes.
    pub fn reclaim(&self, settings: &RehearsalSettings) -> Result<Reclaim, RehearsalError> {
        let before = self_status().map_err(RehearsalError::Status)?;
        let t0 = Instant::now();
        let reclaimed = self
            .cgroup
            .reclaim(settings.reclaim_bytes, Some(settings.swappiness))
            .map_err(RehearsalError::Reclaim)?;
        let took = t0.elapsed();
        let after = self_status().map_err(RehearsalError::Status)?;
        Ok(Reclaim {
            reclaimed,
            before,
            after,
            took,
            swap_free_bytes: self.meminfo.swap_free_bytes,
        })
    }
}

/// What a reclaim did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reclaim {
    /// All asked, or less (`EAGAIN`: the cgroup held less).
    pub reclaimed: Reclaimed,
    /// The process's memory before.
    pub before: Status,
    /// And after.
    pub after: Status,
    /// How long the kernel took.
    pub took: Duration,
    /// Free swap at the check: when it is near 0, anonymous memory has nowhere to go.
    pub swap_free_bytes: u64,
}

/// A reclaim that failed.
#[derive(Debug)]
pub enum RehearsalError {
    /// Writing `memory.reclaim` failed with something other than `EAGAIN`.
    Reclaim(std::io::Error),
    /// The process's status could not be read.
    Status(ReadError),
    /// The rehearsal's thread could not be started.
    Thread(std::io::Error),
}

impl std::fmt::Display for RehearsalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reclaim(e) => write!(f, "memory.reclaim failed: {e}"),
            Self::Status(e) => write!(f, "cannot read the process's memory: {e}"),
            Self::Thread(e) => write!(f, "cannot start the rehearsal's thread: {e}"),
        }
    }
}

impl std::error::Error for RehearsalError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Reclaim(e) | Self::Thread(e) => Some(e),
            Self::Status(e) => Some(e),
        }
    }
}

/// Where a running rehearsal is.
#[derive(Debug)]
pub enum Phase {
    /// Checking the cgroup.
    Checking,
    /// Waiting for the app to go quiet.
    Settling,
    /// The kernel is reclaiming.
    Reclaiming,
    /// The pages are out; the app is woken at the end.
    Holding(Reclaim),
    /// The app was woken: the host records its frames now.
    Woken(Reclaim),
    /// It cannot run here.
    Refused(Refusal),
    /// It failed.
    Failed(RehearsalError),
}

impl Phase {
    /// What it is doing, in a few words.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Checking => "checking the cgroup",
            Self::Settling => "waiting for the app to go quiet",
            Self::Reclaiming => "reclaiming",
            Self::Holding(_) => "holding the pages out",
            Self::Woken(_) => "recording the switch-back",
            Self::Refused(_) => "refused",
            Self::Failed(_) => "failed",
        }
    }

    /// Whether the thread is done: woken, refused or failed.
    pub fn is_done(&self) -> bool {
        matches!(self, Self::Woken(_) | Self::Refused(_) | Self::Failed(_))
    }
}

/// The most phase changes a rehearsal sends: one per [`Phase`] it can reach, with room to spare.
const PHASES_MAX: usize = 8;

/// A rehearsal running on its own thread; the host polls [`Rehearsal::phase`] each frame.
#[derive(Debug)]
pub struct Rehearsal {
    settings: RehearsalSettings,
    phases: Receiver<Phase>,
    phase: Phase,
    /// Its drop ends the thread's wait; a reclaim that runs is not cut short, so the thread is not joined.
    _stop: SyncSender<()>,
}

/// The rehearsal's thread: sends each phase and wakes the host.
struct Worker<W> {
    settings: RehearsalSettings,
    phases: SyncSender<Phase>,
    wake: W,
    /// Hangs up when the host drops the rehearsal.
    stopped: Receiver<()>,
}

impl<W: Fn()> Worker<W> {
    fn set(&self, phase: Phase) {
        // A frame while the pages go out or stay out would fault them back before the switch-back.
        let wake = !matches!(phase, Phase::Reclaiming | Phase::Holding(_));
        // The host dropped the rehearsal: nobody is left to tell.
        if self.phases.send(phase).is_ok() && wake {
            (self.wake)();
        }
    }

    /// Waits `time`; `false` as soon as the host dropped the rehearsal.
    fn wait(&self, time: Duration) -> bool {
        self.stopped.recv_timeout(time) == Err(RecvTimeoutError::Timeout)
    }

    fn run(&self) {
        if let Err(e) = self.settings.validate() {
            self.set(Phase::Refused(Refusal::Settings(e)));
            return;
        }
        let target = match Target::check() {
            Ok(t) => t,
            Err(r) => {
                self.set(Phase::Refused(r));
                return;
            }
        };
        self.set(Phase::Settling);
        if !self.wait(self.settings.settle) {
            return;
        }
        self.set(Phase::Reclaiming);
        match target.reclaim(&self.settings) {
            Ok(r) => {
                self.set(Phase::Holding(r));
                if self.wait(self.settings.hold) {
                    self.set(Phase::Woken(r));
                }
            }
            Err(e) => self.set(Phase::Failed(e)),
        }
    }
}

impl Rehearsal {
    /// Start one: check, settle, reclaim, hold, wake. `wake` runs on the rehearsal's thread after a phase
    /// change (the host's repaint request), so the host shows the progress and records the switch-back; not
    /// while reclaiming and holding, where a frame would fault the pages back in.
    pub fn start(settings: RehearsalSettings, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, phases) = sync_channel(PHASES_MAX);
        let (stop, stopped) = sync_channel(1);
        let worker = Worker {
            settings,
            phases: tx,
            wake,
            stopped,
        };
        let spawned = std::thread::Builder::new()
            .name("ve_os rehearsal".to_owned())
            .spawn(move || worker.run());
        let phase = match spawned {
            Ok(_) => Phase::Checking,
            Err(e) => Phase::Failed(RehearsalError::Thread(e)),
        };
        Self {
            settings,
            phases,
            phase,
            _stop: stop,
        }
    }

    /// Its settings.
    pub fn settings(&self) -> &RehearsalSettings {
        &self.settings
    }

    /// Where it is now: takes the phase changes sent since the last call.
    pub fn phase(&mut self) -> &Phase {
        while let Ok(p) = self.phases.try_recv() {
            self.phase = p;
        }
        &self.phase
    }

    /// Where it is now, owned: for the host to keep a done phase's outcome.
    pub fn into_phase(mut self) -> Phase {
        self.phase();
        self.phase
    }
}

/// One frame after the wake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameRow {
    /// When it began, after the first frame's begin.
    pub at: Duration,
    /// Its CPU time: the host's measure of the whole frame (ui, tessellation, paint) when it gives one, else
    /// the ui alone.
    pub cpu: Duration,
    /// The UI thread's faults in it.
    pub faults: Faults,
}

/// What a switch-back cost: the reclaim and the frames after the wake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchBack {
    /// What the reclaim did.
    pub reclaim: Reclaim,
    /// The frames, in order.
    pub frames: Vec<FrameRow>,
    /// The process's swapped-out memory after the last frame.
    pub swap_after_bytes: Option<u64>,
}

impl SwitchBack {
    /// The faults of every frame together.
    pub fn faults(&self) -> Faults {
        self.frames.iter().fold(Faults::default(), |a, f| Faults {
            minflt: a.minflt + f.faults.minflt,
            majflt: a.majflt + f.faults.majflt,
        })
    }
}

fn mib(bytes: u64) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a size shown in MiB")]
    let b = bytes as f64;
    b / f64::from(1 << 20)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

impl std::fmt::Display for SwitchBack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let r = &self.reclaim;
        let less = match r.reclaimed {
            Reclaimed::All => "",
            Reclaimed::Less => " (less than asked: all it could)",
        };
        writeln!(
            f,
            "reclaim: {:.1} ms{less}; swapped {:.1} -> {:.1} MiB, resident {:.1} -> {:.1} MiB, swap free {:.1} MiB",
            ms(r.took),
            mib(r.before.swap_bytes),
            mib(r.after.swap_bytes),
            mib(r.before.rss_bytes),
            mib(r.after.rss_bytes),
            mib(r.swap_free_bytes),
        )?;
        writeln!(f, "frame     at ms    cpu ms  majflt  minflt")?;
        for (i, row) in self.frames.iter().enumerate() {
            writeln!(
                f,
                "{i:>5} {:>9.1} {:>9.2} {:>7} {:>7}",
                ms(row.at),
                ms(row.cpu),
                row.faults.majflt,
                row.faults.minflt
            )?;
        }
        let total = self.faults();
        write!(
            f,
            "total: {} frames, {} major and {} minor faults",
            self.frames.len(),
            total.majflt,
            total.minflt
        )?;
        if let Some(swap) = self.swap_after_bytes {
            write!(f, "; {:.1} MiB still swapped", mib(swap))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_cgroup_of_this_process_alone_is_taken() {
        assert_eq!(alone(&[42], 42), Ok(()));
        assert_eq!(alone(&[41, 42, 43], 42), Err(vec![41, 43]));
        // An empty list means this process is elsewhere: nothing to refuse for others.
        assert_eq!(alone(&[], 42), Ok(()));
    }

    #[test]
    fn settings_out_of_range_are_named() {
        assert!(RehearsalSettings::default().validate().is_ok());
        let s = RehearsalSettings {
            swappiness: 201,
            ..RehearsalSettings::default()
        };
        assert!(s.validate().unwrap_err().contains("swappiness"));
        let s = RehearsalSettings {
            frames: 0,
            ..RehearsalSettings::default()
        };
        assert!(s.validate().is_err());
        for record_limit in [Duration::ZERO, WAIT_MAX + Duration::from_secs(1)] {
            let s = RehearsalSettings {
                record_limit,
                ..RehearsalSettings::default()
            };
            assert!(s.validate().is_err(), "{record_limit:?}");
        }
    }

    #[test]
    fn the_report_has_a_row_per_frame_and_the_totals() {
        let status = |swap_mib: u64, rss_mib: u64| Status {
            swap_bytes: swap_mib << 20,
            rss_bytes: rss_mib << 20,
            ..Status::default()
        };
        let report = SwitchBack {
            reclaim: Reclaim {
                reclaimed: Reclaimed::Less,
                before: status(0, 120),
                after: status(27, 93),
                took: Duration::from_millis(40),
                swap_free_bytes: 1 << 30,
            },
            frames: vec![
                FrameRow {
                    at: Duration::ZERO,
                    cpu: Duration::from_millis(850),
                    faults: Faults {
                        minflt: 900,
                        majflt: 6000,
                    },
                },
                FrameRow {
                    at: Duration::from_millis(900),
                    cpu: Duration::from_millis(4),
                    faults: Faults {
                        minflt: 3,
                        majflt: 0,
                    },
                },
            ],
            swap_after_bytes: Some(2 << 20),
        };
        let text = report.to_string();
        assert!(text.contains("less than asked"), "{text}");
        assert!(text.contains("swapped 0.0 -> 27.0 MiB"), "{text}");
        assert!(
            text.contains("    0       0.0    850.00    6000     900"),
            "{text}"
        );
        assert!(
            text.ends_with(
                "total: 2 frames, 6000 major and 903 minor faults; 2.0 MiB still swapped"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_rehearsal_out_of_range_is_refused_and_wakes_the_host() {
        let (woke, wakes) = sync_channel(PHASES_MAX);
        let settings = RehearsalSettings {
            frames: 0,
            ..RehearsalSettings::default()
        };
        let mut r = Rehearsal::start(settings, move || woke.send(()).unwrap());
        wakes.recv().unwrap();
        let phase = r.phase();
        assert!(
            matches!(phase, Phase::Refused(Refusal::Settings(_))),
            "{phase:?}"
        );
        assert!(phase.is_done());
    }

    #[test]
    fn a_dropped_rehearsal_ends_the_wait() {
        let (tx, _phases) = sync_channel(PHASES_MAX);
        let (stop, stopped) = sync_channel(1);
        let worker = Worker {
            settings: RehearsalSettings::default(),
            phases: tx,
            wake: || {},
            stopped,
        };
        assert!(worker.wait(Duration::ZERO), "the time passed");
        drop(stop);
        assert!(!worker.wait(Duration::from_secs(3600)));
    }

    /// A frame while the pages are out would fault them back: the host is not woken for those phases.
    #[test]
    fn the_host_is_not_woken_while_the_pages_go_out() {
        let (tx, phases) = sync_channel(PHASES_MAX);
        let wakes = std::cell::Cell::new(0);
        let worker = Worker {
            settings: RehearsalSettings::default(),
            phases: tx,
            wake: || wakes.set(wakes.get() + 1),
            stopped: sync_channel(1).1,
        };
        let r = Reclaim {
            reclaimed: Reclaimed::All,
            before: Status::default(),
            after: Status::default(),
            took: Duration::ZERO,
            swap_free_bytes: 0,
        };
        worker.set(Phase::Settling);
        assert_eq!(wakes.get(), 1);
        worker.set(Phase::Reclaiming);
        worker.set(Phase::Holding(r));
        assert_eq!(wakes.get(), 1);
        worker.set(Phase::Woken(r));
        assert_eq!(wakes.get(), 2);
        assert_eq!(phases.try_iter().count(), 4, "every phase is sent");
    }

    #[test]
    fn a_refusal_says_what_to_do() {
        let r = Refusal::NotAlone {
            cgroup: "/user.slice/x.scope".to_owned(),
            others: vec![1, 2],
        };
        let text = r.to_string();
        assert!(text.contains("2 other processes"), "{text}");
        assert!(text.contains("scope of its own"), "{text}");
    }
}
