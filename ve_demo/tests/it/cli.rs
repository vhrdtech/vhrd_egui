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
