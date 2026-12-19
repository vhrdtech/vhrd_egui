//! Crash notes: what the watching launcher writes when a release ends without a clean quit, and what the next
//! start of the app shows once.
//!
//! ```text
//! ROOT/crashes/000001797659787-0.28.0-ef34aa1.toml   time, release, how it ended, the tail of its stderr
//! ROOT/state.toml                                     crash = "000001797659787-0.28.0-ef34aa1" until shown
//! ```
//!
//! 1. The launcher calls [`record`] after a crash: the note is written, the oldest notes beyond `notes_max` go, and
//!    `state.toml` names the new note as not yet shown.
//! 2. The app calls [`take_unseen`] at its next start and shows the note once ("closed unexpectedly").

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::{Duration, SystemTime};

use crate::flat::{FLAT_BYTES_MAX, Flat};
use crate::install::{Install, StateError, write_atomic};
use crate::state::{ReleaseId, SCHEMA};

/// The folder of crash notes in the install's root.
pub const CRASHES: &str = "crashes";
/// Crash notes kept, by default.
pub const NOTES_MAX_DEFAULT: usize = 8;
/// Bytes of a release's stderr a note keeps, by default.
pub const STDERR_TAIL_BYTES_DEFAULT: usize = 16 * 1024;
/// The header of a crash note.
const NOTE_HEADER: &str = "A crash of this app, as its launcher saw it.";
/// Digits of the time in a note's name, so names sort by time.
const TIME_DIGITS: usize = 15;
/// Notes written in one second for one release before the launcher gives up on a free name.
const SAME_SECOND_MAX: u32 = 100;

/// How a release's process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It exited with this code; on Windows the 32 bits of the exit code, which an exception sets.
    Code(u32),
    /// A signal ended it (Unix).
    Signal(u32),
}

/// Windows exit codes at and above this are exception (`NTSTATUS` error) codes, such as `0xC0000005`.
const WINDOWS_EXCEPTION_MIN: u32 = 0xC000_0000;

impl Ended {
    /// How `status` ended.
    pub fn of(status: ExitStatus) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt as _;
            if let Some(signal) = status.signal() {
                return Self::Signal(signal.cast_unsigned());
            }
        }
        // Without a signal a status has a code, so the fallback is never taken.
        Self::Code(status.code().unwrap_or(-1).cast_unsigned())
    }

    /// The exit code a launcher passes on for this end: the code itself, `128 + N` for signal `N` as shells
    /// report it, and failure for a code that does not fit a byte (a Windows exception).
    pub fn launcher_code(self) -> u8 {
        let code = match self {
            Self::Code(c) => c,
            Self::Signal(s) => s.saturating_add(128),
        };
        u8::try_from(code).unwrap_or(1)
    }
}

impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Code(c) if c >= WINDOWS_EXCEPTION_MIN => write!(f, "exception {c:#010X}"),
            Self::Code(c) => write!(f, "exit code {c}"),
            Self::Signal(s) => match signal_name(s) {
                Some(name) => write!(f, "signal {s} ({name})"),
                None => write!(f, "signal {s}"),
            },
        }
    }
}

/// The name of signal `n` where it is the same on Linux and macOS.
fn signal_name(n: u32) -> Option<&'static str> {
    Some(match n {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        4 => "SIGILL",
        5 => "SIGTRAP",
        6 => "SIGABRT",
        8 => "SIGFPE",
        9 => "SIGKILL",
        11 => "SIGSEGV",
        13 => "SIGPIPE",
        14 => "SIGALRM",
        15 => "SIGTERM",
        _ => return None,
    })
}

/// One crash: when, which release, how it ended, what it said last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashNote {
    /// When the launcher saw the release end.
    pub time: SystemTime,
    /// The release that crashed.
    pub release: ReleaseId,
    /// How it ended.
    pub ended: Ended,
    /// The last bytes it wrote to stderr, cut at a line start where one is in them.
    pub stderr_tail: String,
}

impl CrashNote {
    fn to_flat(&self) -> Flat {
        let mut flat = Flat::default();
        flat.set_int("schema", SCHEMA);
        flat.set_int("time", secs(self.time));
        flat.set_str("release", Some(self.release.as_str()));
        match self.ended {
            Ended::Code(c) => flat.set_int("exit_code", u64::from(c)),
            Ended::Signal(s) => flat.set_int("signal", u64::from(s)),
        }
        flat.set_str("ended", Some(&self.ended.to_string()));
        flat.set_str("stderr_tail", Some(&self.stderr_tail));
        flat
    }

    fn from_flat(flat: &Flat) -> Result<Self, &'static str> {
        if flat.int("schema")? != Some(SCHEMA) {
            return Err("no schema this version knows");
        }
        let small = |v: u64| u32::try_from(v).map_err(|_| "a code over 32 bits");
        let ended = match (flat.int("exit_code")?, flat.int("signal")?) {
            (Some(c), None) => Ended::Code(small(c)?),
            (None, Some(s)) => Ended::Signal(small(s)?),
            _ => return Err("neither an exit code nor a signal"),
        };
        Ok(Self {
            time: SystemTime::UNIX_EPOCH + Duration::from_secs(flat.int("time")?.unwrap_or(0)),
            release: ReleaseId::new(flat.str("release")?.ok_or("no release")?)
                .map_err(|_| "a malformed release id")?,
            ended,
            stderr_tail: flat.str("stderr_tail")?.unwrap_or_default().to_owned(),
        })
    }

    /// The note at `path`.
    ///
    /// # Errors
    ///
    /// The file is missing, unreadable or malformed.
    pub fn read(path: &Path) -> Result<Self, StateError> {
        let flat = crate::install::read_flat(path)?.ok_or_else(|| StateError::Malformed {
            path: path.to_owned(),
            problem: "missing".to_owned(),
        })?;
        Self::from_flat(&flat).map_err(|p| StateError::Malformed {
            path: path.to_owned(),
            problem: p.to_owned(),
        })
    }

    /// The note's text, its tail shortened until the file fits the reader's cap.
    fn render(&self) -> String {
        let mut note = self.clone();
        loop {
            let text = note.to_flat().render(NOTE_HEADER);
            if text.len() <= FLAT_BYTES_MAX || note.stderr_tail.is_empty() {
                return text;
            }
            let half = note.stderr_tail.len() / 2;
            note.stderr_tail = tail_text(note.stderr_tail.as_bytes(), half);
        }
    }
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The last `max` bytes of `bytes` as text: invalid UTF-8 replaced, and started at the first line break when
/// the cut fell inside a line and a break follows.
pub fn tail_text(bytes: &[u8], max: usize) -> String {
    let start = bytes.len().saturating_sub(max);
    let tail = bytes.get(start..).unwrap_or_default();
    let tail = if start > 0 {
        match tail.iter().position(|&b| b == b'\n') {
            Some(nl) => tail.get(nl + 1..).unwrap_or_default(),
            None => tail,
        }
    } else {
        tail
    };
    String::from_utf8_lossy(tail).into_owned()
}

/// The folder of crash notes of `install`.
pub fn dir(install: &Install) -> PathBuf {
    install.root().join(CRASHES)
}

/// Writes `note`, keeps the newest `notes_max` notes (at least the new one), and names it in `state.toml` as not
/// yet shown. Returns the note's path.
///
/// # Errors
///
/// The note could not be written, or the state could not be changed.
pub fn record(
    install: &Install,
    note: &CrashNote,
    notes_max: usize,
) -> Result<PathBuf, StateError> {
    let dir = dir(install);
    fs::create_dir_all(&dir).map_err(|source| StateError::Io {
        path: dir.clone(),
        source,
    })?;
    let base = format!("{:0TIME_DIGITS$}-{}", secs(note.time), note.release);
    let name = (1..=SAME_SECOND_MAX)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|name| !dir.join(format!("{name}.toml")).exists())
        .ok_or_else(|| StateError::Io {
            path: dir.join(format!("{base}.toml")),
            source: io::Error::new(io::ErrorKind::AlreadyExists, "no free note name"),
        })?;
    let path = dir.join(format!("{name}.toml"));
    write_atomic(&path, note.render().as_bytes())?;
    prune(&dir, notes_max.max(1))?;
    install.update(|state| {
        state.crash = Some(name);
        Ok::<_, StateError>(())
    })?;
    Ok(path)
}

/// The crash notes in `dir`, oldest first.
fn notes(dir: &Path) -> Result<Vec<PathBuf>, StateError> {
    let io_err = |source| StateError::Io {
        path: dir.to_owned(),
        source,
    };
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(io_err)? {
        let path = entry.map_err(io_err)?.path();
        if path.extension().is_some_and(|e| e == "toml") {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Removes the oldest notes beyond `keep`.
fn prune(dir: &Path, keep: usize) -> Result<(), StateError> {
    let paths = notes(dir)?;
    let extra = paths.len().saturating_sub(keep);
    for path in paths.iter().take(extra) {
        fs::remove_file(path).map_err(|source| StateError::Io {
            path: path.clone(),
            source,
        })?;
    }
    Ok(())
}

/// The crash not yet shown, with its note's path, cleared so it is shown once. `None` when there is none or its
/// note is gone.
///
/// # Errors
///
/// The state could not be changed, or the note is unreadable or malformed.
pub fn take_unseen(install: &Install) -> Result<Option<(PathBuf, CrashNote)>, StateError> {
    let Some(name) = install.update(|state| Ok::<_, StateError>(state.crash.take()))? else {
        return Ok(None);
    };
    let path = dir(install).join(format!("{name}.toml"));
    if !path.is_file() {
        return Ok(None);
    }
    CrashNote::read(&path).map(|note| Some((path, note)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> ReleaseId {
        ReleaseId::new(s).expect("a test id")
    }

    fn note(secs: u64, tail: &str) -> CrashNote {
        CrashNote {
            time: SystemTime::UNIX_EPOCH + Duration::from_secs(secs),
            release: id("0.2.0"),
            ended: Ended::Signal(6),
            stderr_tail: tail.to_owned(),
        }
    }

    #[test]
    fn ends_read_as_people_and_shells_say_them() {
        assert_eq!(Ended::Code(101).to_string(), "exit code 101");
        assert_eq!(Ended::Signal(6).to_string(), "signal 6 (SIGABRT)");
        assert_eq!(Ended::Signal(64).to_string(), "signal 64");
        assert_eq!(Ended::Code(0xC000_0005).to_string(), "exception 0xC0000005");
        assert_eq!(Ended::Code(101).launcher_code(), 101);
        assert_eq!(Ended::Signal(15).launcher_code(), 143);
        assert_eq!(Ended::Code(0xC000_0409).launcher_code(), 1);
    }

    #[test]
    fn a_tail_starts_at_a_line() {
        assert_eq!(tail_text(b"one\ntwo\nthree\n", 64), "one\ntwo\nthree\n");
        assert_eq!(tail_text(b"one\ntwo\nthree\n", 9), "three\n");
        assert_eq!(tail_text(b"abcdef", 3), "def", "no break: the bytes as cut");
        assert_eq!(tail_text(b"ab\xffc", 2), "\u{fffd}c");
    }

    #[test]
    fn a_note_is_recorded_shown_once_and_old_ones_go() {
        let dir = tempfile::tempdir().expect("a scratch root");
        let install = Install::new(dir.path(), "app");
        let mut paths = Vec::new();
        for n in 0..4 {
            paths.push(
                record(&install, &note(100 + n, "panicked at\n\"x\"\n"), 3).expect("recorded"),
            );
        }
        assert!(!paths[0].exists(), "the oldest beyond 3 went");
        assert!(paths[1..].iter().all(|p| p.exists()));
        let (path, shown) = take_unseen(&install).expect("readable").expect("a crash");
        assert_eq!(path, paths[3]);
        assert_eq!(shown, note(103, "panicked at\n\"x\"\n"));
        assert_eq!(take_unseen(&install).expect("readable"), None, "shown once");
    }

    #[test]
    fn notes_of_one_second_get_their_own_names() {
        let dir = tempfile::tempdir().expect("a scratch root");
        let install = Install::new(dir.path(), "app");
        let a = record(&install, &note(5, "a"), 8).expect("recorded");
        let b = record(&install, &note(5, "b"), 8).expect("recorded");
        assert_ne!(a, b);
        assert_eq!(CrashNote::read(&a).expect("a").stderr_tail, "a");
        assert_eq!(CrashNote::read(&b).expect("b").stderr_tail, "b");
    }

    #[test]
    fn a_huge_tail_is_shortened_to_fit_the_reader() {
        let dir = tempfile::tempdir().expect("a scratch root");
        let install = Install::new(dir.path(), "app");
        let tail = "\u{1b}[31mred\u{1b}[0m\n".repeat(8000);
        let path = record(&install, &note(1, &tail), 8).expect("recorded");
        let read = CrashNote::read(&path).expect("it parses back");
        assert!(!read.stderr_tail.is_empty() && tail.ends_with(&read.stderr_tail));
    }
}
