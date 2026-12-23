//! What a program sees and how it ends.

use std::error::Error as _;
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Instant;

use ve_pty::{COMMANDS_MAX, End, GRACE, PtySize, SEND_MAX, SendError, StartError};

use crate::support::{Script, sh};

#[test]
fn a_program_gets_a_terminal_its_folder_and_its_variables() {
    let mut start = sh("tty >/dev/null && stty size && pwd && echo $COLOUR $TERM; exit 7");
    start.folder = Some("/".into());
    start.env.insert("COLOUR".to_owned(), "green".to_owned());
    let mut script = Script::run(start);
    assert_eq!(script.end(), End::Code(7));
    assert_eq!(script.output, "24 80\r\n/\r\ngreen xterm-256color\r\n");
}

#[test]
fn it_reads_what_is_typed_and_sees_a_new_size() {
    let mut script = Script::run(sh("read line; echo \"<$line>\"; stty size"));
    let size = PtySize {
        columns: 100,
        rows: 30,
    };
    script.pty.resize(size).expect("it runs");
    script.pty.send(b"hello\r").expect("it runs");
    script.wait_for("<hello>");
    script.wait_for("30 100");
    assert_eq!(script.end(), End::Code(0));
    assert_eq!(script.pty.send(b"x"), Err(SendError::Ended));
}

#[test]
fn all_output_comes_before_the_end() {
    let mut script = Script::run(sh("seq 1 20000"));
    assert_eq!(script.end(), End::Code(0));
    assert!(script.output.ends_with("19999\r\n20000\r\n"));
}

#[test]
fn ending_hangs_up() {
    let mut script = Script::run(sh("echo ready; sleep 60"));
    script.wait_for("ready");
    script.pty.end().expect("it runs");
    assert_eq!(script.end(), End::Signal(1));
}

#[test]
fn a_missing_program_or_folder_is_an_error() {
    struct Nobody;
    impl ve_pty::Sink for Nobody {
        fn output(&mut self, _: &[u8]) -> Vec<u8> {
            Vec::new()
        }
        fn ended(&mut self, _: End) {}
    }
    let mut start = sh("true");
    start.program = "/no/such/program".to_owned();
    let error = ve_pty::start(start.clone(), Nobody).expect_err("no program");
    assert!(matches!(error, StartError::System(_)), "{error:?}");
    let cause = error.source().expect("it has a cause").to_string();
    assert!(cause.contains("/no/such/program"), "{cause}");
    start.folder = Some("/no/such/folder".into());
    let error = ve_pty::start(start, Nobody).expect_err("no folder");
    assert_eq!(
        error.to_string(),
        "/no/such/folder is not a folder that can be entered"
    );
}

/// A child that ignores the hang-up, says its process id and stays.
const STUBBORN: &str = "sh -c 'trap \"\" HUP; echo $$; while :; do sleep 1; done'";

/// The process id that a script says first.
fn first_line(script: &mut Script) -> String {
    script.wait_for("\n");
    let line = script.output.lines().next().unwrap_or_default();
    assert!(line.parse::<u32>().is_ok(), "no process id: {line:?}");
    line.to_owned()
}

/// Waits until no process has the id `pid`.
fn until_gone(pid: &str) {
    assert!(is_gone_after(pid, "400"), "{pid} still runs");
}

/// Whether the process `pid` is gone after at most `looks`, 50 ms apart.
fn is_gone_after(pid: &str, looks: &str) -> bool {
    let look = "n=0; while kill -0 \"$0\" 2>/dev/null; do n=$((n+1)); [ $n -lt \"$1\" ] || exit 1; sleep 0.05; done";
    let status = Command::new("sh").args(["-c", look, pid, looks]).status();
    status.expect("sh starts").success()
}

/// Looks for a second, well below [`GRACE`]: who is gone by then was killed before, and only had to be reaped.
const REAPED: &str = "20";

#[test]
fn a_program_that_ignores_the_hang_up_is_killed() {
    let mut script = Script::run(sh(&format!("exec {STUBBORN}")));
    let pid = first_line(&mut script);
    script.pty.end().expect("it runs");
    assert_eq!(script.end(), End::Signal(9));
    until_gone(&pid);
    assert_eq!(script.pty.end(), Err(SendError::Ended));
}

#[test]
fn dropping_does_not_wait_for_the_program() {
    let mut script = Script::run(sh(&format!("exec {STUBBORN}")));
    let pid = first_line(&mut script);
    let before = Instant::now();
    drop(script.pty);
    assert!(before.elapsed() < GRACE, "the drop waited for the kill");
    until_gone(&pid);
}

#[test]
fn a_child_does_not_outlive_the_program_that_was_ended() {
    let mut script = Script::run(sh(&format!("{STUBBORN} & wait")));
    let pid = first_line(&mut script);
    script.pty.end().expect("it runs");
    assert_eq!(script.end(), End::Signal(1));
    until_gone(&pid);
}

/// Runs [`STUBBORN`] in a process group of its own, as a shell with job control runs its jobs.
const JOB: &str = "set -m; sh -c 'trap \"\" HUP; echo $$; while :; do sleep 1; done' &";

#[test]
fn a_job_in_a_group_of_its_own_does_not_outlive_the_program_that_was_ended() {
    let mut script = Script::run(sh(&format!("{JOB} wait")));
    let pid = first_line(&mut script);
    script.pty.end().expect("it runs");
    script.end();
    script.until_dropped();
    assert!(is_gone_after(&pid, REAPED), "the job still runs");
}

#[test]
fn a_job_in_a_group_of_its_own_does_not_outlive_the_program_that_ended_by_itself() {
    let mut script = Script::run(sh(&format!("{JOB} read line; exit 5")));
    let pid = first_line(&mut script);
    script.pty.send(b"\r").expect("it runs");
    assert_eq!(script.end(), End::Code(5));
    script.until_dropped();
    assert!(is_gone_after(&pid, REAPED), "the job still runs");
}

#[test]
fn a_child_does_not_outlive_the_program_that_ended_by_itself() {
    let mut script = Script::run(sh(&format!("{STUBBORN} & read line; exit 5")));
    let pid = first_line(&mut script);
    script.pty.send(b"\r").expect("it runs");
    assert_eq!(script.end(), End::Code(5));
    until_gone(&pid);
}

#[test]
fn a_new_size_arrives_in_a_flood_of_output() {
    // 50 MB at least, and more until the new size is seen.
    let mut script = Script::run(sh(
        "trap 'seen=1' WINCH; i=0; while [ -z \"$seen\" ] || [ $i -lt 50 ]; do \
         head -c 1000000 /dev/zero | tr '\\0' x; i=$((i+1)); done; echo; stty size",
    ));
    script.wait_for("xxx");
    let size = PtySize {
        columns: 100,
        rows: 30,
    };
    script.pty.resize(size).expect("it runs");
    assert_eq!(script.end(), End::Code(0));
    assert!(script.output.ends_with("\r\n30 100\r\n"));
    let flood = script.output.bytes().filter(|byte| *byte == b'x').count();
    assert!(flood >= 50_000_000, "only {flood} bytes came");
}

#[test]
fn a_program_that_never_reads_does_not_fill_the_memory() {
    let mut script = Script::run(sh("stty raw -echo; echo ready; sleep 60"));
    script.wait_for("ready");
    let paste = vec![b'x'; SEND_MAX];
    let refused = (0..100).find_map(|_| script.pty.send(&paste).err());
    assert_eq!(refused, Some(SendError::Full));
    let long = vec![b'x'; SEND_MAX + 1];
    assert_eq!(script.pty.send(&long), Err(SendError::TooLong));
    script
        .pty
        .end()
        .expect("a full queue does not stop the end");
    assert_eq!(script.end(), End::Signal(1));
}

#[test]
fn a_program_may_close_its_terminal_and_open_it_again() {
    let mut script = Script::run(sh(
        "t=$(tty); exec <&- >&- 2>&-; sleep 0.3; echo back >\"$t\"; exit 4",
    ));
    script.wait_for("back");
    assert_eq!(script.end(), End::Code(4));
}

#[test]
fn the_sink_is_dropped_only_after_the_last_child() {
    let mut script = Script::run(sh(&format!("{STUBBORN} & wait")));
    let pid = first_line(&mut script);
    script.pty.end().expect("it runs");
    assert_eq!(script.end(), End::Signal(1));
    script.until_dropped();
    assert!(
        is_gone_after(&pid, REAPED),
        "an app that quits now leaves it"
    );
}

#[test]
fn a_panic_of_the_sink_ends_the_program() {
    let mut script = Script::run_with(sh(&format!("exec {STUBBORN}")), || {
        panic!("the test's own panic");
    });
    let pid = first_line(&mut script);
    let end = script.end();
    assert!(matches!(end, End::Lost(_)), "{end:?}");
    assert!(is_gone_after(&pid, REAPED), "it was not killed at once");
    assert_eq!(script.pty.send(b"x"), Err(SendError::Ended));
}

/// The failure this guards against ends the whole test process, on systems that refuse the size.
#[test]
fn a_new_size_after_the_terminal_was_closed_is_harmless() {
    let mut script = Script::run(sh("echo ready; exec <&- >&- 2>&-; sleep 1; exit 4"));
    script.wait_for("ready");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let size = PtySize {
        columns: 100,
        rows: 30,
    };
    script.pty.resize(size).expect("it runs");
    assert_eq!(script.end(), End::Code(4));
}

#[test]
fn a_new_size_is_not_lost_when_nothing_more_can_be_sent() {
    let (open, gate) = channel::<()>();
    let start =
        sh("echo ready; until [ \"$(stty size)\" = '30 100' ]; do sleep 0.05; done; echo seen");
    // The PTY's thread stands still after the first output, until `open` is dropped.
    let mut script = Script::run_with(start, move || {
        gate.recv().ok();
    });
    script.wait_for("ready");
    let refused = (0..=COMMANDS_MAX).find_map(|_| script.pty.send(b"x").err());
    assert_eq!(refused, Some(SendError::Full));
    let size = PtySize {
        columns: 100,
        rows: 30,
    };
    script.pty.resize(size).expect("a full queue takes a size");
    drop(open);
    script.wait_for("seen");
    assert_eq!(script.end(), End::Code(0));
}
