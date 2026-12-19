//! Starts of good, crashing, failing and missing releases.

use std::fs;

use crate::harness::{Place, Scratch, release_of, stderr, stdout};

/// On Unix the release replaces the launcher, so the launcher exits with the release's code.
const EXEC: bool = cfg!(unix);

#[test]
fn a_good_release_starts_and_ends_its_trial_in_either_layout() {
    for place in [Place::InRoot, Place::BinAndLib] {
        let s = Scratch::new(place);
        let a = s.add("0.1.0", "good");
        assert_eq!(s.state().trial.as_ref(), Some(&a), "{place:?}");
        let out = s.start(&[]);
        assert!(out.status.success(), "{place:?}: {}", stderr(&out));
        let runs = s.runs();
        assert_eq!(runs.len(), 1, "{place:?}: {runs:?}");
        assert!(
            runs[0].contains("release=0.1.0 trial=1"),
            "{place:?}: {runs:?}"
        );
        let state = s.state();
        assert_eq!(state.good.as_ref(), Some(&a), "{place:?}");
        assert_eq!(state.trial, None, "{place:?}");
    }
}

#[test]
fn a_crashing_trial_falls_back_on_the_third_start() {
    let s = Scratch::new(Place::InRoot);
    let a = s.add_good("0.1.0");
    let b = s.add("0.2.0", "crash");
    for n in 1..=2 {
        let out = s.start(&[]);
        if EXEC {
            assert_eq!(
                out.status.code(),
                Some(3),
                "start {n}: the release's crash code"
            );
        }
        assert_eq!(s.state().trial_starts, n, "start {n}");
    }
    let out = s.start(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("fixture: started 0.1.0 instead of 0.2.0"),
        "the launcher says it fell back: {}",
        stderr(&out)
    );
    let started: Vec<String> = s.runs().iter().map(|l| release_of(l).to_owned()).collect();
    assert_eq!(started, ["0.2.0", "0.2.0", "0.1.0"]);
    let state = s.state();
    assert_eq!(state.current.as_ref(), Some(&a));
    assert_eq!(state.trial, None);
    assert_eq!(state.failed, std::slice::from_ref(&b));
    let fallback = state
        .fallback
        .expect("the fall back is recorded for the app");
    assert_eq!((fallback.from, fallback.to), (b, a));
    assert!(fallback.reason.contains("2 starts"), "{}", fallback.reason);
}

#[test]
fn a_failed_self_check_falls_back_at_the_next_start() {
    let s = Scratch::new(Place::BinAndLib);
    let a = s.add_good("0.1.0");
    let b = s.add("0.2.0", "fail-check");
    let out = s.start(&[]);
    if EXEC {
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    }
    let state = s.state();
    assert_eq!(state.current.as_ref(), Some(&a));
    assert_eq!(state.failed, [b]);
    assert!(
        state
            .fallback
            .is_some_and(|f| f.reason.contains("self-check failed")),
        "the release's reason is kept"
    );
    let out = s.start(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(s.runs().last().map(|l| release_of(l)), Some("0.1.0"));
}

#[test]
fn a_missing_program_falls_back_to_the_good_release() {
    let s = Scratch::new(Place::InRoot);
    let a = s.add_good("0.1.0");
    let b = s.add("0.2.0", "good");
    fs::remove_file(s.program(&b)).expect("the program removed");
    let out = s.start(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        s.runs().iter().map(|l| release_of(l)).collect::<Vec<_>>(),
        ["0.1.0"]
    );
    let state = s.state();
    assert_eq!(state.current.as_ref(), Some(&a));
    assert!(
        state
            .fallback
            .is_some_and(|f| f.from == b && f.reason.contains("missing")),
        "the fall back says why"
    );
}

#[test]
fn nothing_installed_is_an_error_naming_where_it_looked() {
    let s = Scratch::new(Place::BinAndLib);
    // A command-line start: a graphical one on Windows would wait on a message box.
    let out = s.start(&["--version"]);
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(
        err.starts_with("fixture: no install found; no state.toml in"),
        "{err}"
    );
    assert!(
        err.contains(&s.root.display().to_string()),
        "names the places: {err}"
    );
    if cfg!(unix) {
        let out = s.start(&[]);
        assert_eq!(out.status.code(), Some(1));
        assert!(
            stderr(&out).contains("no install found"),
            "{}",
            stderr(&out)
        );
    }
}

#[test]
fn a_command_line_start_counts_no_trial_and_passes_output_and_code() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    let b = s.add("0.2.0", "crash");
    for _ in 0..3 {
        let out = s.start(&["report", "--json"]);
        assert_eq!(out.status.code(), Some(7), "{}", stderr(&out));
        let printed = stdout(&out);
        assert!(
            printed.contains(r#"release=0.2.0 trial=1"#)
                && printed.contains(r#"args=["report", "--json"]"#),
            "{printed}"
        );
    }
    let state = s.state();
    assert_eq!(state.current.as_ref(), Some(&b), "no fall back");
    assert_eq!(state.trial_starts, 0, "no start counted");
}

#[test]
fn a_command_line_start_runs_the_good_release_when_the_current_program_is_missing() {
    let s = Scratch::new(Place::BinAndLib);
    s.add_good("0.1.0");
    let b = s.add("0.2.0", "good");
    fs::remove_file(s.program(&b)).expect("the program removed");
    let out = s.start(&["--version"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stdout(&out).contains("release=0.1.0 trial=0"),
        "{}",
        stdout(&out)
    );
    let state = s.state();
    assert_eq!(
        state.current.as_ref(),
        Some(&b),
        "the state is left as it is"
    );
    assert_eq!(state.fallback, None);
}

#[test]
fn arguments_pass_through() {
    let s = Scratch::new(Place::BinAndLib);
    s.add_good("0.1.0");
    let out = s.start(&["file one.sw", "--flag"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let runs = s.runs();
    assert!(
        runs[0].ends_with(r#"args=["file one.sw", "--flag"]"#),
        "{runs:?}"
    );
    if EXEC {
        let printed = stdout(&out);
        assert_eq!(
            printed.trim(),
            runs[0],
            "the release printed on the launcher's stdout"
        );
    }
}

#[cfg(unix)]
#[test]
fn unix_keeps_the_launchers_pid() {
    let s = Scratch::new(Place::InRoot);
    s.add_good("0.1.0");
    let child = crate::harness::clean(std::process::Command::new(&s.launcher))
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("the launcher started");
    let pid = child.id();
    let out = child.wait_with_output().expect("the launcher ended");
    assert!(out.status.success());
    assert!(
        stdout(&out).contains(&format!("pid={pid} ")),
        "{}",
        stdout(&out)
    );
}

#[test]
fn a_release_program_started_directly_finds_its_install() {
    let s = Scratch::new(Place::InRoot);
    let a = s.add_good("0.1.0");
    s.add("0.2.0", "good");
    let out = s.run(&s.program(&a), &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        s.runs().iter().map(|l| release_of(l)).collect::<Vec<_>>(),
        ["0.2.0"],
        "the current release runs, not the program started"
    );
}
