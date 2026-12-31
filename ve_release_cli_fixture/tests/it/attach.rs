//! `ve-release attach`: other texts in a channel's published manifest, signed anew.

use std::fs;

use ve_release::manifest::Channel;

use crate::harness::{APP, Bench, PASSPHRASE, REPO, Run, called, file};

/// The arguments of `ve-release attach` for the stable channel, `texts` as files of the bench.
pub fn attach_args(bench: &Bench, texts: &[(&str, &str)]) -> Vec<String> {
    let mut args: Vec<String> = [
        "attach",
        "--app",
        APP,
        "--repo",
        REPO,
        "--channel",
        "stable",
    ]
    .map(str::to_owned)
    .to_vec();
    args.extend([
        "--keys".to_owned(),
        bench.path("keys").display().to_string(),
    ]);
    args.extend(["--gh".to_owned(), env!("CARGO_BIN_EXE_fake-gh").to_owned()]);
    for (name, text) in texts {
        let path = bench.path(&format!("build/{name}"));
        fs::write(&path, text).expect("a text");
        args.push(format!("{name}={}", path.display()));
    }
    args
}

/// Attaches `texts` with the key `key`, the passphrase on stdin.
fn attach(bench: &Bench, key: &str, texts: &[(&str, &str)], end: &str) -> Run {
    let mut args = attach_args(bench, texts);
    args.extend([
        "--secret-key".to_owned(),
        bench.secret_key(key).display().to_string(),
        "--passphrase-stdin".to_owned(),
        end.to_owned(),
    ]);
    bench.piped(&args, format!("{PASSPHRASE}\n").as_bytes())
}

/// A bench whose stable channel is at 0.28.0 with serial 41.
fn published() -> Bench {
    let bench = Bench::new();
    bench.draft("0.28.0", 41);
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    bench
}

#[test]
fn texts_go_into_the_published_manifest_with_the_next_serial() {
    let bench = published();
    let release = file(&bench.asset("v0.28.0", "stable.json"));
    let run = attach(
        &bench,
        "release",
        &[("a-list", "one\n"), ("a-list.minisig", "its signature\n")],
        "--yes",
    );
    assert!(run.ok, "attach: {}", run.stderr);
    let verified = bench.check("manifest", Channel::Stable, Some(41));
    let manifest = verified.manifest();
    assert_eq!(
        manifest.serial, 42,
        "no two signed manifests share a serial"
    );
    assert_eq!(manifest.version.to_string(), "0.28.0");
    assert_eq!(manifest.attached.get("a-list"), Some("one\n"));
    assert_eq!(
        manifest.attached.get("a-list.minisig"),
        Some("its signature\n")
    );
    bench.minisign_verifies("manifest", Channel::Stable);
    assert_eq!(
        file(&bench.asset("v0.28.0", "stable.json")),
        release,
        "the release's own manifest stays"
    );

    // another text takes the place of the one of its name alone
    let run = attach(&bench, "backup", &[("a-list", "two\n")], "--yes");
    assert!(run.ok, "attach: {}", run.stderr);
    let verified = bench.check("manifest", Channel::Stable, Some(42));
    let manifest = verified.manifest();
    assert_eq!(manifest.serial, 43);
    assert_eq!(manifest.attached.get("a-list"), Some("two\n"));
    assert!(manifest.attached.get("a-list.minisig").is_some());
    bench.assert_no_secret_left();
}

#[test]
fn the_same_texts_again_and_a_dry_run_change_nothing() {
    let bench = published();
    let run = attach(&bench, "release", &[("a-list", "one\n")], "--dry-run");
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(
        bench
            .check("manifest", Channel::Stable, None)
            .manifest()
            .serial,
        41
    );
    assert!(attach(&bench, "release", &[("a-list", "one\n")], "--yes").ok);
    let before = file(&bench.asset("manifest", "stable.json"));
    let run = attach(&bench, "release", &[("a-list", "one\n")], "--yes");
    assert!(run.ok, "{}", run.stderr);
    assert!(run.stderr.contains("already"), "{}", run.stderr);
    assert_eq!(file(&bench.asset("manifest", "stable.json")), before);
}

#[test]
fn a_channel_without_a_manifest_a_strange_key_and_a_large_text_are_refused() {
    let bench = Bench::new();
    let run = attach(&bench, "release", &[("a-list", "one\n")], "--yes");
    assert!(!run.ok, "no manifest yet");
    assert!(
        run.stderr.contains("no manifest of this channel yet"),
        "{}",
        run.stderr
    );

    let bench = published();
    let before = file(&bench.asset("manifest", "stable.json"));
    let large = "a".repeat((32 << 10) + 1);
    let run = attach(&bench, "release", &[("a-list", &large)], "--yes");
    assert!(!run.ok, "more than fits");
    assert!(run.stderr.contains("take more than"), "{}", run.stderr);
    let run = attach(&bench, "stranger", &[("a-list", "one\n")], "--yes");
    assert!(
        !run.ok,
        "a key that is not trusted, and its passphrase is wrong"
    );
    assert_eq!(file(&bench.asset("manifest", "stable.json")), before);
}

#[test]
fn the_same_release_signed_again_leaves_the_texts_and_the_next_one_keeps_them() {
    let bench = published();
    assert!(attach(&bench, "release", &[("a-list", "one\n")], "--yes").ok);
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    assert!(run.stderr.contains("Nothing to do"), "{}", run.stderr);
    assert_eq!(
        bench
            .check("manifest", Channel::Stable, None)
            .manifest()
            .serial,
        42
    );

    // its serial is above the published one already: the text alone makes the manifest another
    bench.draft("0.29.0", 90);
    let run = bench.sign("0.29.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    for tag in ["v0.29.0", "manifest"] {
        let verified = bench.check(tag, Channel::Stable, Some(42));
        assert_eq!(verified.manifest().serial, 90, "{tag}");
        assert_eq!(
            verified.manifest().attached.get("a-list"),
            Some("one\n"),
            "{tag}"
        );
    }
    assert!(called(&bench.calls(), "release upload"));
}
