//! Release folders, the state file, switch, trial, prune and local builds, in scratch roots.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use ve_release::layout::{
    KEEP_RELEASES_DEFAULT, Layout, LayoutError, LocalBuild, RELEASE_TOML, ReleaseId, ReleaseInfo,
    Source, StateError,
};
use ve_release::trial::{self, TRIAL_STARTS_MAX_DEFAULT};
use ve_release::unpack::{Format, Limits, UnpackError};

use crate::archives::{Tar, gz, tar};

const PROGRAM: &str = "scopewright";

/// A fixed point in time, moved on by whole hours so the releases sort by when they were added.
fn at(hour: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_638_400 + hour * 3600)
}

fn info(version: &str, hour: u64) -> ReleaseInfo {
    ReleaseInfo {
        version: version.to_owned(),
        commit: Some(format!("{:0<40}", version.replace('.', ""))),
        source: Source::Manifest { serial: hour },
        installed: at(hour),
    }
}

fn id(s: &str) -> ReleaseId {
    ReleaseId::new(s).expect("a test id")
}

struct Scratch {
    _dir: tempfile::TempDir,
    layout: Layout,
    work: PathBuf,
}

fn scratch() -> Scratch {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let layout = Layout::new(dir.path().join("lib/scopewright"), PROGRAM);
    let work = dir.path().join("work");
    fs::create_dir(&work).expect("a work folder");
    Scratch {
        _dir: dir,
        layout,
        work,
    }
}

impl Scratch {
    /// A release archive of `version` written to the work folder.
    fn archive(&self, version: &str) -> PathBuf {
        let body = format!("program {version}");
        let data = gz(&tar(&[
            Tar::File(PROGRAM, body.as_bytes(), 0o755),
            Tar::Dir("share/"),
            Tar::File("share/scopewright.svg", b"<svg/>", 0o644),
        ]));
        let path = self.work.join(format!("{version}.tar.gz"));
        fs::write(&path, data).expect("an archive");
        path
    }

    fn add(&self, version: &str, hour: u64) -> ReleaseId {
        let archive = self.archive(version);
        self.layout
            .add_archive(
                &archive,
                Format::TarGz,
                &Limits::default(),
                &info(version, hour),
            )
            .expect("added")
    }

    fn kept(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .layout
            .releases()
            .expect("listed")
            .into_iter()
            .map(|k| k.id.as_str().to_owned())
            .collect();
        ids.sort();
        ids
    }

    fn release_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.layout.root().join("releases"))
            .expect("a releases folder")
            .map(|e| {
                e.expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

fn program_text(layout: &Layout, release: &ReleaseId) -> String {
    fs::read_to_string(layout.program(release)).expect("the program")
}

#[test]
fn install_switch_and_mark_good() {
    let s = scratch();
    assert!(matches!(
        trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT),
        Err(StateError::NotInstalled)
    ));

    let first = s.add("0.27.0", 1);
    assert_eq!(first, id("0.27.0-0270000"));
    assert_eq!(program_text(&s.layout, &first), "program 0.27.0");
    let kept = s.layout.releases().expect("listed");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].info.as_ref().map(|i| i.installed), Ok(at(1)));
    assert_eq!(
        s.release_names(),
        ["0.27.0-0270000"],
        "no staging folder or lock stays behind"
    );

    s.layout.switch(&first).expect("switched");
    let start = trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
    assert_eq!(
        (start.release.clone(), start.on_trial),
        (first.clone(), true)
    );
    assert_eq!(
        start.program,
        s.layout
            .root()
            .join("releases/0.27.0-0270000")
            .join(PROGRAM)
    );
    trial::mark_good(&s.layout, &first).expect("marked");

    let state = s.layout.state().expect("a state");
    assert_eq!(
        (
            state.current.as_ref(),
            state.good.as_ref(),
            state.trial.as_ref()
        ),
        (Some(&first), Some(&first), None)
    );

    let second = s.add("0.28.0", 2);
    s.layout.switch(&second).expect("switched");
    let start = trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
    assert_eq!(
        (start.release.clone(), start.on_trial),
        (second.clone(), true)
    );
    trial::mark_good(&s.layout, &second).expect("marked");
    let start = trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
    assert_eq!(
        (start.release, start.on_trial),
        (second, false),
        "a good release runs without trial"
    );

    s.layout.switch(&first).expect("switched back");
    let state = s.layout.state().expect("a state");
    assert_eq!(
        state.trial.as_ref(),
        Some(&first),
        "an older release proves itself again"
    );
}

#[test]
fn a_release_folder_is_written_once() {
    let s = scratch();
    let first = s.add("0.27.0", 1);
    let archive = s.archive("0.27.0");
    let again = s.layout.add_archive(
        &archive,
        Format::TarGz,
        &Limits::default(),
        &info("0.27.0", 5),
    );
    assert!(
        matches!(again, Err(LayoutError::AlreadyKept(ref i)) if *i == first),
        "{again:?}"
    );
    let kept = s.layout.releases().expect("listed");
    assert_eq!(
        kept[0].info.as_ref().map(|i| i.installed),
        Ok(at(1)),
        "the kept release is untouched"
    );
    assert_eq!(s.release_names(), ["0.27.0-0270000"]);

    assert!(matches!(
        s.layout.switch(&id("0.9.0")),
        Err(LayoutError::NoSuchRelease(_))
    ));
}

#[test]
fn a_refused_or_incomplete_archive_leaves_nothing() {
    let s = scratch();
    let bad = s.work.join("bad.tar.gz");
    fs::write(&bad, gz(&tar(&[Tar::File("../escape", b"x", 0o644)]))).expect("an archive");
    let added = s
        .layout
        .add_archive(&bad, Format::TarGz, &Limits::default(), &info("0.27.0", 1));
    assert!(
        matches!(added, Err(LayoutError::Unpack(UnpackError::Refused { .. }))),
        "{added:?}"
    );

    let no_program = s.work.join("empty.tar.gz");
    fs::write(&no_program, gz(&tar(&[Tar::File("README", b"x", 0o644)]))).expect("an archive");
    let added = s.layout.add_archive(
        &no_program,
        Format::TarGz,
        &Limits::default(),
        &info("0.27.0", 1),
    );
    assert!(matches!(added, Err(LayoutError::NoProgram(_))), "{added:?}");

    assert_eq!(
        s.release_names(),
        Vec::<String>::new(),
        "staging folders are removed"
    );
    assert!(!s.work.parent().expect("a parent").join("escape").exists());
}

#[test]
fn a_failed_trial_falls_back_to_the_last_good_release() {
    let s = scratch();
    let good = s.add("0.27.0", 1);
    s.layout.switch(&good).expect("switched");
    trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
    trial::mark_good(&s.layout, &good).expect("marked");

    let bad = s.add("0.28.0", 2);
    s.layout.switch(&bad).expect("switched");
    for _ in 0..TRIAL_STARTS_MAX_DEFAULT {
        let start = trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
        assert_eq!(
            (start.release, start.fell_back),
            (bad.clone(), None),
            "the new release gets its starts"
        );
    }
    let start = trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
    assert_eq!(
        (start.release.clone(), start.on_trial),
        (good.clone(), false)
    );
    let fell_back = start.fell_back.expect("a fall back");
    assert_eq!(
        (fell_back.from.clone(), fell_back.to.clone()),
        (bad.clone(), good.clone())
    );
    assert_eq!(fell_back.reason, "2 starts without a good one");

    let state = s.layout.state().expect("a state");
    assert_eq!(state.failed, std::slice::from_ref(&bad));
    assert_eq!(
        trial::take_fallback(&s.layout).expect("taken"),
        Some(fell_back)
    );
    assert_eq!(
        trial::take_fallback(&s.layout).expect("taken"),
        None,
        "the notice is shown once"
    );

    // A release that marks itself good late, after the fall back, does not take over again.
    trial::mark_good(&s.layout, &bad).expect("ignored");
    assert_eq!(s.layout.state().expect("a state").good, Some(good.clone()));

    // A failed self-check goes back at once.
    s.layout.switch(&bad).expect("switched again");
    assert!(
        s.layout.state().expect("a state").failed.is_empty(),
        "a new try clears the failure"
    );
    let fell_back = trial::fail(&s.layout, &bad, "no GPU adapter")
        .expect("failed")
        .expect("a fall back");
    assert_eq!(fell_back.reason, "its self-check failed: no GPU adapter");
    let start = trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
    assert_eq!(start.release, good);
}

#[test]
fn a_trial_with_no_good_release_keeps_running() {
    let s = scratch();
    let only = s.add("0.27.0", 1);
    s.layout.switch(&only).expect("switched");
    for _ in 0..5 {
        let start = trial::start(&s.layout, TRIAL_STARTS_MAX_DEFAULT).expect("a start");
        assert_eq!(
            (start.release.clone(), start.on_trial, start.fell_back),
            (only.clone(), true, None)
        );
    }
    assert_eq!(
        trial::fail(&s.layout, &only, "broken").expect("failed"),
        None
    );
}

#[test]
fn prune_keeps_current_good_running_and_the_newest() {
    let s = scratch();
    let ids: Vec<ReleaseId> = (0..7).map(|n| s.add(&format!("0.{n}.0"), n)).collect();
    s.layout.switch(&ids[1]).expect("switched");
    trial::mark_good(&s.layout, &ids[1]).expect("marked");
    s.layout.switch(&ids[2]).expect("switched");

    // A leftover of an add that was killed, and of a prune that was.
    let releases = s.layout.root().join("releases");
    fs::create_dir(releases.join(".staging-7")).expect("a stale staging folder");
    fs::write(releases.join(".staging-7/half"), b"x").expect("a half file");
    fs::create_dir(releases.join(".trash-3")).expect("a stale trash folder");

    let pruned = s
        .layout
        .prune(KEEP_RELEASES_DEFAULT, Some(&ids[0]))
        .expect("pruned");
    assert!(pruned.left.is_empty(), "{:?}", pruned.left);
    let mut removed: Vec<&str> = pruned.removed.iter().map(ReleaseId::as_str).collect();
    removed.sort_unstable();
    assert_eq!(removed, ["0.3.0-0300000"]);
    assert_eq!(
        s.kept(),
        [
            "0.0.0-0000000",
            "0.1.0-0100000",
            "0.2.0-0200000",
            "0.4.0-0400000",
            "0.5.0-0500000",
            "0.6.0-0600000"
        ],
        "running 0, good 1, current 2, the newest 3 others"
    );
    assert_eq!(
        s.release_names()
            .iter()
            .filter(|n| n.starts_with('.'))
            .count(),
        0,
        "leftovers are swept"
    );

    let pruned = s.layout.prune(0, None).expect("pruned");
    assert_eq!(pruned.removed.len(), 4);
    assert_eq!(s.kept(), ["0.1.0-0100000", "0.2.0-0200000"]);
}

#[test]
fn prune_remembers_a_failed_release_it_removes() {
    let s = scratch();
    let good = s.add("0.27.0", 1);
    s.layout.switch(&good).expect("switched");
    trial::mark_good(&s.layout, &good).expect("marked");
    let bad = s.add("0.28.0", 2);
    s.layout.switch(&bad).expect("switched");
    trial::fail(&s.layout, &bad, "no GPU adapter").expect("failed");

    let pruned = s.layout.prune(0, None).expect("pruned");
    assert_eq!(pruned.removed, std::slice::from_ref(&bad));
    assert_eq!(
        s.layout.state().expect("a state").failed,
        std::slice::from_ref(&bad),
        "an updater must not fetch it again"
    );
}

#[test]
fn prune_spares_a_staging_folder_being_written() {
    let s = scratch();
    let first = s.add("0.1.0", 1);
    s.layout.switch(&first).expect("switched");
    let releases = s.layout.root().join("releases");
    fs::create_dir(releases.join(".staging-4")).expect("a staging folder");
    let lock = fs::File::create(releases.join(".staging-4.lock")).expect("its lock");
    lock.lock().expect("held by a writer");
    s.layout.prune(0, None).expect("pruned");
    assert!(
        releases.join(".staging-4").is_dir(),
        "an add still writing keeps its folder"
    );
    drop(lock);
    s.layout.prune(0, None).expect("pruned");
    assert!(!releases.join(".staging-4").exists());
}

#[test]
fn a_local_build_becomes_a_numbered_release() {
    let s = scratch();
    let build = s.work.join("target/deploy");
    fs::create_dir_all(&build).expect("a build folder");
    let files: Vec<PathBuf> = [PROGRAM, "scopewright.desktop"]
        .iter()
        .map(|name| {
            let path = build.join(name);
            fs::write(&path, format!("{name} built")).expect("a build file");
            path
        })
        .collect();
    let local = |hour| LocalBuild {
        files: &files,
        version: "0.28.0",
        commit: Some("ef34aa1d2c-dirty"),
        now: at(hour),
    };

    let first = s.layout.add_local_build(&local(1)).expect("added");
    let second = s.layout.add_local_build(&local(2)).expect("added");
    assert_eq!(
        (first.as_str(), second.as_str()),
        ("0.28.0-ef34aa1-local1", "0.28.0-ef34aa1-local2")
    );
    assert_eq!(program_text(&s.layout, &second), "scopewright built");
    let kept = s.layout.releases().expect("listed");
    assert_eq!(kept[0].id, second, "newest first");
    let info = kept[0].info.as_ref().expect("an info");
    assert_eq!(
        (info.source, info.commit.as_deref()),
        (Source::Local, Some("ef34aa1d2c-dirty"))
    );
    assert!(s.layout.release_dir(&second).join(RELEASE_TOML).is_file());

    let without_program = LocalBuild {
        files: &files[1..],
        ..local(3)
    };
    assert!(matches!(
        s.layout.add_local_build(&without_program),
        Err(LayoutError::NoProgram(_))
    ));
    s.layout
        .switch(&second)
        .expect("a local build switches like any release");
}

#[test]
fn a_folder_with_a_link_is_not_copied() {
    let s = scratch();
    let src = s.work.join("release");
    fs::create_dir(&src).expect("a release folder");
    fs::write(src.join(PROGRAM), b"p").expect("a program");
    let added = s.layout.add_dir(&src, &info("0.1.0", 1)).expect("added");
    assert_eq!(program_text(&s.layout, &added), "p");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc/passwd", src.join("link")).expect("a link");
        let added = s.layout.add_dir(&src, &info("0.2.0", 2));
        assert!(matches!(added, Err(LayoutError::Io { .. })), "{added:?}");
        assert_eq!(s.kept(), ["0.1.0-0100000"]);
    }
}

#[test]
fn a_damaged_state_file_is_reported_not_replaced() {
    let s = scratch();
    let first = s.add("0.1.0", 1);
    s.layout.switch(&first).expect("switched");
    let state = s.layout.state_path();
    fs::write(&state, "schema = 1\ncurrent = \"../../bin\"\n").expect("damaged");
    let err = s.layout.switch(&first).expect_err("refused");
    assert!(
        matches!(err, LayoutError::Malformed { ref path, .. } if path == &state),
        "{err:?}"
    );
    assert_eq!(
        fs::read_to_string(&state).expect("kept"),
        "schema = 1\ncurrent = \"../../bin\"\n"
    );
    assert!(!sibling(&state, "state.toml.tmp").exists());
}

fn sibling(path: &Path, name: &str) -> PathBuf {
    path.with_file_name(name)
}
