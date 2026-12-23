//! Drafts and keys that are refused, with nothing uploaded or published.

use std::fs;

use crate::harness::{
    ATTACHMENT, Bench, ENTRY, PASSPHRASE, Run, STRANGER_PASSPHRASE, UNSET_VARIABLE, called,
};

/// Asserts `run` failed with `why` and the draft of `tag` is as it was.
fn refused(bench: &Bench, run: &Run, why: &str, tag: &str) {
    assert!(!run.ok, "signed although {why}");
    assert!(
        run.stderr.contains(why),
        "expected {why:?}, got: {}",
        run.stderr
    );
    if bench.release_dir(tag).exists() {
        assert_eq!(bench.state(tag)["isDraft"], true, "{tag} stays a draft");
        assert!(
            !bench.assets(tag).iter().any(|a| a.ends_with(".minisig")),
            "no signature on {tag}"
        );
    }
    let calls = bench.calls();
    for write in ["release upload", "release edit", "release create"] {
        assert!(
            !called(&calls, &format!("{write} {tag}")),
            "{write} although refused:\n{calls}"
        );
    }
    bench.assert_no_secret_left();
}

#[test]
fn a_failed_attestation_is_refused() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    fs::write(
        bench.path("host/bad-attestations"),
        Bench::package_name("0.28.0"),
    )
    .expect("a bad attestation");
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    refused(&bench, &run, "no attestation for", "v0.28.0");
}

#[test]
fn a_package_that_differs_from_its_checksum_is_refused() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let package = bench.asset("v0.28.0", &Bench::package_name("0.28.0"));
    fs::write(&package, "the app 0.28.0 packagf").expect("an altered package");
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    refused(&bench, &run, "does not match its package", "v0.28.0");
}

#[test]
fn a_package_that_differs_from_the_manifest_is_refused() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let name = Bench::package_name("0.28.0");
    fs::write(bench.asset("v0.28.0", &name), "another package").expect("an altered package");
    bench.write_checksum("v0.28.0", &name);
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    refused(&bench, &run, "differs from the manifest", "v0.28.0");
}

#[test]
fn an_older_version_than_the_published_is_refused() {
    let bench = Bench::new();
    bench.draft("0.29.0", 10);
    assert!(bench.sign("0.29.0", "release", PASSPHRASE, &[]).ok);
    bench.draft("0.28.0", 11);
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    refused(&bench, &run, "newer version 0.29.0", "v0.28.0");
}

#[test]
fn a_wrong_passphrase_is_refused_before_any_gh_call() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let run = bench.sign("0.28.0", "release", "not the passphrase", &[]);
    refused(&bench, &run, "the secret key does not open", "v0.28.0");
    assert_eq!(bench.calls(), "", "gh is not called");
}

#[test]
fn a_key_and_a_passphrase_both_from_stdin_are_refused_before_any_gh_call() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let key = fs::read(bench.secret_key("release")).expect("the key file");
    let run = bench.sign_piped(
        "0.28.0",
        &key,
        &["--secret-key", "-", "--passphrase-stdin", "--yes"],
    );
    refused(&bench, &run, "cannot both come from stdin", "v0.28.0");
    assert_eq!(bench.calls(), "", "gh is not called");
}

#[test]
fn a_key_from_stdin_is_read_before_the_passphrase_is_asked_for() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    // bytes that are not text: read first, they are refused before any prompt (a test has no terminal for one)
    let run = bench.sign_piped("0.28.0", &[0xff, 0xfe, 0x00], &["--secret-key", "-"]);
    refused(&bench, &run, "stdin is no minisign key file", "v0.28.0");
    assert_eq!(bench.calls(), "", "gh is not called");
}

#[test]
fn a_key_the_app_does_not_trust_is_refused() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let run = bench.sign("0.28.0", "stranger", STRANGER_PASSPHRASE, &[]);
    refused(
        &bench,
        &run,
        "neither the release key nor the backup key",
        "v0.28.0",
    );
    assert_eq!(bench.calls(), "", "gh is not called");
}

#[test]
fn an_unencrypted_key_is_refused() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)
        .expect("a key pair");
    let text = pair
        .sk
        .to_box(None)
        .expect("a secret key box")
        .into_string();
    fs::write(bench.secret_key("plain"), text).expect("a secret key file");
    let run = bench.sign("0.28.0", "plain", PASSPHRASE, &[]);
    refused(&bench, &run, "plain.key does not open", "v0.28.0");
}

#[test]
fn a_stable_version_on_a_prerelease_is_refused() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let state = r#"{"isDraft":true,"isPrerelease":true,"latest":null}"#;
    fs::write(bench.release_dir("v0.28.0").join("release.json"), state).expect("a release state");
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    refused(&bench, &run, "must not be a pre-release", "v0.28.0");
}

#[test]
fn a_tag_without_a_release_is_refused() {
    let bench = Bench::new();
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    refused(&bench, &run, "v0.28.0 has no release", "v0.28.0");
}

#[test]
fn an_old_published_release_never_rolls_the_channel_back() {
    let bench = Bench::new();
    bench.draft("0.27.0", 1);
    assert!(bench.sign("0.27.0", "release", PASSPHRASE, &[]).ok);
    bench.draft("0.28.0", 1);
    assert!(bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    let run = bench.sign("0.27.0", "release", PASSPHRASE, &[]);
    assert!(!run.ok, "the channel rolled back to 0.27.0");
    assert!(
        run.stderr.contains("behind the channel's published 2"),
        "{}",
        run.stderr
    );
    let verified = bench.check("manifest", crate::harness::Channel::Stable, None);
    assert_eq!(verified.manifest().version.to_string(), "0.28.0");
}

/// What a run without a terminal refuses, before `gh` is called.
fn refused_at_once(extra: &[&str], why: &str) {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let run = bench.sign_piped("0.28.0", b"y\n", extra);
    refused(&bench, &run, why, "v0.28.0");
    assert_eq!(bench.calls(), "", "gh is not called");
}

#[test]
fn a_missing_variable_database_or_program_is_named_before_any_gh_call() {
    let bench = Bench::new();
    let database = bench.database().display().to_string();
    let entry = ["--key-entry", ENTRY, "--key-attachment", ATTACHMENT];
    let with = |source: [&str; 2], rest: &[&str], why: &str| {
        refused_at_once(&[&source[..], &entry[..], rest].concat(), why);
    };
    let not_set = format!("{UNSET_VARIABLE} is not set");
    with(["--key-database-env", UNSET_VARIABLE], &[], &not_set);
    let no_file = ["--key-database", "/nonexistent/keys.kdbx"];
    with(no_file, &[], "there is no KeePassXC database /nonexistent");
    let no_program = ["--keepassxc-cli", "/nonexistent/keepassxc-cli"];
    let why = "/nonexistent/keepassxc-cli is not installed";
    with(["--key-database", &database], &no_program, why);
}

#[test]
fn a_run_with_nobody_to_ask_names_the_flags_before_any_gh_call() {
    let bench = Bench::new();
    let key = bench.secret_key("release").display().to_string();
    let why = "--passphrase-stdin, and --yes or --dry-run";
    // the password is asked for
    refused_at_once(&["--secret-key", &key, "--yes"], why);
    // only the question to publish is left: the passphrase is piped
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let key = bench.secret_key("release").display().to_string();
    let input = format!("{PASSPHRASE}\ny\n");
    let args = ["--secret-key", &key, "--passphrase-stdin"];
    let run = bench.sign_piped("0.28.0", input.as_bytes(), &args);
    refused(&bench, &run, why, "v0.28.0");
    assert_eq!(bench.calls(), "", "gh is not called");
}

#[test]
fn one_key_source_is_required_and_no_more() {
    refused_at_once(&[], "required arguments were not provided");
    refused_at_once(&["--key-database", "keys.kdbx"], "--key-entry");
    let both = ["--secret-key", "a", "--key-database", "b"];
    refused_at_once(&both, "cannot be used with");
}
