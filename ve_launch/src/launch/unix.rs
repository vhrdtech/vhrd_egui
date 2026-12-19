//! Stop requests on Unix: `SIGHUP`, `SIGINT`, `SIGQUIT` and `SIGTERM` sent to the launcher go to the release.
//!
//! The launcher blocks these signals before it starts any thread, and one thread takes them with `sigwait` and
//! sends each to the running release. The release runs in its own process group, so a Ctrl+C in a terminal reaches
//! the launcher alone and the release gets it once, from the launcher. A child inherits the signal mask, so the
//! release unblocks these signals between fork and exec.

use std::ffi::c_int;
use std::io;
use std::os::unix::process::CommandExt as _;
use std::process::{Child, Command, ExitStatus};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

/// The signals passed on.
const FORWARDED: [c_int; 4] = [SIGHUP, SIGINT, SIGQUIT, SIGTERM];
const SIGHUP: c_int = 1;
const SIGINT: c_int = 2;
const SIGQUIT: c_int = 3;
const SIGTERM: c_int = 15;
/// `SIG_BLOCK` and `SIG_UNBLOCK` for `pthread_sigmask`.
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
const SIG_BLOCK: c_int = 1;
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
const SIG_UNBLOCK: c_int = 2;
#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd")))]
const SIG_BLOCK: c_int = 0;
#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd")))]
const SIG_UNBLOCK: c_int = 1;

/// Room for a `sigset_t` on every Unix: 128 bytes on Linux (glibc and musl), less elsewhere.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct SigSet([u8; 128]);

// SAFETY: the signatures as POSIX declares them, with `sigset_t` passed by pointer to a buffer at least its size.
#[expect(unsafe_code, reason = "POSIX calls std does not wrap")]
unsafe extern "C" {
    fn sigemptyset(set: *mut SigSet) -> c_int;
    fn sigaddset(set: *mut SigSet, signal: c_int) -> c_int;
    fn pthread_sigmask(how: c_int, set: *const SigSet, old: *mut SigSet) -> c_int;
    fn sigwait(set: *const SigSet, signal: *mut c_int) -> c_int;
    safe fn kill(pid: i32, signal: c_int) -> c_int;
}

/// The forwarded signals as a set.
fn forwarded_set() -> io::Result<SigSet> {
    let mut set = SigSet([0; 128]);
    #[expect(unsafe_code, reason = "POSIX calls std does not wrap")]
    // SAFETY: `set` is a writable buffer at least the size of a `sigset_t`.
    unsafe {
        if sigemptyset(&raw mut set) != 0 {
            return Err(io::Error::last_os_error());
        }
        for signal in FORWARDED {
            if sigaddset(&raw mut set, signal) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(set)
}

/// The stop requests of a watching launcher.
pub(crate) struct Stop {
    /// The running release's pid; 0 between releases.
    child: Arc<AtomicU32>,
    /// The last stop signal received; 0 for none.
    stopped: Arc<AtomicU32>,
}

impl Stop {
    /// Blocks the forwarded signals in this thread and starts the thread that takes them. Call it before any other
    /// thread starts, so none of them gets the signals.
    pub(crate) fn start() -> io::Result<Self> {
        let set = forwarded_set()?;
        #[expect(unsafe_code, reason = "a POSIX call std does not wrap")]
        // SAFETY: `set` is an initialized signal set; the old mask is not asked for.
        let blocked = unsafe { pthread_sigmask(SIG_BLOCK, &raw const set, std::ptr::null_mut()) };
        if blocked != 0 {
            return Err(io::Error::from_raw_os_error(blocked));
        }
        let child = Arc::new(AtomicU32::new(0));
        let stopped = Arc::new(AtomicU32::new(0));
        let (to_child, to_stopped) = (Arc::clone(&child), Arc::clone(&stopped));
        thread::Builder::new()
            .name("ve_launch-signals".to_owned())
            .spawn(move || {
                loop {
                    let mut signal: c_int = 0;
                    #[expect(unsafe_code, reason = "a POSIX call std does not wrap")]
                    // SAFETY: `set` is an initialized signal set blocked in every thread; `signal` is writable.
                    let got = unsafe { sigwait(&raw const set, &raw mut signal) };
                    if got != 0 {
                        continue;
                    }
                    to_stopped.store(signal.cast_unsigned(), Ordering::SeqCst);
                    let pid = to_child.load(Ordering::SeqCst);
                    if let Ok(pid) = i32::try_from(pid)
                        && pid > 0
                    {
                        // Fails only when the release has just ended, which the launcher sees in its wait.
                        kill(pid, signal);
                    }
                }
            })?;
        Ok(Self { child, stopped })
    }

    /// The exit code for a stop asked for: `128 + N` for signal `N`; `None` without a stop.
    pub(crate) fn stopped(&self) -> Option<u8> {
        match self.stopped.load(Ordering::SeqCst) {
            0 => None,
            s => Some(u8::try_from(s.saturating_add(128)).unwrap_or(1)),
        }
    }

    /// Waits for `child` to end, passing stop signals to it meanwhile.
    pub(crate) fn wait(&self, mut child: Child) -> io::Result<ExitStatus> {
        self.child.store(child.id(), Ordering::SeqCst);
        if self.stopped.load(Ordering::SeqCst) != 0
            && let Ok(pid) = i32::try_from(child.id())
        {
            // A stop that came while the release was starting.
            kill(pid, SIGTERM);
        }
        let status = child.wait();
        self.child.store(0, Ordering::SeqCst);
        status
    }
}

/// Sets up the release's command: its own process group, the forwarded signals unblocked.
pub(crate) fn watched_command(cmd: &mut Command) -> io::Result<()> {
    let set = forwarded_set()?;
    cmd.process_group(0);
    #[expect(
        unsafe_code,
        reason = "the child's signal mask, which std leaves as inherited"
    )]
    // SAFETY: the closure runs between fork and exec and calls only pthread_sigmask, which is async-signal-safe,
    // on a set copied into it; it allocates nothing.
    unsafe {
        cmd.pre_exec(move || {
            match pthread_sigmask(SIG_UNBLOCK, &raw const set, std::ptr::null_mut()) {
                0 => Ok(()),
                e => Err(io::Error::from_raw_os_error(e)),
            }
        });
    }
    Ok(())
}
