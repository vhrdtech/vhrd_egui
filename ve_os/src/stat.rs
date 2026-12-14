//! A task's page faults and CPU time: `/proc/PID/task/TID/stat`, and [`ThreadFaults`], the calling thread's
//! faults read cheaply enough for every frame.

use std::path::Path;

use crate::error::{ParseError, ReadError, number, read_text};

/// `/proc/PID/stat` is one line of about 300 bytes; more is not read.
pub const STAT_BYTES_MAX: usize = 1024;

/// The fields of `/proc/PID/stat` (a process: all its threads) or `/proc/PID/task/TID/stat` (one thread) this
/// crate reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskStat {
    /// Minor faults: pages mapped without I/O (first touch, page cache hits, copy on write).
    pub minflt: u64,
    /// Major faults: pages that had to be read in, from swap (zram included) or from a file.
    pub majflt: u64,
    /// CPU time in user mode, in clock ticks ([`clock_ticks_per_second`]).
    pub utime_ticks: u64,
    /// CPU time in the kernel, in clock ticks.
    pub stime_ticks: u64,
    /// The process's threads.
    pub threads: u64,
}

impl TaskStat {
    /// The faults alone.
    pub fn faults(&self) -> Faults {
        Faults {
            minflt: self.minflt,
            majflt: self.majflt,
        }
    }

    /// User and kernel time, in clock ticks.
    pub fn cpu_ticks(&self) -> u64 {
        self.utime_ticks.saturating_add(self.stime_ticks)
    }
}

/// Page fault counts since a task started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    /// Minor faults: no I/O.
    pub minflt: u64,
    /// Major faults: a page read in from swap or a file.
    pub majflt: u64,
}

impl Faults {
    /// The faults since `earlier`; a count that went back (another task) gives 0.
    pub fn since(&self, earlier: &Self) -> Self {
        Self {
            minflt: self.minflt.saturating_sub(earlier.minflt),
            majflt: self.majflt.saturating_sub(earlier.majflt),
        }
    }
}

/// Parse a stat line. The command name between the parentheses may hold spaces and parentheses itself, so the
/// fields are counted from the last `)`.
pub fn parse_stat(line: &[u8]) -> Result<TaskStat, ParseError> {
    let close = line
        .iter()
        .rposition(|&b| b == b')')
        .ok_or(ParseError::Missing("comm"))?;
    let rest = line.get(close + 1..).ok_or(ParseError::Missing("state"))?;
    // Only digits, signs, spaces and the state letter follow the name.
    let rest = std::str::from_utf8(rest).map_err(|_| ParseError::Missing("state"))?;
    // Field 3 (state) is the first after the name; the numbers are the man page's (proc_pid_stat(5)).
    let mut fields = rest.split_ascii_whitespace();
    let mut nth = |n: usize| fields.nth(n);
    let minflt = number("minflt", nth(7))?;
    let majflt = number("majflt", nth(1))?;
    let utime_ticks = number("utime", nth(1))?;
    let stime_ticks = number("stime", nth(0))?;
    let threads = number("num_threads", nth(4))?;
    Ok(TaskStat {
        minflt,
        majflt,
        utime_ticks,
        stime_ticks,
        threads,
    })
}

/// Read and parse a stat file.
pub fn read_stat(path: &Path) -> Result<TaskStat, ReadError> {
    let text = read_text(path, STAT_BYTES_MAX as u64)?;
    parse_stat(text.as_bytes()).map_err(|e| ReadError::parse(path, e))
}

/// The kernel's clock ticks per second, the unit of the CPU times in stat files (100 on common Linux builds).
#[cfg(unix)]
pub fn clock_ticks_per_second() -> u64 {
    rustix::param::clock_ticks_per_second()
}

/// Not on Unix: no stat file to read, so Linux's common 100, which only the parsers use.
#[cfg(not(unix))]
pub fn clock_ticks_per_second() -> u64 {
    100
}

/// The faults of the thread that opened it, read without allocating: for a counter per frame.
///
/// It keeps `/proc/thread-self/stat` open and reads it again from the start, one system call of a few
/// microseconds. Open it on the thread to watch (the UI thread); a read from another thread still reads the
/// opening thread.
#[derive(Debug)]
pub struct ThreadFaults {
    file: std::fs::File,
    buf: [u8; STAT_BYTES_MAX],
}

impl ThreadFaults {
    /// The procfs file of the calling thread.
    pub const PATH: &'static str = "/proc/thread-self/stat";

    /// Open the calling thread's stat file; fails where there is no procfs (not Linux).
    pub fn open() -> Result<Self, ReadError> {
        let file = std::fs::File::open(Self::PATH).map_err(|source| ReadError::Io {
            path: Self::PATH.into(),
            source,
        })?;
        Ok(Self {
            file,
            buf: [0; STAT_BYTES_MAX],
        })
    }

    /// The thread's faults since it started.
    pub fn read(&mut self) -> Result<Faults, ReadError> {
        let path = Path::new(Self::PATH);
        let n = read_at_start(&self.file, &mut self.buf).map_err(|source| ReadError::Io {
            path: path.to_owned(),
            source,
        })?;
        if n == self.buf.len() {
            return Err(ReadError::TooLarge {
                path: path.to_owned(),
                max_bytes: STAT_BYTES_MAX as u64,
            });
        }
        let line = self.buf.get(..n).unwrap_or_default();
        parse_stat(line)
            .map(|s| s.faults())
            .map_err(|e| ReadError::parse(path, e))
    }
}

fn read_at_start(file: &std::fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    read_at(file, buf, 0)
}

/// Read from `offset` without moving the file's position (`pread`); several threads may share the file.
#[cfg(unix)]
pub(crate) fn read_at(file: &std::fs::File, buf: &mut [u8], offset: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, buf, offset)
}

/// Not on Unix: no procfs to read.
#[cfg(not(unix))]
pub(crate) fn read_at(
    _file: &std::fs::File,
    _buf: &mut [u8],
    _offset: u64,
) -> std::io::Result<usize> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thread of a GUI app, captured from `/proc/PID/task/TID/stat`.
    const STAT: &str = "3425852 (ve_demo) S 3425850 3425852 3425850 0 -1 4194304 18734 0 212 0 431 97 0 0 20 \
                        0 23 0 102125378 6361088 541 18446744073709551615 1 1 0 0 0 0 0 0 0 0 0 0 17 6 0 0 0 0 0";

    #[test]
    fn stat_fields_are_counted_from_the_name() {
        let s = parse_stat(STAT.as_bytes()).unwrap();
        assert_eq!(
            s,
            TaskStat {
                minflt: 18734,
                majflt: 212,
                utime_ticks: 431,
                stime_ticks: 97,
                threads: 23,
            }
        );
        assert_eq!(s.cpu_ticks(), 528);
    }

    #[test]
    fn a_name_with_spaces_and_parentheses_does_not_shift_the_fields() {
        let odd = STAT.replace("(ve_demo)", "(a ) b (c))");
        assert_eq!(parse_stat(odd.as_bytes()), parse_stat(STAT.as_bytes()));
    }

    #[test]
    fn a_cut_line_names_the_missing_field() {
        let cut = "1 (x) S 0 1 1 0 -1 0 5 0";
        assert_eq!(
            parse_stat(cut.as_bytes()),
            Err(ParseError::Missing("majflt"))
        );
        assert_eq!(parse_stat(b"no name"), Err(ParseError::Missing("comm")));
    }

    #[test]
    fn faults_since_never_go_negative() {
        let a = Faults {
            minflt: 10,
            majflt: 3,
        };
        let b = Faults {
            minflt: 15,
            majflt: 1,
        };
        assert_eq!(
            b.since(&a),
            Faults {
                minflt: 5,
                majflt: 0
            }
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_thread_counts_faults_when_it_touches_new_pages() {
        let mut faults = ThreadFaults::open().unwrap();
        let before = faults.read().unwrap();
        // Fresh pages: each first touch is a minor fault.
        let pages = vec![1u8; 64 * 4096];
        assert!(pages.iter().step_by(4096).all(|&b| b == 1));
        let after = faults.read().unwrap();
        assert!(after.minflt > before.minflt, "{before:?} {after:?}");
    }
}
