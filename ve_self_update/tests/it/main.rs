//! ve_self_update's integration tests against a local HTTP fixture, in scratch install roots only: an update
//! downloads, verifies and offers Restart; no network, a server that never answers, a bad signature, a short,
//! oversized or altered body and a replay leave the running release untouched.

mod attached;
mod choice;
mod nightly;
mod resume;
mod server;
mod support;

use std::fs;
use ve_release::layout::Source;
use ve_release::manifest::{Bytes, Channel};
use ve_release::view::{Releases, Running, UpdateState, View};
use ve_self_update::{Config, Mode};

use server::Reply;
use support::{Fixture, NEW, RUNNING, Watched, archive, id, manifest, payload_path, settings};

fn failed(v: &View) -> Option<&str> {
    match &v.updates.as_ref()?.state {
        UpdateState::Failed { reason } => Some(reason),
        _ => None,
    }
}

fn state(v: &View) -> Option<&UpdateState> {
    v.updates.as_ref().map(|u| &u.state)
}

/// Checks by hand and waits for the check's outcome: up to date, available, failed or a new release installed.
fn check_and_wait(w: &Watched) -> std::sync::Arc<View> {
    w.until("the updater to read the install", |v| v.updates.is_some());
    w.releases.check();
    w.until("the check to end", |v| {
        !v.updates
            .as_ref()
            .is_some_and(|u| u.busy() || u.state == UpdateState::Idle)
            || v.installed.as_deref() == Some(NEW)
    })
}

#[test]
fn an_update_at_the_start_downloads_verifies_and_offers_restart() {
    let f = Fixture::new();
    f.publish_new();
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    let v = w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW)
    });
    assert_eq!(v.running, Running::Release(RUNNING.to_owned()));
    assert_eq!(
        v.newer().map(|r| r.id.as_str()),
        Some(NEW),
        "Restart is offered"
    );
    assert_eq!(w.releases.program(), Ok(f.layout.program(&id(NEW))));
    let state = f.layout.state().expect("state");
    assert_eq!(state.current, Some(id(NEW)));
    assert_eq!(
        state.trial,
        Some(id(NEW)),
        "the new release starts on trial"
    );
    assert_eq!(
        state.good,
        Some(id(RUNNING)),
        "the running one stays the good one"
    );
    let kept = f.layout.releases().expect("releases");
    let new = kept
        .iter()
        .find(|k| k.id == id(NEW))
        .expect("the new release kept");
    assert_eq!(
        new.info.as_ref().map(|i| &i.source),
        Ok(&Source::Manifest { serial: 41 })
    );
    let program = fs::read_to_string(f.layout.program(&id(NEW))).expect("the new program");
    assert!(program.contains("0.28.0"), "{program}");
    assert!(f.leftovers().is_empty(), "{:?}", f.leftovers());
    let u = v.updates.as_ref().expect("an update check");
    assert_eq!(u.newest_seen.as_deref(), Some("0.28.0"));
    assert!(u.last_checked_unix.is_some());
    assert_eq!(f.server.hits(&payload_path("0.28.0")), 1);
    assert_eq!(
        f.server.hits("/stable.json"),
        1,
        "one request for the manifest"
    );
}

#[test]
fn notify_shows_the_release_and_downloads_it_on_click() {
    let f = Fixture::new();
    let payload = f.publish_new();
    let w = Watched::start(f.config(), settings(Mode::Notify, false));
    let v = check_and_wait(&w);
    assert_eq!(
        state(&v),
        Some(&UpdateState::Available {
            version: "0.28.0".to_owned(),
            size: payload.len() as u64
        })
    );
    assert_eq!(
        f.server.hits(&payload_path("0.28.0")),
        0,
        "nothing downloaded unasked"
    );
    assert_eq!(v.installed.as_deref(), Some(RUNNING));
    w.releases.download();
    let v = w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW)
    });
    assert_eq!(state(&v), Some(&UpdateState::Idle));
}

#[test]
fn the_newest_release_installed_already_is_up_to_date() {
    let f = Fixture::new();
    let payload = archive("0.27.0");
    let m = manifest(&f.server, Channel::Stable, 41, "0.27.0", &payload);
    f.publish(&m, &f.keys.release, Reply::Body(payload));
    let w = Watched::start(f.config(), settings(Mode::Download, false));
    let v = check_and_wait(&w);
    assert_eq!(state(&v), Some(&UpdateState::UpToDate { manual: true }));
    assert_eq!(f.server.hits(&payload_path("0.27.0")), 0);
}

#[test]
fn no_network_leaves_the_app_untouched() {
    let f = Fixture::new();
    let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", closed.local_addr().expect("its address"));
    drop(closed);
    let before = f.snapshot();
    let w = Watched::start(f.config_at(&url), settings(Mode::Download, true));
    let v = w.until("the check to fail", |v| failed(v).is_some());
    assert!(
        failed(&v).is_some_and(|r| r.contains("stable.json")),
        "{v:#?}"
    );
    assert_eq!(f.snapshot(), before);
    assert_eq!(v.installed.as_deref(), Some(RUNNING));
    assert_eq!(v.newer(), None, "no Restart");
}

#[test]
fn a_server_that_never_answers_neither_blocks_nor_changes_anything() {
    let f = Fixture::new();
    f.server.route("/stable.json", Reply::Hang);
    let before = f.snapshot();
    let mut s = settings(Mode::Download, false);
    s.manifest_timeout = ve_self_update::Secs(1);
    let w = Watched::start(f.config(), s.clone());
    w.until("the updater to read the install", |v| v.updates.is_some());
    w.releases.check();
    let v = w.until("the check to start", |v| {
        state(v) == Some(&UpdateState::Checking { manual: true })
    });
    // the view answers while the request hangs
    assert_eq!(w.releases.view().installed.as_deref(), Some(RUNNING));
    assert_eq!(v.newer(), None);
    let v = w.until("the manifest's timeout", |v| failed(v).is_some());
    assert!(
        failed(&v).is_some_and(|r| r.contains("stable.json")),
        "{v:#?}"
    );
    assert_eq!(f.snapshot(), before);

    // an app that quits during a hanging check quits at once
    let w = Watched::start(f.config(), s);
    w.until("the updater to read the install", |v| v.updates.is_some());
    w.releases.check();
    w.until("the check to start", |v| {
        matches!(state(v), Some(UpdateState::Checking { .. }))
    });
    drop(w);
    assert_eq!(f.snapshot(), before);
}

#[test]
fn a_download_that_never_answers_fails_and_leaves_nothing_behind() {
    let f = Fixture::new();
    let payload = archive("0.28.0");
    let m = manifest(&f.server, Channel::Stable, 41, "0.28.0", &payload);
    f.publish(&m, &f.keys.release, Reply::Hang);
    let before = f.snapshot();
    let mut s = settings(Mode::Download, false);
    s.stall_timeout = ve_self_update::Secs(1);
    let w = Watched::start(f.config(), s);
    let v = check_and_wait(&w);
    assert!(failed(&v).is_some(), "{v:#?}");
    assert_eq!(f.snapshot(), before);
    assert!(f.leftovers().is_empty(), "{:?}", f.leftovers());
}

/// Publishes `m` with `payload_reply`, checks, and asserts the update failed with `word` in its reason and left
/// what runs, what is installed and the downloads folder as they were.
fn refused(
    f: &Fixture,
    m: &ve_release::manifest::Manifest,
    key_is_stranger: bool,
    payload_reply: Reply,
    word: &str,
) {
    refused_keeping(f, m, key_is_stranger, payload_reply, (word, 0));
}

/// [`refused`], with `kept` part files left to go on from.
fn refused_keeping(
    f: &Fixture,
    m: &ve_release::manifest::Manifest,
    key_is_stranger: bool,
    payload_reply: Reply,
    (word, kept): (&str, usize),
) {
    let key = if key_is_stranger {
        &f.keys.stranger
    } else {
        &f.keys.release
    };
    f.publish(m, key, payload_reply);
    let before = f.snapshot();
    let w = Watched::start(f.config(), settings(Mode::Download, false));
    let v = check_and_wait(&w);
    let reason = failed(&v).unwrap_or_else(|| panic!("refused: {v:#?}"));
    assert!(reason.contains(word), "{word:?} in {reason:?}");
    assert_eq!(f.snapshot(), before);
    assert_eq!(f.leftovers().len(), kept, "{:?}", f.leftovers());
    assert_eq!(v.newer(), None, "no Restart");
}

#[test]
fn a_bad_signature_is_refused_before_any_download() {
    let f = Fixture::new();
    let payload = archive("0.28.0");
    let m = manifest(&f.server, Channel::Stable, 41, "0.28.0", &payload);
    refused(&f, &m, true, Reply::Body(payload), "signature");
    assert_eq!(f.server.hits(&payload_path("0.28.0")), 0);
}

#[test]
fn a_short_body_is_refused() {
    let f = Fixture::new();
    let payload = archive("0.28.0");
    let m = manifest(&f.server, Channel::Stable, 41, "0.28.0", &payload);
    let short = payload.get(..payload.len() / 2).expect("half").to_vec();
    refused_keeping(&f, &m, false, Reply::Body(short), ("does not match", 1));
}

#[test]
fn a_body_that_breaks_off_is_refused() {
    let f = Fixture::new();
    let payload = archive("0.28.0");
    let m = manifest(&f.server, Channel::Stable, 41, "0.28.0", &payload);
    let half = payload.get(..payload.len() / 2).expect("half").to_vec();
    refused_keeping(
        &f,
        &m,
        false,
        Reply::BreaksOff {
            len: payload.len(),
            body: half,
        },
        ("could not be read to its end", 1),
    );
}

#[test]
fn an_oversized_body_is_refused() {
    let f = Fixture::new();
    let payload = archive("0.28.0");
    let m = manifest(&f.server, Channel::Stable, 41, "0.28.0", &payload);
    let mut longer = payload.clone();
    longer.extend_from_slice(&[0; 4096]);
    refused(&f, &m, false, Reply::Body(longer), "does not match");
}

#[test]
fn an_altered_body_of_the_right_size_is_refused() {
    let f = Fixture::new();
    let payload = archive("0.28.0");
    let m = manifest(&f.server, Channel::Stable, 41, "0.28.0", &payload);
    let mut altered = payload.clone();
    if let Some(last) = altered.last_mut() {
        *last ^= 1;
    }
    refused(&f, &m, false, Reply::Body(altered), "does not match");
}

#[test]
fn a_release_larger_than_the_download_limit_is_refused_before_any_download() {
    let f = Fixture::new();
    let payload = archive("0.28.0");
    let mut m = manifest(&f.server, Channel::Stable, 41, "0.28.0", &payload);
    if let Some(t) = m.targets.values_mut().next() {
        t.size = Bytes(2 << 20);
    }
    refused(
        &f,
        &m,
        false,
        Reply::Body(payload),
        "more than the 1048576 bytes allowed",
    );
    assert_eq!(f.server.hits(&payload_path("0.28.0")), 0);
}

#[test]
fn a_replay_is_refused_after_a_restart() {
    let f = Fixture::new();
    let payload = archive("0.27.0");
    let seen = manifest(&f.server, Channel::Stable, 41, "0.27.0", &payload);
    f.publish(&seen, &f.keys.release, Reply::Body(payload));
    let w = Watched::start(f.config(), settings(Mode::Download, false));
    let v = check_and_wait(&w);
    assert_eq!(state(&v), Some(&UpdateState::UpToDate { manual: true }));
    drop(w);

    // the app starts again; a mirror serves an older manifest, signed and of a newer release
    let payload = archive("0.28.0");
    let replayed = manifest(&f.server, Channel::Stable, 40, "0.28.0", &payload);
    refused(&f, &replayed, false, Reply::Body(payload), "serial");
    assert_eq!(f.server.hits(&payload_path("0.28.0")), 0);
}

#[test]
fn a_release_that_failed_its_trial_here_is_not_fetched_again() {
    let f = Fixture::new();
    f.publish_new();
    f.layout
        .update(|s| {
            s.failed.push(id(NEW));
            Ok::<_, ve_release::layout::StateError>(())
        })
        .expect("a failed release recorded");
    let w = Watched::start(f.config(), settings(Mode::Download, false));
    let v = check_and_wait(&w);
    assert_eq!(state(&v), Some(&UpdateState::UpToDate { manual: true }));
    assert_eq!(f.server.hits(&payload_path("0.28.0")), 0);
}

#[test]
fn beta_offers_the_newer_of_beta_and_stable() {
    let f = Fixture::new();
    f.publish_new();
    let beta = archive("0.28.0-beta.1");
    let m = manifest(&f.server, Channel::Beta, 3, "0.28.0-beta.1", &beta);
    f.publish(&m, &f.keys.release, Reply::Body(beta));
    let mut s = settings(Mode::Notify, false);
    s.channel = Channel::Beta;
    let w = Watched::start(f.config(), s);
    let v = check_and_wait(&w);
    assert!(
        matches!(state(&v), Some(UpdateState::Available { version, .. }) if version == "0.28.0"),
        "{v:#?}"
    );
}

#[test]
fn a_channel_with_no_manifest_yet_has_no_release_not_a_failed_check() {
    let f = Fixture::new();
    f.publish_new();
    let mut s = settings(Mode::Notify, false);
    s.channel = Channel::Beta;
    let w = Watched::start(f.config(), s);
    let v = check_and_wait(&w);
    assert!(
        matches!(state(&v), Some(UpdateState::Available { version, .. }) if version == "0.28.0"),
        "a missing beta.json offers the newest stable release instead of failing: {v:#?}"
    );
    assert_eq!(f.server.hits("/beta.json"), 1);
    assert_eq!(
        f.server.hits("/beta.json.minisig"),
        0,
        "no manifest, no signature fetched"
    );
}

#[test]
fn a_switch_mark_good_and_a_failed_self_check_go_through_the_updater() {
    let f = Fixture::new();
    f.publish_new();
    let w = Watched::start(f.config(), settings(Mode::Download, false));
    check_and_wait(&w);
    w.releases.switch(RUNNING);
    let v = w.until("the switch back", |v| {
        v.installed.as_deref() == Some(RUNNING)
    });
    assert_eq!(v.newer(), None);
    drop(w);

    // the new release runs on trial and fails its self-check
    f.layout.switch(&id(NEW)).expect("switched");
    let config = Config {
        exe: f.layout.program(&id(NEW)),
        ..f.config()
    };
    let w = Watched::start(config, settings(Mode::Off, false));
    w.until("the updater to read the install", |v| v.updates.is_some());
    w.releases.fail("no window within 10 s");
    let v = w.until("the fall back", |v| v.installed.as_deref() == Some(RUNNING));
    assert!(
        v.problem
            .as_deref()
            .is_some_and(|p| p.contains("no window")),
        "{v:#?}"
    );
    assert!(
        v.updates.as_ref().is_some_and(|u| u.check.is_err()),
        "updates off: Check for updates says why not"
    );
}

#[test]
fn a_release_that_proved_itself_puts_its_launcher_in_place() {
    const FILE: &str = "app-launch";
    let f = Fixture::new();
    let new = f.add_release("0.28.0", "ef34aa0");
    fs::write(f.layout.release_dir(&new).join(FILE), "new").expect("the release's launcher");
    let launcher = f.root.path().join("App.exe");
    fs::write(&launcher, "old").expect("the launcher installed");
    f.layout.switch(&new).expect("on trial");
    let config = Config {
        exe: f.layout.program(&new),
        launcher: Some(launcher.clone()),
        launcher_file: Some(FILE.to_owned()),
        ..f.config()
    };
    let there = || fs::read_to_string(&launcher).expect("a launcher");
    let w = Watched::start(config, settings(Mode::Off, false));
    w.until("the updater to read the install", |v| v.updates.is_some());
    assert_eq!(there(), "old", "a release on trial leaves the launcher");
    w.releases.mark_good();
    w.until("the trial ended", |v| {
        v.releases
            .iter()
            .any(|r| r.id == new.as_str() && r.note.as_deref() == Some("proved itself here"))
    });
    assert_eq!(
        there(),
        "new",
        "the release's launcher runs from the next start"
    );
}

#[test]
fn a_build_without_keys_never_checks_but_lists_and_switches() {
    let f = Fixture::new();
    f.publish_new();
    let older = f.add_release("0.26.0", "aa11bb2");
    let config = Config {
        keys: None,
        ..f.config()
    };
    let w = Watched::start(config, settings(Mode::Download, true));
    let v = w.until("the updater to read the install", |v| v.updates.is_some());
    assert!(
        v.releases.iter().any(|r| r.id == older.as_str()),
        "the kept releases are listed: {v:#?}"
    );
    let u = v.updates.as_ref().expect("an update check");
    let words = "This build carries no release keys, so it cannot check for updates.";
    assert_eq!(u.check, Err(words.to_owned()));
    assert_eq!(u.about, words);
    w.releases.check();
    w.releases.download();
    // commands run in order: once the switch shows, the check and the download before it were handled
    w.releases.switch(older.as_str());
    let v = w.until("the switch", |v| {
        v.installed.as_deref() == Some(older.as_str())
    });
    assert_eq!(state(&v), Some(&UpdateState::Idle));
    assert_eq!(f.server.hits("/stable.json"), 0, "no request at all");
    assert_eq!(f.server.hits("/stable.json.minisig"), 0);
    assert_eq!(f.server.hits(&payload_path("0.28.0")), 0);
}

#[test]
fn a_development_build_shows_its_version_only() {
    let f = Fixture::new();
    let config = Config {
        exe: f.root.path().join("target/debug").join(support::PROGRAM),
        ..f.config()
    };
    let w = Watched::start(config, settings(Mode::Download, true));
    let v = w.releases.view();
    assert!(
        matches!(&v.running, Running::Other(why) if why.contains("development build")),
        "{v:#?}"
    );
    assert_eq!(v.updates, None);
    w.releases.check();
    assert_eq!(f.server.hits("/stable.json"), 0);
    assert!(w.releases.program().is_err());
}
