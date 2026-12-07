//! A process's cgroup (v2): which one it is, who else is in it, and `memory.reclaim`.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::error::{ParseError, ReadError, read_text};

/// Where cgroup v2 is mounted.
pub const CGROUP_ROOT: &str = "/sys/fs/cgroup";

/// `/proc/PID/cgroup` holds one line per hierarchy; more is not read.
pub const PROC_CGROUP_BYTES_MAX: u64 = 64 * 1024;

/// The most of `cgroup.procs` read: room for about 100,000 processes.
pub const PROCS_BYTES_MAX: u64 = 1024 * 1024;

/// The cgroup v2 path in a `/proc/PID/cgroup` file: the `0::/path` line. `None` without one (cgroup v1 only,
/// or not Linux).
pub fn parse_proc_cgroup(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|l| l.strip_prefix("0::"))
        .map(str::trim)
        .filter(|p| p.starts_with('/'))
}

/// The process ids of a `cgroup.procs` file.
pub fn parse_procs(text: &str) -> Result<Vec<u32>, ParseError> {
    text.split_ascii_whitespace()
        .map(|p| {
            p.parse().map_err(|source| ParseError::Number {
                field: "pid",
                source,
            })
        })
        .collect()
}

/// What to write into `memory.reclaim`: `bytes`, and a swappiness for this reclaim when given (kernel 6.11+;
/// 200 takes anonymous memory first, as under real pressure on a machine with zram).
pub fn reclaim_request(bytes: u64, swappiness: Option<u32>) -> String {
    match swappiness {
        Some(s) => format!("{bytes} swappiness={s}"),
        None => bytes.to_string(),
    }
}

/// How a reclaim ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reclaimed {
    /// The kernel reclaimed all that was asked.
    All,
    /// It reclaimed less than asked (`EAGAIN`): the cgroup held less that it could take. Not an error.
    Less,
}

/// A cgroup could not be found.
#[derive(Debug)]
pub enum CgroupError {
    /// `/proc/PID/cgroup` could not be read.
    Read(ReadError),
    /// It names no cgroup v2 (cgroup v1 only).
    NotV2,
}

impl std::fmt::Display for CgroupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(e) => e.fmt(f),
            Self::NotV2 => f.write_str("the process is in no cgroup v2"),
        }
    }
}

impl std::error::Error for CgroupError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(e) => Some(e),
            Self::NotV2 => None,
        }
    }
}

/// A cgroup v2 directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cgroup {
    path: String,
    dir: PathBuf,
}

impl Cgroup {
    /// The cgroup of `/proc/PID/cgroup`'s v2 line `path`, under [`CGROUP_ROOT`].
    pub fn at(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            dir: Path::new(CGROUP_ROOT).join(path.trim_start_matches('/')),
        }
    }

    /// The cgroup of this process.
    pub fn of_self() -> Result<Self, CgroupError> {
        Self::from_file(Path::new("/proc/self/cgroup"))
    }

    /// The cgroup of process `pid`.
    pub fn of_pid(pid: u32) -> Result<Self, CgroupError> {
        Self::from_file(&PathBuf::from(format!("/proc/{pid}/cgroup")))
    }

    fn from_file(file: &Path) -> Result<Self, CgroupError> {
        let text = read_text(file, PROC_CGROUP_BYTES_MAX).map_err(CgroupError::Read)?;
        parse_proc_cgroup(&text)
            .map(Self::at)
            .ok_or(CgroupError::NotV2)
    }

    /// Its path in the hierarchy, as `/proc/PID/cgroup` names it.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Its directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The processes in it.
    pub fn procs(&self) -> Result<Vec<u32>, ReadError> {
        let file = self.dir.join("cgroup.procs");
        let text = read_text(&file, PROCS_BYTES_MAX)?;
        parse_procs(&text).map_err(|e| ReadError::parse(&file, e))
    }

    /// Its `memory.reclaim` file.
    pub fn reclaim_file(&self) -> PathBuf {
        self.dir.join("memory.reclaim")
    }

    /// Whether this process may write `memory.reclaim`: opens it for writing and writes nothing.
    pub fn check_reclaim(&self) -> std::io::Result<()> {
        std::fs::OpenOptions::new()
            .write(true)
            .open(self.reclaim_file())
            .map(drop)
    }

    /// Ask the kernel to reclaim `bytes` of the cgroup's memory, with a swappiness for this reclaim when
    /// given. Blocks until the kernel is done (seconds for gigabytes): run it off the UI thread.
    pub fn reclaim(&self, bytes: u64, swappiness: Option<u32>) -> std::io::Result<Reclaimed> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(self.reclaim_file())?;
        match file.write_all(reclaim_request(bytes, swappiness).as_bytes()) {
            Ok(()) => Ok(Reclaimed::All),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(Reclaimed::Less),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_v2_line_names_the_cgroup() {
        let text = "0::/user.slice/user-1001.slice/user@1001.service/app.slice/run-p3325957-i238145332.scope\n";
        let path = parse_proc_cgroup(text).unwrap();
        assert!(path.ends_with(".scope"));
        let cg = Cgroup::at(path);
        assert_eq!(
            cg.dir(),
            Path::new(
                "/sys/fs/cgroup/user.slice/user-1001.slice/user@1001.service/app.slice/run-p3325957-i238145332.scope"
            )
        );
        assert!(cg.reclaim_file().ends_with("memory.reclaim"));
    }

    #[test]
    fn a_v1_only_file_names_no_cgroup() {
        let v1 = "12:memory:/user.slice\n1:name=systemd:/user.slice/session-2.scope\n";
        assert_eq!(parse_proc_cgroup(v1), None);
        // Hybrid: v1 lines and an empty v2 line.
        assert_eq!(parse_proc_cgroup("12:memory:/x\n0::\n"), None);
    }

    #[test]
    fn procs_are_one_pid_per_line() {
        assert_eq!(parse_procs("41\n4242\n"), Ok(vec![41, 4242]));
        assert_eq!(parse_procs(""), Ok(vec![]));
        assert!(parse_procs("41\nx\n").is_err());
    }

    #[test]
    fn the_request_carries_the_swappiness() {
        assert_eq!(
            reclaim_request(1 << 30, Some(200)),
            "1073741824 swappiness=200"
        );
        assert_eq!(reclaim_request(4096, None), "4096");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_is_in_its_cgroup() {
        let cg = Cgroup::of_self().unwrap();
        let procs = cg.procs().unwrap();
        assert!(procs.contains(&std::process::id()), "{procs:?}");
    }
}
