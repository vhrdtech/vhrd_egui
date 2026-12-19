//! The fake `gh` against the real one: every flag `ve-release sign` passes is one the real `gh` knows.

use std::process::Command;

/// Each `gh` subcommand `ve-release sign` runs and the flags it passes (`-R` with every one).
const CALLS: &[(&[&str], &[&str])] = &[
    (&["release", "list"], &["--limit", "--json"]),
    (&["release", "view"], &["--json"]),
    (
        &["release", "download"],
        &["--pattern", "--dir", "--clobber"],
    ),
    (&["release", "upload"], &["--clobber"]),
    (&["release", "edit"], &["--draft", "--latest"]),
    (&["release", "create"], &["--latest", "--title", "--notes"]),
    (
        &["run", "list"],
        &["--workflow", "--branch", "--limit", "--json"],
    ),
    (&["run", "watch"], &["--exit-status", "--interval"]),
    (
        &["attestation", "verify"],
        &[
            "--signer-workflow",
            "--source-ref",
            "--deny-self-hosted-runners",
        ],
    ),
];

#[test]
fn every_flag_passed_to_gh_is_one_the_real_gh_knows() {
    let config = tempfile::tempdir().expect("a scratch gh config");
    for (words, flags) in CALLS {
        let out = Command::new("gh")
            .args(*words)
            .arg("--help")
            .env("GH_CONFIG_DIR", config.path())
            .env("GH_PROMPT_DISABLED", "1")
            .output();
        let out = match out {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("skipped: gh missing, the fake gh is not held to the real one");
                return;
            }
            Err(e) => panic!("gh does not start: {e}"),
            Ok(out) => out,
        };
        let help = String::from_utf8_lossy(&out.stdout);
        for flag in flags.iter().chain(&["--repo"]) {
            assert!(
                help.contains(flag),
                "gh {} has no {flag}:\n{help}",
                words.join(" ")
            );
        }
    }
}
