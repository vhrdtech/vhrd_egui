//! The manifest parser's fuzz property, shared by the fuzz target and the seed replay in ve_release's tests.
//!
//! Any bytes are a refusal or a manifest. A manifest writes and reads back as itself, and once signed by a key the
//! app embeds, `check` accepts it with its own app, channel, serial and target, refuses it for another app and as a
//! replay of a higher serial, and refuses the same bytes under a key the app does not hold.

use std::sync::OnceLock;

use minisign::{KeyAlgorithm, KeyPair};
use ve_release::manifest::{Expect, Keys, Manifest, Refused, check};

/// Throwaway keys made once per process: the trusted pair and a stranger.
struct TestKeys {
    release: KeyPair,
    stranger: KeyPair,
    keys: Keys,
}

fn test_keys() -> &'static TestKeys {
    // one owner: this file; the keys never change after the first call
    static KEYS: OnceLock<TestKeys> = OnceLock::new();
    KEYS.get_or_init(|| {
        let pair = || {
            KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
                .expect("a throwaway key pair")
        };
        let (release, backup, stranger) = (pair(), pair(), pair());
        let keys =
            Keys::new(&release.pk.to_base64(), &backup.pk.to_base64()).expect("two test keys");
        TestKeys {
            release,
            stranger,
            keys,
        }
    })
}

fn sign(key: &KeyPair, data: &[u8]) -> Vec<u8> {
    minisign::sign(Some(&key.pk), &key.sk, data, None, None)
        .expect("a signature")
        .into_string()
        .into_bytes()
}

/// Runs the property on one input; panics when it does not hold.
pub fn manifest(data: &[u8]) {
    let Ok(manifest) = Manifest::parse(data) else {
        return;
    };
    let json = manifest.to_json().expect("a parsed manifest writes");
    assert_eq!(
        Manifest::parse(json.as_bytes()).expect("a written manifest reads"),
        manifest
    );

    let keys = test_keys();
    let (target, entry) = manifest
        .targets
        .iter()
        .next()
        .expect("a parsed manifest has a target");
    let expect = Expect {
        app: &manifest.app,
        channel: manifest.channel,
        serial_seen: Some(manifest.serial),
        target,
        download_max: entry.size,
    };
    let verified = check(data, &sign(&keys.release, data), &keys.keys, &expect)
        .expect("a signed manifest passes");
    assert_eq!(verified.manifest(), &manifest);
    if let Some(higher) = manifest.serial.checked_add(1) {
        let replayed = check(
            data,
            &sign(&keys.release, data),
            &keys.keys,
            &Expect {
                serial_seen: Some(higher),
                ..expect
            },
        );
        assert!(
            matches!(replayed, Err(Refused::Replayed { .. })),
            "{replayed:?}"
        );
    }
    let other_app = if manifest.app == "other" {
        "another"
    } else {
        "other"
    };
    let elsewhere = check(
        data,
        &sign(&keys.release, data),
        &keys.keys,
        &Expect {
            app: other_app,
            ..expect
        },
    );
    assert!(
        matches!(elsewhere, Err(Refused::App { .. })),
        "{elsewhere:?}"
    );
    let stranger = check(data, &sign(&keys.stranger, data), &keys.keys, &expect);
    assert!(
        matches!(stranger, Err(Refused::Signature(_))),
        "{stranger:?}"
    );
}
