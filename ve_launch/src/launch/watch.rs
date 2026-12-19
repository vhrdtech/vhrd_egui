//! The watching parent of a graphical start: the release runs as a child, its stderr passes through with the tail
//! kept, stop requests reach it, and its end decides between a quit, a restart and a crash note.

use std::io::{self, Read as _, Write as _};
use std::process::{Child, ChildStderr, ExitCode, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

use crate::crash::{self, CrashNote, Ended};

use super::{LaunchError, Launcher, Plan, RESTART_CODE, Stop};

/// How long the launcher waits, after the release ended, for its stderr pipe to close: a process the release
/// left running may hold the pipe open.
const STDERR_DRAIN_MAX: Duration = Duration::from_secs(2);
/// Bytes read from the release's stderr at once.
const READ_CHUNK: usize = 8 * 1024;

/// What the watching launcher keeps and allows; [`Watch::DEFAULT`] for most apps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    /// Crash notes kept in the install's `crashes` folder; the oldest go first.
    pub crash_notes_max: usize,
    /// Bytes of the release's stderr a crash note keeps.
    pub stderr_tail_bytes: usize,
    /// Restarts in a row (the release exiting with [`RESTART_CODE`]) before the launcher stops starting it.
    pub restarts_max: u32,
}

impl Watch {
    /// Eight notes, 16 KiB of stderr each, eight restarts in a row.
    pub const DEFAULT: Self = Self {
        crash_notes_max: crash::NOTES_MAX_DEFAULT,
        stderr_tail_bytes: crash::STDERR_TAIL_BYTES_DEFAULT,
        restarts_max: 8,
    };
}

impl Default for Watch {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What an end of the release means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A clean quit: code 0, a code the app chose, the end of a stop asked for from outside.
    Quit,
    /// The app asked to be started again.
    Restart,
    /// Anything else: a crash note is written.
    Crash,
}

/// Signals that ask a process to quit, so a release they end did not crash: `SIGHUP`, `SIGINT`, `SIGTERM`.
const QUIT_SIGNALS: [u32; 3] = [1, 2, 15];

impl Launcher<'_> {
    /// What the end `ended` of a graphical run means, `stopped` when a stop was asked for from outside meanwhile.
    pub fn verdict(&self, ended: Ended, stopped: bool) -> Verdict {
        match ended {
            Ended::Code(0) => Verdict::Quit,
            _ if stopped => Verdict::Quit,
            Ended::Code(c) if c == u32::from(RESTART_CODE) => Verdict::Restart,
            Ended::Code(c) if u8::try_from(c).is_ok_and(|c| self.exit_codes.contains(&c)) => {
                Verdict::Quit
            }
            Ended::Signal(s) if QUIT_SIGNALS.contains(&s) => Verdict::Quit,
            Ended::Code(_) | Ended::Signal(_) => Verdict::Crash,
        }
    }

    /// Runs a graphical start as the release's watching parent until it quits or crashes, starting it again for
    /// each restart it asks for.
    pub(super) fn watch(
        &self,
        mut plan: Plan,
        say: &mut dyn FnMut(&str),
    ) -> Result<ExitCode, LaunchError> {
        let stop = Stop::start().map_err(LaunchError::Watch)?;
        let mut restarts = 0;
        loop {
            if let Some(code) = stop.stopped() {
                return Ok(ExitCode::from(code));
            }
            let (child, tail) = plan.spawn_watched(self.watch.stderr_tail_bytes)?;
            let status = stop.wait(child).map_err(|source| LaunchError::Start {
                program: plan.program.clone(),
                source,
            })?;
            let ended = Ended::of(status);
            match self.verdict(ended, stop.stopped().is_some()) {
                Verdict::Quit => return Ok(ExitCode::from(ended.launcher_code())),
                Verdict::Restart if restarts < self.watch.restarts_max => {
                    restarts += 1;
                    let exe = plan.launcher.clone();
                    plan = self.plan(&exe, plan.args)?;
                    self.say_fallback(&plan, say);
                }
                Verdict::Restart => {
                    say(&format!(
                        "{}: {restarts} restarts in a row; not starting {} again",
                        self.name, plan.release
                    ));
                    return Ok(ExitCode::FAILURE);
                }
                Verdict::Crash => {
                    let note = CrashNote {
                        time: SystemTime::now(),
                        release: plan.release.clone(),
                        ended,
                        stderr_tail: tail.finish(self.watch.stderr_tail_bytes),
                    };
                    let line = match crash::record(&plan.install, &note, self.watch.crash_notes_max)
                    {
                        Ok(path) => format!(
                            "{}: {} closed unexpectedly ({ended}); crash note {}",
                            self.name,
                            plan.release,
                            path.display()
                        ),
                        Err(e) => format!(
                            "{}: {} closed unexpectedly ({ended}); no crash note: {e}",
                            self.name, plan.release
                        ),
                    };
                    say(&line);
                    return Ok(ExitCode::from(ended.launcher_code()));
                }
            }
        }
    }
}

impl Plan {
    /// Starts the release as a watched child: stdin closed, stderr through the launcher with its tail kept.
    fn spawn_watched(&self, tail_bytes: usize) -> Result<(Child, Tail), LaunchError> {
        let mut cmd = self.command();
        cmd.stdin(Stdio::null()).stderr(Stdio::piped());
        super::watched_command(&mut cmd).map_err(LaunchError::Watch)?;
        let mut child = super::retry_busy(|| cmd.spawn(), super::pause_busy).map_err(|source| {
            LaunchError::Start {
                program: self.program.clone(),
                source,
            }
        })?;
        let tail = Tail::start(child.stderr.take(), tail_bytes);
        Ok((child, tail))
    }
}

/// The release's stderr passed on to the launcher's, its last bytes kept for a crash note.
struct Tail {
    kept: Arc<Mutex<Vec<u8>>>,
    closed: Receiver<()>,
}

impl Tail {
    fn start(stderr: Option<ChildStderr>, max: usize) -> Self {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let (done, closed) = mpsc::sync_channel(1);
        if let Some(stderr) = stderr {
            let shared = Arc::clone(&kept);
            // Not joined: a process the release left running may keep the pipe open past the launcher's end.
            thread::spawn(move || {
                pass_on(stderr, &shared, max);
                // The receiver is gone once the launcher stopped waiting.
                let _sent = done.send(());
            });
        }
        Self { kept, closed }
    }

    /// The kept tail as text, once the pipe closed or [`STDERR_DRAIN_MAX`] went by.
    fn finish(self, max: usize) -> String {
        // A timeout leaves the tail as read so far; a closed channel means the pipe closed.
        let _closed = self.closed.recv_timeout(STDERR_DRAIN_MAX);
        let kept = self
            .kept
            .lock()
            .expect("the tail's lock is never poisoned: its holder does not panic");
        crash::tail_text(&kept, max)
    }
}

/// Copies `stderr` to the launcher's stderr, keeping its last `max` bytes (twice that before trimming).
fn pass_on(mut stderr: ChildStderr, kept: &Mutex<Vec<u8>>, max: usize) {
    let mut buf = vec![0; READ_CHUNK];
    let mut out = io::stderr();
    loop {
        let n = match stderr.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return,
        };
        let chunk = buf.get(..n).unwrap_or_default();
        // The launcher may have no stderr (a graphical start on Windows): the tail is still kept.
        let _passed = out.write_all(chunk);
        let mut kept = kept
            .lock()
            .expect("the tail's lock is never poisoned: its holder does not panic");
        kept.extend_from_slice(chunk);
        if kept.len() > max.saturating_mul(2) {
            let cut = kept.len() - max;
            kept.drain(..cut);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAUNCHER: Launcher<'static> = Launcher {
        name: "app",
        program: "app-bin",
        cli: &[],
        trial_starts_max: 2,
        exit_codes: &[4],
        watch: Watch::DEFAULT,
    };

    #[test]
    fn ends_are_judged() {
        let v = |ended, stopped| LAUNCHER.verdict(ended, stopped);
        assert_eq!(v(Ended::Code(0), false), Verdict::Quit);
        assert_eq!(
            v(Ended::Code(4), false),
            Verdict::Quit,
            "a code the app chose"
        );
        assert_eq!(
            v(Ended::Code(u32::from(RESTART_CODE)), false),
            Verdict::Restart
        );
        assert_eq!(v(Ended::Code(101), false), Verdict::Crash, "a panic");
        assert_eq!(
            v(Ended::Code(0xC000_0409), false),
            Verdict::Crash,
            "a Windows abort"
        );
        assert_eq!(v(Ended::Signal(6), false), Verdict::Crash, "an abort");
        assert_eq!(v(Ended::Signal(9), false), Verdict::Crash, "a kill");
        assert_eq!(v(Ended::Signal(15), false), Verdict::Quit, "asked to quit");
        assert_eq!(v(Ended::Code(1), true), Verdict::Quit, "after a stop");
        assert_eq!(
            v(Ended::Code(u32::from(RESTART_CODE)), true),
            Verdict::Quit,
            "no restart after a stop"
        );
    }
}
