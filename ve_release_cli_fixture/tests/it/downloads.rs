//! The downloads of a draft: several at once, one that fails, and those kept for the next run.

use std::fs;

use crate::harness::{Bench, PASSPHRASE, Run, called, file};

const TAG: &str = "v0.28.0";

fn draft() -> Bench {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    bench
}

fn dry_run(bench: &Bench) -> Run {
    bench.sign("0.28.0", "release", PASSPHRASE, &["--dry-run"])
}

/// A bench whose draft was downloaded by an earlier run that published nothing.
fn downloaded() -> Bench {
    let bench = draft();
    let run = dry_run(&bench);
    assert!(run.ok, "the earlier run: {}", run.stderr);
    fs::remove_file(bench.path("host/calls.log")).expect("the calls so far");
    bench
}

/// The names downloaded from the draft since [`downloaded`], sorted.
fn fetched(bench: &Bench) -> Vec<String> {
    let calls = bench.calls();
    let mut names: Vec<String> = calls
        .lines()
        .filter_map(|l| l.strip_prefix(&format!("release download {TAG} -p ")))
        .filter_map(|l| l.split(' ').next())
        .map(str::to_owned)
        .collect();
    names.sort();
    names
}

#[test]
fn four_downloads_run_at_once_and_never_more() {
    let bench = draft();
    for n in 0..7 {
        fs::write(bench.asset(TAG, &format!("extra-{n}.txt")), "extra").expect("an asset");
    }
    // each of the first four waits until four have started
    bench.host_says("together", "4");
    let run = dry_run(&bench);
    assert!(run.ok, "{}", run.stderr);
    let running = fs::read_to_string(bench.path("host/running.log")).expect("the fake's log");
    let most = running
        .lines()
        .map(|n| n.parse::<usize>().expect("a count"));
    assert_eq!(most.max(), Some(4), "{running}");
    assert_eq!(bench.kept_names(TAG), bench.assets(TAG));
    assert_eq!(run.stderr.matches("✔ Downloaded ").count(), 10);
    assert!(
        !run.stderr.contains('━') && !run.stderr.contains('\x1b'),
        "no bar without a terminal: {}",
        run.stderr
    );
}

#[test]
fn a_failed_download_ends_the_others_and_is_named() {
    let bench = draft();
    let package = Bench::package_name("0.28.0");
    // all three have half a file when one fails; the others would never end by themselves
    bench.host_says("together", "3");
    bench.host_says("bad-downloads", &package);
    bench.host_says("held-downloads", &format!("{package}.sha256\nstable.json"));
    let run = dry_run(&bench);
    assert!(!run.ok, "{}", run.stderr);
    let cause = format!("gh release download {TAG} -p {package} failed: fake-gh: unexpected EOF");
    assert!(run.stderr.contains(&cause), "{}", run.stderr);
    assert!(
        run.stderr
            .contains("stable.json (3 of 3): stopped, another one failed"),
        "{}",
        run.stderr
    );
    assert_eq!(bench.kept_names(TAG), [""; 0], "no half file is kept");
    assert!(!called(&bench.calls(), "attestation"), "nothing is checked");
    bench.assert_no_secret_left();
}

#[test]
fn a_finished_download_is_kept_when_another_one_fails() {
    let bench = draft();
    let package = Bench::package_name("0.28.0");
    bench.host_says("bad-downloads", &package);
    // one at a time would do; the failure waits until the others have at least begun
    bench.host_says("together", "3");
    assert!(!dry_run(&bench).ok);
    bench.host_says("bad-downloads", "");
    let run = dry_run(&bench);
    assert!(run.ok, "{}", run.stderr);
    for name in bench.assets(TAG) {
        assert_eq!(
            file(&bench.kept(TAG).join(&name)),
            file(&bench.asset(TAG, &name)),
            "{name}"
        );
    }
}

#[test]
fn a_second_run_takes_the_kept_files_and_checks_them_again() {
    let bench = downloaded();
    let run = dry_run(&bench);
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(fetched(&bench), [""; 0]);
    let package = Bench::package_name("0.28.0");
    let says = format!("Kept from an earlier run: {package} (1 of 3, 22 B)");
    assert!(run.stderr.contains(&says), "{}", run.stderr);
    let calls = bench.calls();
    assert_eq!(calls.matches("attestation verify").count(), 2, "{calls}");

    // a kept file passes no check that a fresh one would not
    bench.host_says("bad-attestations", &package);
    let run = dry_run(&bench);
    assert!(
        !run.ok && run.stderr.contains("no attestation for"),
        "{}",
        run.stderr
    );
}

#[test]
fn a_kept_file_with_another_digest_is_downloaded_again() {
    let bench = downloaded();
    let package = Bench::package_name("0.28.0");
    let kept = bench.kept(TAG).join(&package);
    // the same size: only the digest tells
    fs::write(&kept, "the app 0.28.0 packagf").expect("an altered file");
    let run = dry_run(&bench);
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(fetched(&bench), [package.as_str()]);
    assert!(
        run.stderr.contains("is not the file the release has now"),
        "{}",
        run.stderr
    );
    assert_eq!(file(&kept), file(&bench.asset(TAG, &package)));
}

#[test]
fn a_kept_file_without_a_listed_digest_is_downloaded_again() {
    let bench = downloaded();
    let package = Bench::package_name("0.28.0");
    bench.host_says("no-digests", &package);
    let run = dry_run(&bench);
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(fetched(&bench), [package.as_str()]);
    assert!(
        run.stderr.contains("the release lists no digest"),
        "{}",
        run.stderr
    );
}

#[cfg(unix)]
#[test]
fn a_kept_link_is_not_followed_and_downloaded_again() {
    for hard in [false, true] {
        let bench = downloaded();
        let package = Bench::package_name("0.28.0");
        let kept = bench.kept(TAG).join(&package);
        // the right content, so that only the link is wrong with it
        let elsewhere = bench.path("build/elsewhere");
        fs::rename(&kept, &elsewhere).expect("the file moves away");
        if hard {
            fs::hard_link(&elsewhere, &kept).expect("a hard link");
        } else {
            std::os::unix::fs::symlink(&elsewhere, &kept).expect("a link");
        }
        let run = dry_run(&bench);
        assert!(run.ok, "{}", run.stderr);
        assert_eq!(fetched(&bench), [package.as_str()]);
        assert!(run.stderr.contains("is a link"), "{}", run.stderr);
        let now = fs::symlink_metadata(&kept).expect("the kept file");
        assert!(now.is_file(), "a file of its own again");
        assert_eq!(file(&elsewhere), b"the app 0.28.0 package", "untouched");
    }
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_a_folder_ends_the_run() {
    let bench = draft();
    let elsewhere = bench.path("build");
    std::os::unix::fs::symlink(&elsewhere, bench.path("cache/ve-release")).expect("a link");
    let run = dry_run(&bench);
    assert!(!run.ok);
    assert!(
        run.stderr.contains("is a link or a file, not a folder"),
        "{}",
        run.stderr
    );
    assert_eq!(fs::read_dir(&elsewhere).expect("the target").count(), 0);
    assert!(!called(&bench.calls(), &format!("release download {TAG}")));
}

#[cfg(unix)]
#[test]
fn only_the_user_reaches_the_kept_files() {
    use std::os::unix::fs::PermissionsExt;
    let bench = downloaded();
    let mode = |dir: &std::path::Path| {
        let found = fs::metadata(dir).expect("a folder");
        found.permissions().mode() & 0o777
    };
    let dir = bench.kept(TAG);
    let root = bench.path("cache/ve-release");
    let ours = || dir.ancestors().take_while(|d| d.starts_with(&root));
    assert_eq!(ours().count(), 4);
    for d in ours() {
        assert_eq!(mode(d), 0o700, "{}", d.display());
        fs::set_permissions(d, fs::Permissions::from_mode(0o755)).expect("a wider mode");
    }
    assert!(dry_run(&bench).ok);
    for d in ours() {
        assert_eq!(mode(d), 0o700, "set back: {}", d.display());
    }
}

#[test]
fn what_a_killed_run_left_half_done_is_not_used() {
    let bench = draft();
    let partial = bench.kept(TAG).join(".partial");
    fs::create_dir_all(&partial).expect("a folder");
    let package = Bench::package_name("0.28.0");
    fs::write(partial.join(&package), "the app 0.2").expect("half a file");
    let run = dry_run(&bench);
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(fetched(&bench), bench.assets(TAG));
    assert!(!partial.exists());
}

#[test]
fn a_second_run_at_the_same_time_is_refused() {
    let bench = downloaded();
    let lock = fs::File::open(bench.kept(TAG).join(".lock")).expect("the lock's file");
    lock.try_lock().expect("the lock is free after a run");
    let run = dry_run(&bench);
    assert!(!run.ok);
    assert!(
        run.stderr
            .contains("another ve-release sign works on this release"),
        "{}",
        run.stderr
    );
    drop(lock);
    assert!(dry_run(&bench).ok);
}

#[test]
fn the_kept_files_go_once_the_release_is_published() {
    let bench = downloaded();
    assert_eq!(bench.kept_names(TAG), bench.assets(TAG));
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "{}", run.stderr);
    assert!(!bench.kept(TAG).exists());
}

#[test]
fn the_kept_files_of_a_release_published_elsewhere_go_too() {
    let bench = downloaded();
    let aside = bench.path("build/kept");
    fs::rename(bench.kept(TAG), &aside).expect("the kept files set aside");
    assert!(bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    fs::rename(&aside, bench.kept(TAG)).expect("the kept files back");
    let run = bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "{}", run.stderr);
    assert!(!bench.kept(TAG).exists());
}

#[test]
fn a_raised_serial_leaves_the_kept_manifest_as_the_release_has_it() {
    let bench = Bench::new();
    bench.draft("0.27.0", 41);
    assert!(bench.sign("0.27.0", "release", PASSPHRASE, &[]).ok);
    bench.draft("0.28.0", 5);
    let run = dry_run(&bench);
    assert!(run.ok && run.stderr.contains("serial 42"), "{}", run.stderr);
    assert_eq!(
        file(&bench.kept(TAG).join("stable.json")),
        file(&bench.asset(TAG, "stable.json"))
    );
}
