//! Drafts that are signed and published.

use ve_release::manifest::{Channel, Signer};

use crate::harness::{Bench, PASSPHRASE, REPO, called, file};

#[test]
fn a_stable_draft_is_checked_signed_and_published() {
    let bench = Bench::new();
    bench.draft("0.28.0", 41);
    let draft_manifest = file(&bench.asset("v0.28.0", "stable.json"));
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    assert!(run.stderr.contains("the release key"), "{}", run.stderr);

    let state = bench.state("v0.28.0");
    assert_eq!(state["isDraft"], false, "the draft is published");
    assert_eq!(state["latest"], true, "a stable release is the latest");
    let verified = bench.check("v0.28.0", Channel::Stable, None);
    assert_eq!(verified.signer(), Signer::Release);
    assert_eq!(
        verified.manifest().serial,
        41,
        "the first manifest keeps its serial"
    );
    assert_eq!(
        file(&bench.asset("v0.28.0", "stable.json")),
        draft_manifest,
        "the draft's bytes are signed"
    );
    let verified = bench.check("manifest", Channel::Stable, None);
    assert_eq!(verified.manifest().version.to_string(), "0.28.0");
    assert_eq!(
        bench.state("manifest")["latest"],
        false,
        "the manifest release is never the latest"
    );
    bench.minisign_verifies("v0.28.0", Channel::Stable);
    bench.minisign_verifies("manifest", Channel::Stable);

    let calls = bench.calls();
    let policy = format!(
        "--signer-workflow {REPO}/.github/workflows/release.yml --source-ref refs/tags/v0.28.0 \
         --deny-self-hosted-runners -R {REPO}"
    );
    for name in [Bench::package_name("0.28.0"), "stable.json".to_owned()] {
        let attested = calls.lines().any(|l| {
            l.starts_with("attestation verify") && l.contains(&name) && l.ends_with(&policy)
        });
        assert!(
            attested,
            "{name} attested by the release workflow from the tag:\n{calls}"
        );
    }
    assert!(
        !calls
            .lines()
            .any(|l| l.starts_with("attestation verify") && l.contains(".sha256 ")),
        "{calls}"
    );
    bench.assert_no_secret_left();
}

#[test]
fn a_beta_draft_goes_to_the_beta_manifest_and_is_not_the_latest() {
    let bench = Bench::new();
    bench.draft("0.28.0-beta.1", 3);
    let run = bench.sign("0.28.0-beta.1", "release", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    let state = bench.state("v0.28.0-beta.1");
    assert_eq!(state["isDraft"], false);
    assert_eq!(state["latest"], false, "a beta is never the latest release");
    bench.check("manifest", Channel::Beta, None);
    assert!(
        !bench.assets("manifest").contains(&"stable.json".to_owned()),
        "stable is untouched"
    );
    bench.minisign_verifies("manifest", Channel::Beta);
}

#[test]
fn the_serial_rises_above_the_published_manifest() {
    let bench = Bench::new();
    bench.draft("0.27.0", 41);
    assert!(bench.sign("0.27.0", "release", PASSPHRASE, &[]).ok);
    bench.draft("0.28.0", 5);
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    let verified = bench.check("manifest", Channel::Stable, Some(41));
    assert_eq!(verified.manifest().serial, 42);
    assert_eq!(verified.manifest().version.to_string(), "0.28.0");
    assert_eq!(
        bench
            .check("v0.28.0", Channel::Stable, Some(41))
            .manifest()
            .serial,
        42,
        "the draft's copy too"
    );
    bench.minisign_verifies("manifest", Channel::Stable);
}

#[test]
fn the_backup_key_signs_too() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let run = bench.sign("0.28.0", "backup", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    assert!(run.stderr.contains("the backup key"), "{}", run.stderr);
    assert_eq!(
        bench.check("manifest", Channel::Stable, None).signer(),
        Signer::Backup
    );
}

#[test]
fn a_dry_run_checks_and_signs_but_changes_nothing() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let before = bench.assets("v0.28.0");
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &["--dry-run"]);
    assert!(run.ok, "sign: {}", run.stderr);
    assert!(
        run.stderr
            .contains("Signed with the release key and checked"),
        "{}",
        run.stderr
    );
    assert_eq!(bench.assets("v0.28.0"), before);
    assert_eq!(bench.state("v0.28.0")["isDraft"], true);
    let calls = bench.calls();
    for write in ["release upload", "release edit", "release create"] {
        assert!(!called(&calls, write), "{write} in a dry run:\n{calls}");
    }
}

#[test]
fn a_run_stopped_after_the_publish_resumes() {
    let bench = Bench::new();
    bench.draft("0.28.0", 7);
    assert!(bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    // as if the run had stopped between the publish and the manifest release
    std::fs::remove_dir_all(bench.release_dir("manifest"))
        .expect("the manifest release is removed");
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "resume: {}", run.stderr);
    assert_eq!(
        bench
            .check("manifest", Channel::Stable, None)
            .manifest()
            .serial,
        7
    );
}

#[test]
fn waiting_watches_the_tag_workflow_run() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &["--wait"]);
    assert!(run.ok, "sign: {}", run.stderr);
    let calls = bench.calls();
    assert!(
        called(&calls, "run list -w release.yml -b v0.28.0"),
        "{calls}"
    );
    assert!(called(&calls, "run watch 7 --exit-status"), "{calls}");
}
