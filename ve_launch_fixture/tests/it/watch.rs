//! The launcher as the release's watching parent: quits, crashes and their notes, restarts, stop requests.

use ve_launch::crash::{CrashNote, Ended, take_unseen};

use crate::harness::{Place, Scratch, release_of, stderr, stdout};

/// The one crash note of `s`, read.
fn only_note(s: &Scratch) -> CrashNote {
    let notes = s.crash_notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    CrashNote::read(&notes[0]).expect("a readable note")
}

#[test]
fn a_clean_quit_writes_no_note_and_the_release_knows_its_watcher() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    let out = s.start(&[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(s.runs()[0].contains("watched=1"), "{:?}", s.runs());
    assert!(s.crash_notes().is_empty());
    let out = s.start(&["--version"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("watched=0"),
        "a command-line start is not watched: {}",
        stdout(&out)
    );
}

#[test]
fn a_code_the_app_chooses_is_no_crash() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    s.add("0.2.0", "fail-check");
    let out = s.start(&[]);
    assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
    assert!(s.crash_notes().is_empty());
}

#[test]
fn a_panic_is_noted_with_its_stderr_and_shown_once() {
    let s = Scratch::new(Place::BinAndLib);
    let a = s.add_good("0.1.0");
    std::fs::write(s.install().release_dir(&a).join("mode"), "panic").expect("the mode");
    let out = s.start(&[]);
    assert_eq!(out.status.code(), Some(101), "{}", stderr(&out));
    let err = stderr(&out);
    assert!(
        err.contains("app: about to panic"),
        "the release's stderr passes through: {err}"
    );
    assert!(
        err.contains("fixture: 0.1.0 closed unexpectedly (exit code 101); crash note"),
        "{err}"
    );
    let note = only_note(&s);
    assert_eq!(note.release, a);
    assert_eq!(note.ended, Ended::Code(101));
    assert!(
        note.stderr_tail.contains("app: about to panic")
            && note.stderr_tail.contains("the fixture panics on purpose"),
        "{}",
        note.stderr_tail
    );
    let (_, shown) = take_unseen(&s.install())
        .expect("readable")
        .expect("unseen");
    assert_eq!(shown, note);
    assert_eq!(take_unseen(&s.install()).expect("readable"), None);
}

#[test]
fn an_abort_is_noted() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    s.add("0.2.0", "abort");
    let out = s.start(&[]);
    let note = only_note(&s);
    if cfg!(unix) {
        assert_eq!(note.ended, Ended::Signal(6));
        assert_eq!(out.status.code(), Some(128 + 6));
    } else {
        assert_eq!(note.ended, Ended::Code(0xC000_0409));
        assert_eq!(out.status.code(), Some(1));
    }
    assert!(
        stderr(&out).contains("closed unexpectedly"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_kill_is_noted() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    s.add("0.2.0", "killed");
    let out = s.start(&[]);
    let note = only_note(&s);
    if cfg!(unix) {
        assert_eq!(note.ended, Ended::Signal(9));
        assert_eq!(out.status.code(), Some(128 + 9));
    } else {
        assert_eq!(note.ended, Ended::Code(1), "taskkill /F");
        assert_eq!(out.status.code(), Some(1));
    }
}

#[test]
fn crash_notes_are_kept_to_their_bound() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    s.add("0.2.0", "crash");
    // The third start falls back to the good release; the crash is made current again for each pair.
    for _ in 0..5 {
        let out = s.start(&[]);
        assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
        s.install()
            .update(|state| {
                state.trial_starts = 0;
                Ok::<_, ve_launch::StateError>(())
            })
            .expect("the trial held");
    }
    assert_eq!(s.crash_notes().len(), 3, "the fixture keeps 3");
}

#[test]
fn a_restart_code_starts_the_release_again() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    let b = s.add("0.2.0", "restart");
    let out = s.start(&[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let runs = s.runs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert!(
        runs.iter()
            .all(|r| r.contains("release=0.2.0 trial=1 watched=1")),
        "{runs:?}"
    );
    assert_ne!(
        runs[0].split("pid=").nth(1),
        runs[1].split("pid=").nth(1),
        "a new process"
    );
    assert!(s.crash_notes().is_empty());
    let state = s.state();
    assert_eq!(
        state.good.as_ref(),
        Some(&b),
        "the restarted release proved itself"
    );
}

#[test]
fn a_restart_to_update_starts_the_new_release_on_trial() {
    let s = Scratch::new(Place::BinAndLib);
    let b = s.add("0.2.0", "good");
    let a = s.add_good("0.1.0");
    let dir = s.install().release_dir(&a);
    std::fs::write(dir.join("mode"), "update").expect("the mode");
    std::fs::write(dir.join("next"), b.as_str()).expect("the next release");
    let out = s.start(&[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let runs = s.runs();
    let started: Vec<&str> = runs.iter().map(|l| release_of(l)).collect();
    assert_eq!(started, ["0.1.0", "0.2.0"]);
    assert!(s.runs()[1].contains("trial=1"), "{:?}", s.runs());
    let state = s.state();
    assert_eq!(state.current.as_ref(), Some(&b));
    assert_eq!(state.good.as_ref(), Some(&b));
}

#[test]
fn restarts_in_a_row_are_bounded() {
    let s = Scratch::new(Place::InRoot);
    let b = s.add("0.2.0", "good");
    let a = s.add_good("0.1.0");
    // Each release updates to the other, so every run asks for a restart.
    for (from, to) in [(&a, &b), (&b, &a)] {
        let dir = s.install().release_dir(from);
        std::fs::write(dir.join("mode"), "update").expect("the mode");
        std::fs::write(dir.join("next"), to.as_str()).expect("the next release");
    }
    let out = s.start(&[]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("8 restarts in a row"),
        "{}",
        stderr(&out)
    );
    assert_eq!(s.runs().len(), 9, "the first start and 8 restarts");
}

#[cfg(unix)]
mod unix {
    use std::process::Command;

    use super::*;

    /// Sends `signal` to `pid` with kill(1).
    fn signal(pid: u32, signal: &str) {
        let status = Command::new("kill")
            .args([&format!("-{signal}"), &pid.to_string()])
            .status()
            .expect("kill ran");
        assert!(status.success(), "kill -{signal} {pid}");
    }

    /// The pid a logged start names.
    fn pid_of(line: &str) -> u32 {
        line.split("pid=")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .and_then(|p| p.parse().ok())
            .expect("a logged start names its pid")
    }

    fn stopped_by(name: &str, number: i32) {
        let s = Scratch::new(Place::InRoot);
        s.add_good("0.1.0");
        s.add("0.2.0", "wait");
        let launcher = s.command(&[]).spawn().expect("the launcher started");
        s.wait_for("ready");
        let release = pid_of(&s.runs()[0]);
        assert_ne!(release, launcher.id(), "the release is a child");
        signal(launcher.id(), name);
        let out = launcher.wait_with_output().expect("the launcher ended");
        assert_eq!(out.status.code(), Some(128 + number), "{}", stderr(&out));
        assert!(s.crash_notes().is_empty(), "a stop asked for is no crash");
        let gone = Command::new("kill")
            .args(["-0", &release.to_string()])
            .status()
            .expect("kill ran");
        assert!(!gone.success(), "the release ended with the launcher");
    }

    #[test]
    fn sigterm_reaches_the_release() {
        stopped_by("TERM", 15);
    }

    #[test]
    fn sigint_reaches_the_release() {
        stopped_by("INT", 2);
    }
}

#[cfg(windows)]
mod windows {
    use std::os::windows::process::CommandExt as _;

    use super::*;

    /// `CREATE_NEW_PROCESS_GROUP`: the launcher's group gets the Ctrl+Break, this test does not.
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    /// `CTRL_BREAK_EVENT`.
    const CTRL_BREAK_EVENT: u32 = 1;

    // SAFETY: as declared in the Windows SDK.
    #[expect(unsafe_code, reason = "Windows calls std does not wrap")]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        safe fn GetConsoleWindow() -> *mut std::ffi::c_void;
        safe fn AllocConsole() -> i32;
        safe fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
    }

    #[test]
    fn ctrl_break_closes_the_releases_window() {
        static CONSOLE: std::sync::Once = std::sync::Once::new();
        // A console for the launcher to share: CI runs tests without one.
        CONSOLE.call_once(|| {
            if GetConsoleWindow().is_null() {
                assert_ne!(AllocConsole(), 0, "a console for the test");
            }
        });
        let s = Scratch::new(Place::InRoot);
        s.add_good("0.1.0");
        s.add("0.2.0", "wait");
        let launcher = s
            .command(&[])
            .creation_flags(CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .expect("the launcher started");
        s.wait_for("ready");
        assert_ne!(
            GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, launcher.id()),
            0,
            "Ctrl+Break sent"
        );
        let out = launcher.wait_with_output().expect("the launcher ended");
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
        s.wait_for("closed.log");
        assert!(s.crash_notes().is_empty(), "a stop asked for is no crash");
    }
}
