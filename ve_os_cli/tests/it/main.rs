//! The `ve_os` binary, driven as a person would.

use std::process::{Command, Output};

/// Runs `ve_os` without the test's `CARGO_*` variables.
fn ve_os(args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ve_os"));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("CARGO") {
            cmd.env_remove(key);
        }
    }
    cmd.args(args).env("NO_COLOR", "1").output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn version_names_the_commit() {
    let out = ve_os(&["--version"]);
    assert!(out.status.success());
    let v = text(&out.stdout);
    assert!(
        v.starts_with(&format!("ve_os {} (", env!("CARGO_PKG_VERSION"))),
        "{v}"
    );
    assert!(v.contains(", commit "), "{v}");
}

#[cfg(target_os = "linux")]
#[test]
fn watch_prints_rows_and_the_totals() {
    let me = std::process::id().to_string();
    let out = ve_os(&["watch", &me, "--interval-ms", "20", "--for", "0.1", "--all"]);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[0].starts_with(&format!("watching {me} every 20 ms")),
        "{stdout}"
    );
    assert!(lines[1].contains("majflt"), "{stdout}");
    // --all: a row per sample, at least one before --for runs out.
    assert!(lines.len() >= 4, "{stdout}");
    assert!(
        lines.last().unwrap().starts_with("total ") || lines[lines.len() - 2].starts_with("total "),
        "{stdout}"
    );
    assert!(
        !stdout.contains('\u{1b}'),
        "NO_COLOR leaves no escapes: {stdout:?}"
    );
}

#[test]
fn a_name_longer_than_the_kernel_keeps_says_so() {
    let out = ve_os(&["watch", "a_name_of_twenty_chars"]);
    assert!(!out.status.success());
    let err = text(&out.stderr);
    assert!(err.contains("15 bytes"), "{err}");
    assert!(err.contains("\"a_name_of_twent\""), "{err}");
}

#[cfg(target_os = "linux")]
#[test]
fn an_unknown_target_is_an_error() {
    let out = ve_os(&["watch", "ve-os-no-such"]);
    assert!(!out.status.success());
    assert!(text(&out.stderr).contains("no process named \"ve-os-no-such\""));
    // Above the kernel's pid_max (4194304).
    let out = ve_os(&["watch", "4294967295"]);
    assert!(text(&out.stderr).contains("no process 4294967295"));
}

/// Under the test runner the cgroup holds the runner too: the reclaim would swap it out, so the trial refuses
/// and says how to run it.
#[cfg(target_os = "linux")]
#[test]
fn prefetch_trial_refuses_a_shared_cgroup() {
    let out = ve_os(&[
        "prefetch-trial",
        "--mib",
        "1",
        "--threads",
        "0",
        "--rounds",
        "1",
    ]);
    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(stderr.contains("scope of its own"), "{stderr}");
    assert!(text(&out.stdout).is_empty(), "no header before the refusal");
}
