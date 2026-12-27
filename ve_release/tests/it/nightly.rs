//! The nightly channel: its key counts for nightly alone, the release key never there and the backup key there too, its manifests carry a
//! nightly version and no other channel does, and an app without the key has no such channel.

use minisign::KeyPair;
use ve_release::manifest::{
    Channel, Expect, Invalid, KeyError, Manifest, Nightly, Refused, SignatureError, Signer,
    Version, check,
};

use crate::support::{TestKeys, expect, sample, sign};

const CHANNELS: [Channel; 3] = [Channel::Stable, Channel::Beta, Channel::Nightly];

/// A good manifest of `channel`.
fn good(channel: Channel) -> Manifest {
    match channel {
        Channel::Stable => sample(channel, 41, "0.28.0"),
        Channel::Beta => sample(channel, 41, "0.28.0-beta.1"),
        Channel::Nightly => sample(channel, 202_612_270_001, "0.28.0-nightly.20261227.1"),
    }
}

fn signed(manifest: &Manifest, key: &KeyPair) -> (Vec<u8>, Vec<u8>) {
    let json = manifest.to_json().expect("a valid manifest").into_bytes();
    let signature = sign(key, &json);
    (json, signature)
}

/// Every key against every manifest against every channel asked for: accepted only where the key is trusted for the
/// channel asked and the manifest is of that channel.
#[test]
fn a_key_counts_only_for_its_channel_and_its_manifest() {
    let keys = TestKeys::new();
    let app = keys.with_nightly();
    let pairs = [
        (&keys.release, Some(Signer::Release)),
        (&keys.backup, Some(Signer::Backup)),
        (&keys.nightly, Some(Signer::Nightly)),
        (&keys.stranger, None),
    ];
    for (key, signer) in pairs {
        for says in CHANNELS {
            let (json, signature) = signed(&good(says), key);
            for asked in CHANNELS {
                let case = format!("{signer:?} signs {says}, {asked} asked");
                let trusted = match signer {
                    Some(Signer::Nightly) => asked == Channel::Nightly,
                    Some(Signer::Release) => asked != Channel::Nightly,
                    Some(Signer::Backup) => true,
                    None => false,
                };
                match check(&json, &signature, &app, &expect(asked)) {
                    Ok(verified) => {
                        assert!(trusted, "{case}");
                        assert_eq!(says, asked, "{case}");
                        assert_eq!(Some(verified.signer()), signer, "{case}");
                    }
                    Err(Refused::Signature(SignatureError::Verify(_))) => {
                        assert!(!trusted, "{case}");
                    }
                    Err(Refused::Channel { .. }) => {
                        assert!(trusted, "{case}");
                        assert_ne!(says, asked, "{case}");
                    }
                    Err(other) => panic!("{case}: {other}"),
                }
            }
        }
    }
}

/// A build service signs with the stock program: minisign 2.0.1 `-S -W` with an Ed25519 key signed these files, a
/// throwaway one that is gone.
#[test]
fn a_nightly_signed_by_the_stock_minisign_passes() {
    let keys = TestKeys::new();
    let app = keys
        .keys()
        .with_nightly(include_str!("snapshots/stock-nightly.pub"))
        .expect("a stock .pub file");
    let json = include_bytes!("snapshots/stock-nightly.json");
    let signature = include_bytes!("snapshots/stock-nightly.json.minisig");
    let verified = check(json, signature, &app, &expect(Channel::Nightly)).expect("a nightly");
    assert_eq!(verified.signer(), Signer::Nightly);
}

#[test]
fn an_app_without_a_nightly_key_has_no_nightly_channel() {
    let keys = TestKeys::new();
    let app = keys.keys();
    assert!(!app.has(Channel::Nightly));
    assert!(app.has(Channel::Stable));
    assert!(app.has(Channel::Beta));
    assert!(keys.with_nightly().has(Channel::Nightly));
    for key in [&keys.release, &keys.backup, &keys.nightly] {
        let (json, signature) = signed(&good(Channel::Nightly), key);
        let refused = check(&json, &signature, &app, &expect(Channel::Nightly));
        assert!(
            matches!(refused, Err(Refused::Signature(SignatureError::NoNightly))),
            "{refused:?}"
        );
    }
}

#[test]
fn a_nightly_key_that_is_the_release_or_the_backup_key_is_refused() {
    let keys = TestKeys::new();
    for key in [&keys.release, &keys.backup] {
        let refused = keys.keys().with_nightly(&key.pk.to_base64());
        assert!(matches!(refused, Err(KeyError::NightlySame)), "{refused:?}");
    }
    let refused = keys.keys().with_nightly("not a key");
    assert!(matches!(refused, Err(KeyError::Nightly(_))), "{refused:?}");
}

#[test]
fn a_nightly_of_a_day_still_to_come_is_refused() {
    let keys = TestKeys::new();
    // the check runs on 27 Dec 2026
    for (day, passes) in [(20_261_229, true), (20_261_230, false), (99_991_231, false)] {
        let version = format!("0.28.0-nightly.{day}.1");
        let nightly = sample(Channel::Nightly, day * 10_000 + 1, &version);
        for key in [&keys.nightly, &keys.backup] {
            let (json, signature) = signed(&nightly, key);
            let checked = check(
                &json,
                &signature,
                &keys.with_nightly(),
                &expect(Channel::Nightly),
            );
            match checked {
                Ok(_) => assert!(passes, "{day}"),
                Err(Refused::Ahead { .. }) => assert!(!passes, "{day}"),
                Err(other) => panic!("{day}: {other}"),
            }
        }
    }
}

#[test]
fn the_key_that_signed_is_named_by_its_line_and_only_where_it_counts() {
    let keys = TestKeys::new();
    let app = keys.with_nightly();
    let by = |key: &KeyPair, channel| {
        let line = app.signed_by(b"data", &sign(key, b"data"), channel);
        line.map(str::to_owned)
    };
    let line = |key: &KeyPair| Some(key.pk.to_base64());
    assert_eq!(by(&keys.nightly, Channel::Nightly), line(&keys.nightly));
    assert_eq!(by(&keys.backup, Channel::Nightly), line(&keys.backup));
    assert_eq!(by(&keys.release, Channel::Stable), line(&keys.release));
    assert_eq!(by(&keys.release, Channel::Nightly), None);
    assert_eq!(by(&keys.nightly, Channel::Beta), None);
    assert_eq!(by(&keys.stranger, Channel::Nightly), None);
}

#[test]
fn a_nightly_seen_before_or_a_higher_serial_refuses_an_older_nightly() {
    let keys = TestKeys::new();
    let manifest = good(Channel::Nightly);
    let (json, signature) = signed(&manifest, &keys.nightly);
    let seen = |serial| Expect {
        serial_seen: Some(serial),
        ..expect(Channel::Nightly)
    };
    check(
        &json,
        &signature,
        &keys.with_nightly(),
        &seen(manifest.serial),
    )
    .expect("the same manifest again");
    let replayed = check(
        &json,
        &signature,
        &keys.with_nightly(),
        &seen(manifest.serial + 1),
    );
    assert!(
        matches!(replayed, Err(Refused::Replayed { .. })),
        "{replayed:?}"
    );
}

#[test]
fn only_a_nightly_carries_a_nightly_version_and_its_serial() {
    let version = "0.28.0-nightly.20261227.1";
    for channel in [Channel::Stable, Channel::Beta] {
        let refused = sample(channel, 202_612_270_001, version).to_json();
        assert_eq!(refused, Err(Invalid::Version(channel)));
    }
    for other in ["0.28.0", "0.28.0-beta.1", "0.28.0-nightly.1"] {
        let refused = sample(Channel::Nightly, 41, other).to_json();
        assert_eq!(refused, Err(Invalid::Version(Channel::Nightly)), "{other}");
    }
    let refused = sample(Channel::Nightly, 202_612_270_002, version).to_json();
    assert_eq!(refused, Err(Invalid::NightlySerial));
}

#[test]
fn a_nightly_version_has_one_form() {
    let of = |v: &str| Nightly::of(&Version::parse(v).expect("a version"));
    for good in ["0.37.0-nightly.20261227.1", "1.0.0-nightly.20270101.9999"] {
        assert!(of(good).is_some(), "{good}");
    }
    for bad in [
        "0.37.0",
        "0.37.0-beta.20261227.1",
        "0.37.0-nightly",
        "0.37.0-nightly.20261227",
        "0.37.0-nightly.20261227.0",
        "0.37.0-nightly.20261227.10000",
        "0.37.0-nightly.20261227.1.2",
        "0.37.0-nightly.20261227.x",
        "0.37.0-nightly.2026122.1",
        "0.37.0-nightly.20261327.1",
        "0.37.0-nightly.20261200.1",
        "0.37.0-nightly.20261227.1+build",
        "0.37.0-Nightly.20261227.1",
    ] {
        assert_eq!(of(bad), None, "{bad}");
    }
}

#[test]
fn each_nightly_is_newer_than_the_one_before() {
    let versions = [
        "0.37.0-nightly.20261227.9",
        "0.37.0-nightly.20261227.10",
        "0.37.0-nightly.20261228.1",
        "0.37.0-nightly.20270101.1",
    ]
    .map(|v| Version::parse(v).expect("a version"));
    for pair in versions.windows(2) {
        assert!(pair[0] < pair[1], "{} < {}", pair[0], pair[1]);
        let serial = |v| Nightly::of(v).expect("a nightly").serial();
        assert!(serial(&pair[0]) < serial(&pair[1]));
    }
}

#[test]
fn a_nightly_reads_only_its_own_manifest_and_nobody_else_reads_it() {
    assert_eq!(Channel::Nightly.manifests(), [Channel::Nightly]);
    for channel in [Channel::Stable, Channel::Beta] {
        assert!(!channel.manifests().contains(&Channel::Nightly));
    }
}
