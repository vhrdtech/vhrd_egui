//! The texts of a manifest reach the app after its check, and those of a refused one never do.

use std::sync::{Arc, Mutex};

use minisign::KeyPair;
use ve_release::manifest::{Channel, Manifest};
use ve_release::view::UpdateState;
use ve_self_update::{Config, Mode, OnAttached, Settings};

use crate::server::Reply;
use crate::support::{Fixture, Watched, archive, manifest, payload_path, settings};
use crate::{check_and_wait, failed, state};

const LIST: &str = "a-list";

/// What the app was told, in order: the text of [`LIST`] of each manifest.
#[derive(Clone, Default)]
struct Told(Arc<Mutex<Vec<Option<String>>>>);

impl Told {
    fn config(&self, f: &Fixture) -> Config {
        let told = self.clone();
        Config {
            attached: Some(OnAttached::new(move |attached| {
                let text = attached.get(LIST).map(str::to_owned);
                told.0.lock().expect("no panic before").push(text);
            })),
            ..f.config()
        }
    }

    fn all(&self) -> Vec<Option<String>> {
        self.0.lock().expect("no panic before").clone()
    }
}

/// The manifest of the release that runs, with `text` attached.
fn with_text(f: &Fixture, channel: Channel, serial: u64, text: Option<&str>) -> Manifest {
    let payload = archive("0.27.0");
    let mut m = manifest(&f.server, channel, serial, "0.27.0", &payload);
    if let Some(text) = text {
        m.attached.put(LIST, text).expect("attached");
    }
    m
}

fn publish(f: &Fixture, m: &Manifest, key: &KeyPair) {
    f.publish(m, key, Reply::Body(archive("0.27.0")));
}

#[test]
fn an_accepted_check_hands_the_texts_on_without_a_newer_release_or_another_request() {
    let f = Fixture::new();
    publish(
        &f,
        &with_text(&f, Channel::Stable, 41, Some("one")),
        &f.keys.release,
    );
    let told = Told::default();
    let w = Watched::start(told.config(&f), settings(Mode::Download, false));
    let v = check_and_wait(&w);
    assert_eq!(state(&v), Some(&UpdateState::UpToDate { manual: true }));
    assert_eq!(told.all(), [Some("one".to_owned())]);
    assert_eq!(f.server.hits("/stable.json"), 1);
    assert_eq!(f.server.hits("/stable.json.minisig"), 1);
    assert_eq!(f.server.hits(&payload_path("0.27.0")), 0);
}

#[test]
fn a_manifest_without_texts_says_so() {
    let f = Fixture::new();
    publish(
        &f,
        &with_text(&f, Channel::Stable, 41, None),
        &f.keys.release,
    );
    let told = Told::default();
    let w = Watched::start(told.config(&f), settings(Mode::Download, false));
    check_and_wait(&w);
    assert_eq!(told.all(), [None]);
}

#[test]
fn a_refused_manifest_hands_nothing_on() {
    let f = Fixture::new();
    publish(
        &f,
        &with_text(&f, Channel::Stable, 41, Some("good")),
        &f.keys.release,
    );
    let told = Told::default();
    let w = Watched::start(told.config(&f), settings(Mode::Download, false));
    check_and_wait(&w);
    drop(w);
    let good = [Some("good".to_owned())];

    let evil = |serial| with_text(&f, Channel::Stable, serial, Some("evil"));
    let mut beta = evil(50);
    beta.channel = Channel::Beta;
    let beta_json = beta.to_json().expect("a manifest").into_bytes();
    // by a stranger, of an older serial, of another channel, of another app
    let mut other_app = evil(50);
    other_app.app = "another".to_owned();
    for (what, m, key) in [
        ("a stranger's", evil(50), &f.keys.stranger),
        ("an older one", evil(40), &f.keys.release),
        ("another app's", other_app, &f.keys.release),
    ] {
        publish(&f, &m, key);
        let w = Watched::start(told.config(&f), settings(Mode::Download, false));
        let v = check_and_wait(&w);
        assert!(failed(&v).is_some(), "{what}: {v:#?}");
        assert_eq!(told.all(), good, "{what}");
    }
    let signature = crate::support::sign(&f.keys.release, &beta_json);
    f.server.route("/stable.json", Reply::Body(beta_json));
    f.server
        .route("/stable.json.minisig", Reply::Body(signature));
    let w = Watched::start(told.config(&f), settings(Mode::Download, false));
    let v = check_and_wait(&w);
    assert!(failed(&v).is_some(), "another channel's: {v:#?}");
    assert_eq!(told.all(), good, "another channel's");
}

#[test]
fn the_beta_channel_hands_on_the_texts_of_both_manifests() {
    let f = Fixture::new();
    publish(
        &f,
        &with_text(&f, Channel::Beta, 7, Some("of beta")),
        &f.keys.release,
    );
    publish(
        &f,
        &with_text(&f, Channel::Stable, 41, Some("of stable")),
        &f.keys.release,
    );
    let told = Told::default();
    let on_beta = Settings {
        channel: Channel::Beta,
        ..settings(Mode::Download, false)
    };
    let w = Watched::start(told.config(&f), on_beta);
    check_and_wait(&w);
    assert_eq!(
        told.all(),
        [Some("of beta".to_owned()), Some("of stable".to_owned())]
    );
}
