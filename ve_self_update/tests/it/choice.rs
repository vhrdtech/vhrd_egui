//! A person's choice of a release takes effect at once and holds: no download moves the install away from it.

use std::fs;

use ve_release::manifest::Channel;
use ve_release::view::{Fate, Releases, UpdateState, View};
use ve_self_update::Mode;

use crate::server::Reply;
use crate::state;
use crate::support::{
    Fixture, NEW, RUNNING, Watched, archive, id, manifest, payload_path, settings,
};

const OLDER: &str = "0.26.0-aa11bb2";

fn fate(v: &View) -> Option<&Fate> {
    Some(&v.updates.as_ref()?.newest.as_ref()?.fate)
}

fn held(v: &View) -> Option<&str> {
    v.updates.as_ref()?.held.as_deref()
}

fn ready(v: &View) -> bool {
    fate(v) == Some(&Fate::Ready(NEW.to_owned()))
}

fn downloading(v: &View) -> bool {
    matches!(state(v), Some(UpdateState::Downloading { done, .. }) if *done > 0)
}

#[test]
fn a_switch_during_a_stalled_download_is_taken_at_once_and_survives_a_restart() {
    let f = Fixture::new();
    f.add_release("0.26.0", "aa11bb2");
    let (payload, _) = f.publish_stalling();
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    w.until("the download", downloading);
    w.releases.switch(OLDER);
    let v = w.until("the switch", |v| v.installed.as_deref() == Some(OLDER));
    assert!(downloading(&v), "the download goes on: {v:#?}");
    assert_eq!(held(&v), Some(OLDER));
    assert_eq!(v.newer().map(|r| r.id.as_str()), Some(OLDER));
    assert!(v.went_back());
    drop(w);
    f.end_downloads();
    assert_eq!(f.layout.state().expect("state").current, Some(id(OLDER)));

    // the next start downloads the rest and adds the release, but leaves the choice
    f.serve(Reply::Body(payload));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    let v = w.until("the new release offered", ready);
    assert_eq!(v.installed.as_deref(), Some(OLDER));
    assert_eq!(f.layout.state().expect("state").current, Some(id(OLDER)));
}

#[test]
fn the_download_that_runs_ends_in_an_offer_after_a_switch() {
    let f = Fixture::new();
    f.add_release("0.26.0", "aa11bb2");
    let (payload, _) = f.publish_stalling();
    let mut s = settings(Mode::Download, true);
    s.retries_max = 1;
    s.keep_releases = 0;
    let w = Watched::start(f.config(), s);
    w.until("the download", downloading);
    w.releases.switch(OLDER);
    w.until("the switch", |v| v.installed.as_deref() == Some(OLDER));
    f.serve(Reply::Body(payload));
    f.server.release();
    let v = w.until("the new release offered", ready);
    assert_eq!(v.installed.as_deref(), Some(OLDER));

    // the offer taken: updates are followed again
    w.releases.switch(NEW);
    let v = w.until("the switch", |v| v.installed.as_deref() == Some(NEW));
    assert_eq!((held(&v), fate(&v)), (None, None));
}

#[test]
fn a_chosen_older_release_is_not_replaced_by_a_later_check() {
    let f = Fixture::new();
    f.publish_new();
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW)
    });
    w.releases.switch(RUNNING);
    w.until("the switch back", |v| held(v) == Some(RUNNING));
    drop(w);

    let newer = archive("0.29.0");
    let m = manifest(&f.server, Channel::Stable, 42, "0.29.0", &newer);
    f.publish(&m, &f.keys.release, Reply::Body(newer));
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    let newest = Fate::Ready("0.29.0-ef34aa0".to_owned());
    let v = w.until("the newest release offered", |v| fate(v) == Some(&newest));
    assert_eq!(v.installed.as_deref(), Some(RUNNING));
    assert_eq!(f.server.hits(&payload_path("0.29.0")), 1);

    // followed again: on to the newest, which is kept already
    w.releases.follow();
    let v = w.until("the newest installed", |v| {
        v.installed.as_deref() == Some("0.29.0-ef34aa0")
    });
    assert_eq!(held(&v), None);
    assert_eq!(f.server.hits(&payload_path("0.29.0")), 1);
}

#[test]
fn following_updates_again_checks_and_installs() {
    let f = Fixture::new();
    f.add_release("0.26.0", "aa11bb2");
    let w = Watched::start(f.config(), settings(Mode::Download, false));
    w.until("the updater to read the install", |v| v.updates.is_some());
    w.releases.switch(OLDER);
    w.until("the hold", |v| held(v) == Some(OLDER));
    f.publish_new();
    w.releases.follow();
    let v = w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW)
    });
    assert_eq!(held(&v), None);
}

#[test]
fn an_unreadable_choice_holds_until_the_person_chooses() {
    let f = Fixture::new();
    f.publish_new();
    fs::write(f.root.path().join("choice.json"), "{ broken").expect("a broken choice");
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    let v = w.until("the new release offered", ready);
    assert_eq!(v.installed.as_deref(), Some(RUNNING));
    assert!(v.problem.is_some(), "{v:#?}");
    w.releases.follow();
    w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW) && held(v).is_none()
    });
}

#[test]
fn the_newest_release_says_when_it_downloads_and_starts_on_a_click() {
    let f = Fixture::new();
    f.publish_new();
    fs::write(
        f.root.path().join("updates.json"),
        r#"{ "newest_seen": "0.28.0" }"#,
    )
    .expect("a record");
    let w = Watched::start(f.config(), settings(Mode::Download, false));
    let v = w.until("the updater to read the install", |v| v.updates.is_some());
    assert!(matches!(fate(&v), Some(Fate::DownloadsAt(_))), "{v:#?}");
    w.releases.download();
    w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW)
    });
    drop(w);

    let f = Fixture::new();
    fs::write(
        f.root.path().join("updates.json"),
        r#"{ "newest_seen": "0.28.0" }"#,
    )
    .expect("a record");
    let w = Watched::start(f.config(), settings(Mode::Notify, false));
    let v = w.until("the updater to read the install", |v| v.updates.is_some());
    assert_eq!(fate(&v), Some(&Fate::Waits));
}

#[test]
fn settings_take_effect_while_a_download_runs() {
    let f = Fixture::new();
    let (payload, _) = f.publish_stalling();
    let w = Watched::start(f.config(), settings(Mode::Download, true));
    w.until("the download", downloading);
    w.releases.check();
    w.releases.set_settings(settings(Mode::Off, false));
    let v = w.until("the download let go", |v| {
        state(v) == Some(&UpdateState::Idle)
    });
    assert!(v.updates.as_ref().is_some_and(|u| u.check.is_err()));
    assert_eq!(f.server.hits("/stable.json"), 1, "no check beside it");
    f.end_downloads();
    assert_eq!(f.leftovers().len(), 1, "what arrived is kept");

    // another channel is checked at once; it has the same release, so the download goes on
    f.serve(Reply::Body(payload));
    let mut s = settings(Mode::Notify, false);
    w.releases.set_settings(s.clone());
    w.releases.check();
    w.until("the offer", |v| {
        matches!(state(v), Some(UpdateState::Available { .. }))
    });
    s.mode = Mode::Download;
    s.channel = Channel::Beta;
    w.releases.set_settings(s);
    w.until("the new release installed", |v| {
        v.installed.as_deref() == Some(NEW)
    });
    assert_eq!(f.server.hits("/beta.json"), 1);
}
