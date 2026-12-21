//! Watching another process across a switch-back: its main thread's faults and CPU, its resident and swapped
//! memory, sampled at an interval. The engine of the `ve_os watch` command; it needs no change in the app.

use std::path::PathBuf;
use std::time::Duration;

use crate::error::{ReadError, read_text};
use crate::stat::{Faults, TaskStat, clock_ticks_per_second, read_stat};
use crate::status::{Status, read_status};
use web_time::Instant;

/// `/proc/PID/comm` holds at most 16 bytes; more is not read.
const COMM_BYTES_MAX: u64 = 64;

/// The most processes [`find_by_name`] looks at.
pub const PROCESSES_MAX: usize = 1_000_000;

/// A process to watch: its main thread (the UI thread of an eframe app) and the whole process's memory.
#[derive(Clone, Debug)]
pub struct Watched {
    pid: u32,
    stat: PathBuf,
    status: PathBuf,
    ticks_per_s: u64,
}

/// One reading of a watched process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// When it was taken.
    pub at: Instant,
    /// The main thread's stat.
    pub main: TaskStat,
    /// The process's memory.
    pub status: Status,
}

impl Watched {
    /// The process `pid`.
    pub fn new(pid: u32) -> Self {
        Self {
            pid,
            stat: PathBuf::from(format!("/proc/{pid}/task/{pid}/stat")),
            status: PathBuf::from(format!("/proc/{pid}/status")),
            ticks_per_s: clock_ticks_per_second(),
        }
    }

    /// Its process id.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Read it now; fails once the process is gone.
    pub fn read(&self) -> Result<Reading, ReadError> {
        let at = Instant::now();
        Ok(Reading {
            at,
            main: read_stat(&self.stat)?,
            status: read_status(&self.status)?,
        })
    }

    /// What happened between two readings.
    pub fn sample(&self, start: &Reading, prev: &Reading, next: &Reading) -> Sample {
        let interval = next.at.saturating_duration_since(prev.at);
        let ticks = next.main.cpu_ticks().saturating_sub(prev.main.cpu_ticks());
        #[expect(clippy::cast_precision_loss, reason = "ticks of one interval")]
        let cpu = Duration::from_secs_f64(ticks as f64 / self.ticks_per_s.max(1) as f64);
        Sample {
            elapsed: next.at.saturating_duration_since(start.at),
            interval,
            faults: next.main.faults().since(&prev.main.faults()),
            cpu,
            rss_bytes: next.status.rss_bytes,
            swap_bytes: next.status.swap_bytes,
        }
    }
}

/// One interval of a watch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    /// Its end, after the watch began.
    pub elapsed: Duration,
    /// How long it was.
    pub interval: Duration,
    /// The main thread's faults in it.
    pub faults: Faults,
    /// The main thread's CPU time in it, at the kernel's clock tick (10 ms on common builds).
    pub cpu: Duration,
    /// The process's resident memory at its end.
    pub rss_bytes: u64,
    /// The process's swapped-out memory at its end.
    pub swap_bytes: u64,
}

impl Sample {
    /// Whether the main thread did anything: faulted or ran.
    pub fn is_busy(&self) -> bool {
        self.faults.majflt > 0 || self.faults.minflt > 0 || !self.cpu.is_zero()
    }

    /// The main thread's share of one core over the interval, 0 to 1.
    pub fn cpu_share(&self) -> f32 {
        if self.interval.is_zero() {
            return 0.0;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a share shown with one decimal"
        )]
        let share = (self.cpu.as_secs_f64() / self.interval.as_secs_f64()) as f32;
        share
    }
}

/// A watch's totals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// How long it ran.
    pub elapsed: Duration,
    /// The main thread's faults.
    pub faults: Faults,
    /// The main thread's CPU time.
    pub cpu: Duration,
    /// The most swapped out at any sample.
    pub swap_max_bytes: u64,
    /// The least swapped out at any sample.
    pub swap_min_bytes: Option<u64>,
    /// The sample with the most major faults.
    pub worst: Option<Sample>,
}

impl Totals {
    /// Add a sample.
    pub fn add(&mut self, s: &Sample) {
        self.elapsed = s.elapsed;
        self.faults.majflt += s.faults.majflt;
        self.faults.minflt += s.faults.minflt;
        self.cpu += s.cpu;
        self.swap_max_bytes = self.swap_max_bytes.max(s.swap_bytes);
        self.swap_min_bytes = Some(
            self.swap_min_bytes
                .map_or(s.swap_bytes, |m| m.min(s.swap_bytes)),
        );
        if self.worst.is_none_or(|w| s.faults.majflt > w.faults.majflt) {
            self.worst = Some(*s);
        }
    }
}

/// A running process: its id and command name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    /// Its id.
    pub pid: u32,
    /// Its command name (`/proc/PID/comm`): the executable's name cut to 15 bytes, or what it set.
    pub comm: String,
}

/// The longest command name the kernel keeps; longer names are cut to it.
pub const COMM_LEN_MAX: usize = 15;

/// The running processes, lowest id first, at most [`PROCESSES_MAX`].
pub fn processes() -> Result<Vec<Process>, ReadError> {
    let proc = std::path::Path::new("/proc");
    let entries = std::fs::read_dir(proc).map_err(|source| ReadError::Io {
        path: proc.to_owned(),
        source,
    })?;
    let mut found = Vec::new();
    for entry in entries.take(PROCESSES_MAX).flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        // A process may end between the listing and the read.
        if let Ok(comm) = read_text(&entry.path().join("comm"), COMM_BYTES_MAX) {
            found.push(Process {
                pid,
                comm: comm.trim_end_matches('\n').to_owned(),
            });
        }
    }
    found.sort_unstable_by_key(|p| p.pid);
    Ok(found)
}

/// The ids of the processes whose command name is exactly `name`, lowest first.
pub fn find_by_name(name: &str) -> Result<Vec<u32>, ReadError> {
    Ok(processes()?
        .into_iter()
        .filter(|p| p.comm == name)
        .map(|p| p.pid)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(at: Instant, majflt: u64, ticks: u64, swap: u64) -> Reading {
        Reading {
            at,
            main: TaskStat {
                majflt,
                minflt: majflt * 2,
                utime_ticks: ticks,
                ..TaskStat::default()
            },
            status: Status {
                swap_bytes: swap,
                rss_bytes: 1000,
                ..Status::default()
            },
        }
    }

    #[test]
    fn a_sample_is_the_difference_of_two_readings() {
        let w = Watched {
            ticks_per_s: 100,
            ..Watched::new(1)
        };
        let t0 = Instant::now();
        let a = reading(t0, 10, 50, 4096);
        let b = reading(a.at + Duration::from_millis(100), 70, 55, 1024);
        let s = w.sample(&a, &a, &b);
        assert_eq!(s.interval, Duration::from_millis(100));
        assert_eq!(s.faults.majflt, 60);
        assert_eq!(s.faults.minflt, 120);
        assert_eq!(s.cpu, Duration::from_millis(50));
        assert!((s.cpu_share() - 0.5).abs() < 1e-6);
        assert!(s.is_busy());
        assert_eq!(s.swap_bytes, 1024);
    }

    #[test]
    fn totals_keep_the_worst_sample_and_the_swap_range() {
        let mut t = Totals::default();
        let s = |majflt, swap| Sample {
            faults: Faults { majflt, minflt: 0 },
            swap_bytes: swap,
            ..Sample::default()
        };
        t.add(&s(5, 900));
        t.add(&s(60, 100));
        t.add(&s(2, 0));
        assert_eq!(t.faults.majflt, 67);
        assert_eq!(t.swap_max_bytes, 900);
        assert_eq!(t.swap_min_bytes, Some(0));
        assert_eq!(t.worst.map(|w| w.faults.majflt), Some(60));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_can_be_watched_and_found_by_name() {
        let me = std::process::id();
        let w = Watched::new(me);
        let a = w.read().unwrap();
        let b = w.read().unwrap();
        let s = w.sample(&a, &a, &b);
        assert!(s.rss_bytes > 0);
        let comm = std::fs::read_to_string(format!("/proc/{me}/comm")).unwrap();
        let found = find_by_name(comm.trim_end()).unwrap();
        assert!(found.contains(&me), "{found:?}");
    }
}
