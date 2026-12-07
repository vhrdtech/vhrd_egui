//! A buffer of the test's own goes to swap and comes back through a prefetch (OS-7).
//!
//! The reclaim takes every page of the cgroup, so it needs the cgroup to itself. Under a test runner the cgroup
//! holds the runner and cargo too: the test then runs itself again in a scope of its own
//! (`systemd-run --user --scope`). Where that is impossible (no systemd user manager, no swap, too little free
//! swap) it prints a `skipped:` note with the reason.

use std::process::Command;

use ve_os::prefetch::trial::{self, TrialRow, TrialSettings};
use ve_os::prefetch::{PrefetchSettings, Report};
use ve_os::rehearse::Target;

/// Set in the copy of the test that runs in its own scope.
const CHILD: &str = "VE_OS_PREFETCH_TRIAL_CHILD";

/// The test's name, as the harness filters it.
const NAME: &str = "prefetch::a_buffer_pushed_to_swap_comes_back_without_major_faults";

const BUFFER_BYTES: u64 = 64 << 20;

fn trial(prefetch: Option<PrefetchSettings>) -> Option<TrialRow> {
    let settings = TrialSettings {
        buffer_bytes: BUFFER_BYTES,
        prefetch,
    };
    match trial::run(&settings) {
        Ok(row) => Some(row),
        Err(e) if e.is_refusal() => {
            println!("skipped: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// The trial itself: without a prefetch the touch faults the buffer in; after one it costs no major fault.
fn run_here() {
    let Some(cold) = trial(None) else { return };
    assert!(
        cold.swapped_bytes >= BUFFER_BYTES / 2,
        "the reclaim pushed only {} of {BUFFER_BYTES} bytes out",
        cold.swapped_bytes
    );
    assert!(
        cold.touch_faults.majflt > 0,
        "without a prefetch the touch faults: {cold:?}"
    );
    let settings = PrefetchSettings {
        threads: 2,
        available_reserve_bytes: 0,
        pressure_full_max_pct: 100.0,
        ..PrefetchSettings::default()
    };
    let Some(warm) = trial(Some(settings)) else {
        return;
    };
    let report: &Report = warm.prefetch.as_ref().expect("a prefetch ran");
    assert!(
        warm.swapped_bytes >= BUFFER_BYTES / 2,
        "pushed out: {warm:?}"
    );
    assert!(
        report.done_bytes >= warm.swapped_bytes,
        "the prefetch read the buffer: {report:?}"
    );
    assert_eq!(
        warm.touch_faults.majflt, 0,
        "after the prefetch the touch costs no major fault: {warm:?}"
    );
    println!(
        "touch alone: {:.0} MiB/s, {} major faults; prefetch: {:.0} MiB/s on {} threads",
        cold.touch_mib_per_s(),
        cold.touch_faults.majflt,
        report.mib_per_s(),
        report.threads
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_buffer_pushed_to_swap_comes_back_without_major_faults() {
    if std::env::var_os(CHILD).is_some() || Target::check().is_ok() {
        run_here();
        return;
    }
    let mut cmd = Command::new("systemd-run");
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("CARGO") {
            cmd.env_remove(key);
        }
    }
    let exe = std::env::current_exe().expect("the test binary's path");
    cmd.args(["--user", "--scope", "--quiet", "--"])
        .arg(exe)
        .args([NAME, "--exact", "--nocapture", "--test-threads", "1"])
        .env(CHILD, "1");
    let out = match cmd.output() {
        Ok(out) => out,
        Err(e) => {
            println!("skipped: cannot start systemd-run for a scope of its own: {e}");
            return;
        }
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && !stdout.contains("running 1 test") {
        println!("skipped: no scope of its own: {}", stderr.trim());
        return;
    }
    print!("{stdout}");
    assert!(out.status.success(), "{stdout}{stderr}");
    assert!(
        stdout.contains("1 passed"),
        "the copy ran the test: {stdout}"
    );
}
