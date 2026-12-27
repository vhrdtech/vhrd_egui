//! The nightly channel: a person's choice of the channel moves the install there and back whatever the order of the
//! versions, no update ever does, and a manifest signed with another channel's key changes nothing.

use std::fs;

use minisign::KeyPair;
use ve_release::manifest::Channel;
use ve_release::trial;
use ve_release::view::{Releases, UpdateState};
use ve_self_update::{ChannelFrom, Mode, Settings};

use crate::server::Reply;
use crate::support::{Fixture, NEW, RUNNING, Watched, archive, id, manifest, settings};
use crate::{check_and_wait, failed, state};

const FIRST: &str = "0.28.0-nightly.20261227.1-ef34aa0";
const SECOND: &str = "0.28.0-nightly.20261227.2-ef34aa0";
const BETA: &str = "0.28.0-beta.3-ef34aa0";

fn on(channel: Channel, mode: Mode) -> Settings {
    Settings {
        channel,
        ..settings(mode, false)
    }
}

/// Publishes a beta that semver orders below the nightlies of the fixture.
fn publish_beta(f: &Fixture) {
    publish_beta_as(f, 3, 5);
}

fn publish_beta_as(f: &Fixture, beta: u64, serial: u64) {
    let version = format!("0.28.0-beta.{beta}");
    let payload = archive(&version);
    let m = manifest(&f.server, Channel::Beta, serial, &version, &payload);
    f.publish(&m, &f.keys.release, Reply::Body(payload));
}

/// An install whose running release is the first nightly, which proved itself.
fn on_nightly() -> Fixture {
    let f = Fixture::new();
    let nightly = f.add_release("0.28.0-nightly.20261227.1", "ef34aa0");
    f.layout.switch(&nightly).expect("installed");
    trial::mark_good(&f.layout, &nightly).expect("proved itself");
    f
}

fn installed(w: &Watched, release: &str) {
    w.until(release, |v| v.installed.as_deref() == Some(release));
}

#[test]
fn the_choice_of_a_channel_moves_the_install_to_nightly_and_back() {
    let f = Fixture::new();
    f.publish_nightly(1);
    publish_beta(&f);
    let w = Watched::start(f.nightly_config(RUNNING), on(Channel::Beta, Mode::Download));
    w.releases.check();
    installed(&w, BETA);
    assert_eq!(
        f.server.hits("/nightly.json"),
        0,
        "beta asks for no nightly"
    );

    // no check by hand: the choice is enough
    w.releases
        .set_settings(on(Channel::Nightly, Mode::Download));
    installed(&w, FIRST);

    // the beta is older than the nightly and kept already: it is switched to without a download
    w.releases.set_settings(on(Channel::Beta, Mode::Download));
    installed(&w, BETA);
}

#[test]
fn the_way_back_downloads_a_release_that_is_not_kept() {
    let f = on_nightly();
    publish_beta(&f);
    let w = Watched::start(
        f.nightly_config(FIRST),
        on(Channel::Nightly, Mode::Download),
    );
    w.releases.set_settings(on(Channel::Beta, Mode::Download));
    installed(&w, BETA);
}

/// The way back takes a release older than the installed one, but no manifest older than the last one seen there.
#[test]
fn the_way_back_refuses_a_manifest_older_than_the_last_one_seen_on_that_channel() {
    let f = Fixture::new();
    publish_beta_as(&f, 3, 5);
    f.publish_nightly(1);
    let w = Watched::start(f.nightly_config(RUNNING), on(Channel::Beta, Mode::Notify));
    let v = check_and_wait(&w);
    assert!(
        matches!(state(&v), Some(UpdateState::Available { .. })),
        "{v:#?}"
    );
    w.releases
        .set_settings(on(Channel::Nightly, Mode::Download));
    installed(&w, FIRST);

    publish_beta_as(&f, 2, 4);
    w.releases.set_settings(on(Channel::Beta, Mode::Download));
    let v = w.until("the refusal", |v| failed(v).is_some());
    let why = failed(&v).expect("a refused manifest");
    assert!(why.contains("beta manifest was refused"), "{why}");
    assert_eq!(v.installed.as_deref(), Some(FIRST));
}

#[test]
fn an_update_on_nightly_goes_to_the_next_nightly_and_never_to_a_newer_release_of_another_channel() {
    let f = on_nightly();
    f.publish_new();
    publish_beta(&f);
    f.publish_nightly(1);
    let w = Watched::start(
        f.nightly_config(FIRST),
        on(Channel::Nightly, Mode::Download),
    );
    let v = check_and_wait(&w);
    assert_eq!(state(&v), Some(&UpdateState::UpToDate { manual: true }));

    f.publish_nightly(2);
    w.releases.check();
    installed(&w, SECOND);
    assert_eq!(f.server.hits("/stable.json"), 0);
    assert_eq!(f.server.hits("/beta.json"), 0);
}

#[test]
fn a_nightly_that_a_person_switched_to_holds_on_another_channel() {
    let f = Fixture::new();
    f.add_release("0.28.0-nightly.20261227.1", "ef34aa0");
    f.publish_new();
    let w = Watched::start(
        f.nightly_config(RUNNING),
        on(Channel::Stable, Mode::Download),
    );
    w.until("the updater to read the install", |v| v.updates.is_some());
    w.releases.switch(FIRST);
    installed(&w, FIRST);
    w.releases.check();
    let v = w.until("the stable release kept", |v| {
        v.releases.iter().any(|r| r.id == NEW)
    });
    assert_eq!(v.installed.as_deref(), Some(FIRST), "{v:#?}");
    assert_eq!(
        v.updates.as_ref().and_then(|u| u.held.as_deref()),
        Some(FIRST)
    );
}

/// Publishes a manifest of `says` in the place of the channel `asked`, signed by `key`.
fn misplace(f: &Fixture, says: Channel, asked: Channel, key: &KeyPair) {
    let (serial, version) = match says {
        Channel::Nightly => (202_612_270_009, "0.29.0-nightly.20261227.9"),
        Channel::Stable | Channel::Beta => (900, "0.29.0"),
    };
    let payload = archive(version);
    let m = manifest(&f.server, says, serial, version, &payload);
    f.publish(&m, key, Reply::Body(payload));
    let json = m.to_json().expect("a manifest").into_bytes();
    let path = format!("/{}.json", asked.name());
    f.server.route(
        &format!("{path}.minisig"),
        Reply::Body(crate::support::sign(key, &json)),
    );
    f.server.route(&path, Reply::Body(json));
}

#[test]
fn a_manifest_of_another_key_or_channel_changes_nothing() {
    let f = Fixture::new();
    let (nightly, release, backup) = (&f.keys.nightly, &f.keys.release, &f.keys.backup);
    let cases = [
        (Channel::Stable, Channel::Stable, nightly),
        (Channel::Beta, Channel::Beta, nightly),
        (Channel::Nightly, Channel::Stable, nightly),
        (Channel::Nightly, Channel::Stable, release),
        (Channel::Nightly, Channel::Nightly, release),
        (Channel::Stable, Channel::Nightly, nightly),
        (Channel::Beta, Channel::Nightly, nightly),
        (Channel::Beta, Channel::Nightly, release),
        (Channel::Stable, Channel::Nightly, backup),
    ];
    let before = f.snapshot();
    for (says, asked, key) in cases {
        misplace(&f, says, asked, key);
        let w = Watched::start(f.nightly_config(RUNNING), on(asked, Mode::Download));
        let v = check_and_wait(&w);
        let why = failed(&v).unwrap_or_else(|| panic!("{says} for {asked}: {v:#?}"));
        assert!(why.contains("manifest was refused"), "{why}");
        assert_eq!(f.snapshot(), before, "{says} for {asked}");
    }
}

#[test]
fn an_older_nightly_manifest_is_refused_after_a_newer_one() {
    let f = Fixture::new();
    f.publish_nightly(2);
    let config = || f.nightly_config(RUNNING);
    let w = Watched::start(config(), on(Channel::Nightly, Mode::Notify));
    check_and_wait(&w);
    drop(w);
    assert!(
        !f.root.path().join("updates.json").exists(),
        "a release from before the channel would refuse to update"
    );
    f.publish_nightly(1);
    let w = Watched::start(config(), on(Channel::Nightly, Mode::Notify));
    let v = check_and_wait(&w);
    let why = failed(&v).expect("a refused manifest");
    assert!(why.contains("nightly manifest was refused"), "{why}");
}

#[test]
fn a_build_without_the_nightly_key_says_so_and_asks_for_nothing() {
    let f = Fixture::new();
    f.publish_nightly(1);
    let w = Watched::start(f.config(), on(Channel::Nightly, Mode::Download));
    let v = w.until("the updater to read the install", |v| v.updates.is_some());
    let why = "This build has no nightly channel: choose another channel to get updates.";
    let updates = v.updates.as_ref().expect("the updates");
    assert_eq!(updates.check, Err(why.to_owned()));
    assert_eq!(updates.about, why);
    w.releases.check();
    w.releases.download();
    // the updater takes its commands in order: once it moved to stable, the two before are done
    f.publish_new();
    w.releases.set_settings(on(Channel::Stable, Mode::Download));
    installed(&w, NEW);
    assert_eq!(f.server.hits("/nightly.json"), 0);
}

#[test]
fn the_nightly_record_is_its_own_file() {
    let f = Fixture::new();
    let nightly = f.publish_nightly(1);
    let w = Watched::start(
        f.nightly_config(RUNNING),
        on(Channel::Nightly, Mode::Notify),
    );
    check_and_wait(&w);
    let kept = fs::read_to_string(f.root.path().join("updates-nightly.json")).expect("the record");
    assert!(kept.contains(&nightly), "{kept}");
    assert_eq!(f.layout.state().expect("state").current, Some(id(RUNNING)));
}

/// An app that lost its nightly key goes on with a nightly that the backup key signed.
#[test]
fn a_nightly_signed_by_the_backup_key_is_installed() {
    let f = on_nightly();
    f.publish_nightly_of(20_261_227, 2, &f.keys.backup);
    let w = Watched::start(
        f.nightly_config(FIRST),
        on(Channel::Nightly, Mode::Download),
    );
    w.releases.check();
    installed(&w, SECOND);
}

#[test]
fn a_nightly_of_a_day_still_to_come_is_refused_and_leaves_no_trace() {
    let f = on_nightly();
    f.publish_nightly_of(99_991_231, 9999, &f.keys.nightly);
    let w = Watched::start(
        f.nightly_config(FIRST),
        on(Channel::Nightly, Mode::Download),
    );
    let v = check_and_wait(&w);
    let why = failed(&v).expect("a refused manifest");
    assert!(why.contains("a day still to come"), "{why}");
    f.publish_nightly(2);
    w.releases.check();
    installed(&w, SECOND);
}

/// What one key signed last does not bind the key in its place.
#[test]
fn a_new_nightly_key_counts_its_serials_anew() {
    let f = on_nightly();
    f.publish_nightly(9);
    let start = |config| Watched::start(config, on(Channel::Nightly, Mode::Notify));
    let w = start(f.nightly_config(FIRST));
    let v = check_and_wait(&w);
    assert!(
        matches!(state(&v), Some(UpdateState::Available { .. })),
        "{v:#?}"
    );
    drop(w);

    let next = &f.keys.stranger;
    f.publish_nightly_of(20_261_227, 2, next);
    let keys = f
        .keys
        .keys()
        .with_nightly(&next.pk.to_base64())
        .expect("a key");
    let config = || ve_self_update::Config {
        keys: Some(keys.clone()),
        ..f.nightly_config(FIRST)
    };
    let w = start(config());
    let v = check_and_wait(&w);
    assert!(
        matches!(state(&v), Some(UpdateState::Available { .. })),
        "{v:#?}"
    );
    drop(w);

    f.publish_nightly_of(20_261_227, 1, next);
    let v = check_and_wait(&start(config()));
    let why = failed(&v).expect("an older manifest of the same key");
    assert!(why.contains("nightly manifest was refused"), "{why}");
}

/// Checks once on nightly's side with `settings` and expects that nothing older came, then that the next nightly does.
fn stays_on_nightly(f: &Fixture, settings: Settings) {
    let before = f.snapshot();
    let w = Watched::start(f.nightly_config(FIRST), settings);
    let v = check_and_wait(&w);
    assert_eq!(state(&v), Some(&UpdateState::UpToDate { manual: true }));
    assert_eq!(f.snapshot(), before);
    f.publish_nightly(2);
    w.releases.check();
    installed(&w, SECOND);
    assert_eq!(f.server.hits("/stable.json"), 0);
}

/// The settings say stable, as they do before anybody chose, and nobody asked to leave nightly.
#[test]
fn a_nightly_installed_by_hand_follows_nightly_until_the_channel_is_changed() {
    let f = on_nightly();
    publish_stable_below(&f);
    f.publish_nightly(1);
    stays_on_nightly(&f, on(Channel::Stable, Mode::Download));

    publish_beta(&f);
    let w = Watched::start(
        f.nightly_config(SECOND),
        on(Channel::Stable, Mode::Download),
    );
    let v = w.until("the updater to read the install", |v| v.updates.is_some());
    let about = &v.updates.as_ref().expect("the updates").about;
    assert!(about.contains("installed by hand"), "{about}");
    w.releases.set_settings(on(Channel::Beta, Mode::Download));
    installed(&w, BETA);
}

/// Publishes stable 0.27.5, older than the nightlies.
fn publish_stable_below(f: &Fixture) {
    let payload = archive("0.27.5");
    let m = manifest(&f.server, Channel::Stable, 40, "0.27.5", &payload);
    f.publish(&m, &f.keys.release, Reply::Body(payload));
}

#[test]
fn settings_that_do_not_read_move_nothing_off_nightly() {
    let f = on_nightly();
    publish_stable_below(&f);
    f.publish_nightly(1);
    // once with the choice of the person, then with a file that lost it
    let w = Watched::start(
        f.nightly_config(FIRST),
        on(Channel::Nightly, Mode::Download),
    );
    check_and_wait(&w);
    let unread = Settings {
        channel_from: ChannelFrom::Unread,
        ..on(Channel::Stable, Mode::Download)
    };
    w.releases.set_settings(unread.clone());
    drop(w);
    stays_on_nightly(&f, unread);
}

/// The other way: a stable install whose settings do not read stays off nightly.
#[test]
fn settings_that_do_not_read_move_nothing_to_nightly() {
    let f = Fixture::new();
    f.publish_nightly(1);
    f.publish_new();
    let unread = Settings {
        channel_from: ChannelFrom::Unread,
        ..on(Channel::Nightly, Mode::Download)
    };
    let w = Watched::start(f.nightly_config(RUNNING), unread);
    w.releases.check();
    installed(&w, NEW);
    assert_eq!(f.server.hits("/nightly.json"), 0);
}

/// The choice is kept: a PC that was off the line when the person chose moves at a later start.
#[test]
fn a_move_that_found_no_release_goes_on_after_a_restart() {
    let f = on_nightly();
    f.publish_nightly(1);
    let w = Watched::start(
        f.nightly_config(FIRST),
        on(Channel::Nightly, Mode::Download),
    );
    check_and_wait(&w);
    w.releases.set_settings(on(Channel::Beta, Mode::Download));
    w.until("the empty channel", |v| {
        v.updates
            .as_ref()
            .is_some_and(|u| u.channel == Channel::Beta)
            && matches!(state(v), Some(UpdateState::UpToDate { .. }))
    });
    drop(w);
    publish_beta(&f);
    let w = Watched::start(f.nightly_config(FIRST), on(Channel::Beta, Mode::Download));
    w.releases.check();
    installed(&w, BETA);
}

/// The app runs a stable release while somebody installs a nightly over it.
#[test]
fn a_nightly_installed_by_hand_under_a_running_app_stays() {
    let f = Fixture::new();
    publish_stable_below(&f);
    f.publish_nightly(1);
    let w = Watched::start(
        f.nightly_config(RUNNING),
        on(Channel::Stable, Mode::Download),
    );
    w.until("the updater to read the install", |v| v.updates.is_some());
    let nightly = f.add_release("0.28.0-nightly.20261227.1", "ef34aa0");
    f.layout.switch(&nightly).expect("installed by hand");
    w.releases.check();
    let v = w.until("the check on nightly", |v| {
        v.updates
            .as_ref()
            .is_some_and(|u| u.channel == Channel::Nightly)
            && matches!(state(v), Some(UpdateState::UpToDate { .. }))
    });
    assert_eq!(v.installed.as_deref(), Some(FIRST));
}

/// An install from before the app kept its channel: the setting says beta, and a nightly is put over the beta by hand.
#[test]
fn a_nightly_installed_by_hand_over_a_beta_stays_until_the_channel_is_changed() {
    let f = on_nightly();
    publish_beta(&f);
    f.publish_nightly(1);
    let w = Watched::start(f.nightly_config(FIRST), on(Channel::Beta, Mode::Download));
    let v = check_and_wait(&w);
    assert_eq!(state(&v), Some(&UpdateState::UpToDate { manual: true }));
    assert_eq!(v.installed.as_deref(), Some(FIRST));
    f.publish_nightly(2);
    w.releases.check();
    installed(&w, SECOND);
    assert_eq!(f.server.hits("/beta.json"), 0);

    publish_stable_below(&f);
    w.releases.set_settings(on(Channel::Stable, Mode::Download));
    installed(&w, "0.27.5-ef34aa0");
}

/// The setting names nightly before the app ever kept a channel.
#[test]
fn a_beta_whose_settings_say_nightly_moves_there_at_the_first_start() {
    let f = Fixture::new();
    let beta = f.add_release("0.28.0-beta.3", "ef34aa0");
    f.layout.switch(&beta).expect("installed");
    trial::mark_good(&f.layout, &beta).expect("proved itself");
    f.publish_nightly(1);
    let w = Watched::start(f.nightly_config(BETA), on(Channel::Nightly, Mode::Download));
    w.releases.check();
    installed(&w, FIRST);
}

fn unnamed(channel: Channel) -> Settings {
    Settings {
        channel_from: ChannelFrom::Elsewhere,
        ..on(channel, Mode::Download)
    }
}

/// The settings file is gone or empty: the default is nobody's choice to leave nightly.
#[test]
fn only_a_file_that_names_another_channel_takes_an_install_off_nightly() {
    for chosen in [true, false] {
        let f = on_nightly();
        publish_stable_below(&f);
        f.publish_nightly(1);
        if chosen {
            let w = Watched::start(
                f.nightly_config(FIRST),
                on(Channel::Nightly, Mode::Download),
            );
            check_and_wait(&w);
            w.releases.set_settings(unnamed(Channel::Stable));
        }
        stays_on_nightly(&f, unnamed(Channel::Stable));

        let w = Watched::start(f.nightly_config(SECOND), unnamed(Channel::Stable));
        let v = w.until("the updater to read the install", |v| v.updates.is_some());
        let about = &v.updates.as_ref().expect("the updates").about;
        assert!(about.contains("stable is in no settings file"), "{about}");
        // the same channel, now in the file
        w.releases.set_settings(on(Channel::Stable, Mode::Download));
        installed(&w, "0.27.5-ef34aa0");
    }
}

/// Off nightly a channel that no file names counts as before.
#[test]
fn a_default_channel_still_takes_an_install_from_beta_to_stable() {
    let f = Fixture::new();
    publish_beta_as(&f, 4, 5);
    f.publish_new();
    let w = Watched::start(f.nightly_config(RUNNING), on(Channel::Beta, Mode::Off));
    w.until("the updater to read the install", |v| v.updates.is_some());
    w.releases.set_settings(unnamed(Channel::Stable));
    w.releases.check();
    installed(&w, NEW);
    assert_eq!(f.server.hits("/beta.json"), 0);
}

/// The settings file and the kept choice are both lost.
#[test]
fn an_unreadable_choice_without_a_settings_file_leaves_no_nightly() {
    let f = on_nightly();
    publish_stable_below(&f);
    f.publish_nightly(1);
    fs::write(f.root.path().join("choice.json"), "{ broken").expect("a broken choice");
    let w = Watched::start(f.nightly_config(FIRST), unnamed(Channel::Stable));
    check_and_wait(&w);
    drop(w);
    assert_eq!(f.layout.state().expect("state").current, Some(id(FIRST)));
    assert_eq!(f.server.hits("/stable.json"), 0);
}
