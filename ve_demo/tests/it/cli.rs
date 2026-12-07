//! The command line, without a window.

use std::process::Command;

/// OS-3: the swap rehearsal is offered with how to give the app a cgroup of its own.
#[test]
fn help_offers_the_swap_rehearsal() {
    let out = Command::new(env!("CARGO_BIN_EXE_ve_demo"))
        .arg("--help")
        .output()
        .expect("the demo binary runs");
    assert!(out.status.success(), "{out:?}");
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(help.contains("--rehearse-swap"), "{help}");
    assert!(help.contains("systemd-run --user --scope"), "{help}");
}

/// CHR-28: the stall log can be printed with a threshold, and a threshold out of range is refused.
#[test]
fn help_offers_the_stall_log_and_refuses_a_zero_threshold() {
    let help = Command::new(env!("CARGO_BIN_EXE_ve_demo"))
        .arg("--help")
        .output()
        .expect("the demo binary runs");
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(text.contains("--stall-log <MS>"), "{text}");
    let zero = Command::new(env!("CARGO_BIN_EXE_ve_demo"))
        .args(["--stall-log", "0"])
        .output()
        .expect("the demo binary runs");
    assert!(!zero.status.success(), "{zero:?}");
    assert!(
        String::from_utf8_lossy(&zero.stderr).contains("--stall-log"),
        "{zero:?}"
    );
}
