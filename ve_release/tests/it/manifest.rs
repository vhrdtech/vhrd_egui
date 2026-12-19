//! The manifest check: a good manifest passes; forged, replayed, wrong-channel and oversized ones are refused.

use minisign::KeyAlgorithm;
use ve_release::manifest::{
    Bytes, Channel, File, Invalid, KeyError, Keys, MANIFEST_MAX, Manifest, PayloadError, Refused,
    SIGNATURE_MAX, SignatureError, Signer, Version, check, newest,
};

use crate::support::{PAYLOAD, TARGET, TestKeys, expect, pair, sample, sign};

/// A manifest and its signature by `key`.
fn signed(manifest: &Manifest, key: &minisign::KeyPair) -> (Vec<u8>, Vec<u8>) {
    let json = manifest.to_json().expect("a valid manifest").into_bytes();
    let signature = sign(key, &json);
    (json, signature)
}

#[test]
fn a_good_manifest_passes_with_its_target_and_payload() {
    let keys = TestKeys::new();
    let manifest = sample(Channel::Stable, 41, "0.28.0");
    let (json, signature) = signed(&manifest, &keys.release);

    let verified =
        check(&json, &signature, &keys.keys(), &expect(Channel::Stable)).expect("a good manifest");

    assert_eq!(verified.manifest(), &manifest);
    assert_eq!(verified.signer(), Signer::Release);
    assert_eq!(verified.target(), &manifest.targets[TARGET]);
    assert!(verified.is_newer_than(&Version::new(0, 27, 3)));
    assert!(!verified.is_newer_than(&Version::new(0, 28, 0)));
    assert!(!verified.is_newer_than(&Version::parse("0.28.0+local").expect("a version")));
    assert!(verified.is_newer_than(&Version::parse("0.28.0-beta.4").expect("a version")));
    let mut payload = verified.payload_check();
    for chunk in PAYLOAD.chunks(5) {
        payload.update(chunk).expect("within the size");
    }
    payload.finish().expect("the payload of the manifest");
}

#[test]
fn the_backup_key_signs_as_well() {
    let keys = TestKeys::new();
    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.backup);

    let verified = check(&json, &signature, &keys.keys(), &expect(Channel::Stable))
        .expect("signed by the backup");

    assert_eq!(verified.signer(), Signer::Backup);
}

#[test]
fn the_post_quantum_signature_of_an_embedded_key_passes() {
    let release = pair(KeyAlgorithm::SlhDsa);
    let backup = pair(KeyAlgorithm::Ed25519);
    let keys = Keys::new(&release.pk.to_base64(), &backup.pk.to_base64()).expect("two keys");
    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &release);

    assert!(
        signature.len() as u64 <= SIGNATURE_MAX.0,
        "an SLH-DSA signature fits SIGNATURE_MAX"
    );
    check(&json, &signature, &keys, &expect(Channel::Stable)).expect("an SLH-DSA signature");
}

#[test]
fn a_manifest_signed_by_another_key_is_refused() {
    let keys = TestKeys::new();
    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.stranger);

    let refused = check(&json, &signature, &keys.keys(), &expect(Channel::Stable));

    assert!(
        matches!(
            refused,
            Err(Refused::Signature(SignatureError::Verify(
                minisign_verify::Error::UnexpectedKeyId
            )))
        ),
        "{refused:?}"
    );
}

#[test]
fn a_manifest_changed_after_signing_is_refused() {
    let keys = TestKeys::new();
    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);
    let forged = String::from_utf8(json)
        .expect("JSON")
        .replace("\"serial\": 41", "\"serial\": 99");

    let refused = check(
        forged.as_bytes(),
        &signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );

    assert!(
        matches!(
            refused,
            Err(Refused::Signature(SignatureError::Verify(
                minisign_verify::Error::InvalidSignature
            )))
        ),
        "{refused:?}"
    );
}

#[test]
fn a_signature_of_another_manifest_is_refused() {
    let keys = TestKeys::new();
    let (json, _) = signed(&sample(Channel::Stable, 42, "0.29.0"), &keys.release);
    let (_, older_signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);

    let refused = check(
        &json,
        &older_signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );

    assert!(
        matches!(refused, Err(Refused::Signature(SignatureError::Verify(_)))),
        "{refused:?}"
    );
}

#[test]
fn a_changed_trusted_comment_is_refused() {
    let keys = TestKeys::new();
    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);
    let forged = String::from_utf8(signature)
        .expect("text")
        .replace("file:stable.json", "file:beta.json");

    let refused = check(
        &json,
        forged.as_bytes(),
        &keys.keys(),
        &expect(Channel::Stable),
    );

    assert!(
        matches!(refused, Err(Refused::Signature(SignatureError::Verify(_)))),
        "{refused:?}"
    );
}

#[test]
fn a_signature_that_is_no_signature_is_refused() {
    let keys = TestKeys::new();
    let (json, _) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);

    let garbage = check(
        &json,
        b"untrusted comment: x\nnot base64\n",
        &keys.keys(),
        &expect(Channel::Stable),
    );
    let binary = check(
        &json,
        &[0xff, 0xfe, 0x00],
        &keys.keys(),
        &expect(Channel::Stable),
    );
    let empty = check(&json, b"", &keys.keys(), &expect(Channel::Stable));

    assert!(
        matches!(garbage, Err(Refused::Signature(SignatureError::Decode(_)))),
        "{garbage:?}"
    );
    assert!(
        matches!(binary, Err(Refused::Signature(SignatureError::NotText(_)))),
        "{binary:?}"
    );
    assert!(
        matches!(empty, Err(Refused::Signature(SignatureError::Decode(_)))),
        "{empty:?}"
    );
}

#[test]
fn an_older_serial_is_a_replay_and_the_same_serial_passes() {
    let keys = TestKeys::new();
    let (old_json, old_signature) = signed(&sample(Channel::Stable, 39, "0.27.0"), &keys.release);
    let (same_json, same_signature) = signed(&sample(Channel::Stable, 40, "0.27.1"), &keys.release);

    let replayed = check(
        &old_json,
        &old_signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );
    let same = check(
        &same_json,
        &same_signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );
    let first = check(
        &old_json,
        &old_signature,
        &keys.keys(),
        &ve_release::manifest::Expect {
            serial_seen: None,
            ..expect(Channel::Stable)
        },
    );

    assert!(
        matches!(
            replayed,
            Err(Refused::Replayed {
                serial: 39,
                seen: 40
            })
        ),
        "{replayed:?}"
    );
    same.expect("the serial seen before, again");
    first.expect("no serial seen yet");
}

#[test]
fn a_manifest_of_another_channel_is_refused() {
    let keys = TestKeys::new();
    let (json, signature) = signed(&sample(Channel::Beta, 41, "0.29.0-beta.1"), &keys.release);

    let refused = check(&json, &signature, &keys.keys(), &expect(Channel::Stable));

    assert!(
        matches!(
            refused,
            Err(Refused::Channel {
                expected: Channel::Stable,
                found: Channel::Beta
            })
        ),
        "{refused:?}"
    );
}

#[test]
fn a_manifest_of_another_app_is_refused() {
    let keys = TestKeys::new();
    let mut manifest = sample(Channel::Stable, 41, "0.28.0");
    manifest.app = "other_app".to_owned();
    let (json, signature) = signed(&manifest, &keys.release);

    let refused = check(&json, &signature, &keys.keys(), &expect(Channel::Stable));

    assert!(
        matches!(&refused, Err(Refused::App { expected, found }) if expected == "scopewright" && found == "other_app"),
        "{refused:?}"
    );
}

#[test]
fn a_payload_over_the_download_limit_is_refused() {
    let keys = TestKeys::new();
    let mut manifest = sample(Channel::Stable, 41, "0.28.0");
    let target = manifest
        .targets
        .get_mut(TARGET)
        .expect("the sample's target");
    target.size = Bytes((1 << 20) + 1);
    let (json, signature) = signed(&manifest, &keys.release);

    let refused = check(&json, &signature, &keys.keys(), &expect(Channel::Stable));

    assert!(
        matches!(
            refused,
            Err(Refused::Oversized {
                size: Bytes(1_048_577),
                max: Bytes(1_048_576)
            })
        ),
        "{refused:?}"
    );
}

#[test]
fn a_manifest_or_signature_over_its_limit_is_refused_before_anything_else() {
    let keys = TestKeys::new();
    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);
    let mut long_json = json.clone();
    long_json.resize(MANIFEST_MAX.0 as usize + 1, b' ');
    let mut long_signature = signature.clone();
    long_signature.resize(SIGNATURE_MAX.0 as usize + 1, b'\n');

    let long_manifest = check(
        &long_json,
        &signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );
    let long_sig = check(
        &json,
        &long_signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );

    assert!(
        matches!(
            long_manifest,
            Err(Refused::TooLarge {
                file: File::Manifest,
                ..
            })
        ),
        "{long_manifest:?}"
    );
    assert!(
        matches!(
            long_sig,
            Err(Refused::TooLarge {
                file: File::Signature,
                ..
            })
        ),
        "{long_sig:?}"
    );
}

#[test]
fn a_release_without_the_apps_target_is_refused() {
    let keys = TestKeys::new();
    let mut manifest = sample(Channel::Stable, 41, "0.28.0");
    manifest.targets.remove(TARGET);
    let (json, signature) = signed(&manifest, &keys.release);

    let refused = check(&json, &signature, &keys.keys(), &expect(Channel::Stable));

    assert!(
        matches!(&refused, Err(Refused::NoTarget { target }) if target == TARGET),
        "{refused:?}"
    );
}

#[test]
fn another_schema_is_refused_even_when_signed() {
    let keys = TestKeys::new();
    let (json, _) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);
    let schema_2 = String::from_utf8(json)
        .expect("JSON")
        .replace("\"schema\": 1", "\"schema\": 2");
    let signature = sign(&keys.release, schema_2.as_bytes());

    let refused = check(
        schema_2.as_bytes(),
        &signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );

    assert!(
        matches!(refused, Err(Refused::Schema { found: 2 })),
        "{refused:?}"
    );
}

#[test]
fn unknown_fields_are_ignored() {
    let keys = TestKeys::new();
    let (json, _) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);
    let extended = String::from_utf8(json).expect("JSON").replacen(
        '{',
        "{\"mirror\": [\"https://example.net\"], ",
        1,
    );
    let signature = sign(&keys.release, extended.as_bytes());

    check(
        extended.as_bytes(),
        &signature,
        &keys.keys(),
        &expect(Channel::Stable),
    )
    .expect("an extra field");
}

#[test]
fn invalid_values_are_refused_by_reader_and_writer() {
    type Change = fn(&mut Manifest);
    let cases: [(Change, Invalid); 8] = [
        (|m| m.app = String::new(), Invalid::App),
        (|m| m.app = "Scopewright".to_owned(), Invalid::App),
        (|m| m.commit = "EF34AA0".to_owned(), Invalid::Commit),
        (|m| m.commit = "ef34a".to_owned(), Invalid::Commit),
        (|m| m.targets.clear(), Invalid::NoTargets),
        (
            |m| m.notes_url = Some("https://example.org/a b".to_owned()),
            Invalid::NotesUrl,
        ),
        (
            |m| m.targets.get_mut(TARGET).expect("the target").url = "https://x\n".to_owned(),
            Invalid::Url(TARGET.to_owned()),
        ),
        (
            |m| m.targets.get_mut(TARGET).expect("the target").size = Bytes(0),
            Invalid::EmptyPayload(TARGET.to_owned()),
        ),
    ];
    let good = sample(Channel::Stable, 41, "0.28.0")
        .to_json()
        .expect("a valid manifest");
    for (change, invalid) in cases {
        let mut manifest = sample(Channel::Stable, 41, "0.28.0");
        change(&mut manifest);
        assert_eq!(manifest.to_json(), Err(invalid.clone()));
        // the same value written past the writer's check
        let value = serde_json::to_value(&manifest).expect("a value");
        let mut wire: serde_json::Value = serde_json::from_str(&good).expect("JSON");
        for (key, field) in value.as_object().expect("an object") {
            wire[key] = field.clone();
        }
        let refused = Manifest::parse(wire.to_string().as_bytes());
        assert!(
            matches!(&refused, Err(Refused::Invalid(found)) if *found == invalid),
            "{refused:?}"
        );
    }
}

#[test]
fn malformed_json_is_refused() {
    let digest = format!("\"sha256\": \"{}\"", "ab".repeat(32));
    let bad_digest = sample(Channel::Stable, 41, "0.28.0")
        .to_json()
        .expect("valid")
        .replace(&digest, "\"sha256\": \"ab\"");
    for bytes in [
        &b""[..],
        b"{}",
        b"[1]",
        b"{\"schema\": 1}",
        b"{\"schema\": \"1\"}",
        bad_digest.as_bytes(),
    ] {
        let refused = Manifest::parse(bytes);
        assert!(
            matches!(refused, Err(Refused::Parse(_))),
            "{:?}: {refused:?}",
            String::from_utf8_lossy(bytes)
        );
    }
}

#[test]
fn the_beta_channel_takes_the_newer_of_beta_and_stable() {
    let keys = TestKeys::new();
    let verified = |channel, serial, version| {
        let (json, signature) = signed(&sample(channel, serial, version), &keys.release);
        check(&json, &signature, &keys.keys(), &expect(channel)).expect("a good manifest")
    };
    assert_eq!(Channel::Beta.manifests(), [Channel::Beta, Channel::Stable]);
    assert_eq!(Channel::Stable.manifests(), [Channel::Stable]);

    let ahead = newest([
        verified(Channel::Beta, 41, "0.29.0-beta.1"),
        verified(Channel::Stable, 41, "0.28.0"),
    ]);
    let behind = newest([
        verified(Channel::Beta, 41, "0.29.0-beta.2"),
        verified(Channel::Stable, 42, "0.29.0"),
    ]);
    let tie = newest([
        verified(Channel::Beta, 43, "0.30.0"),
        verified(Channel::Stable, 43, "0.30.0"),
    ]);

    assert_eq!(ahead.map(|v| v.manifest().channel), Some(Channel::Beta));
    assert_eq!(behind.map(|v| v.manifest().channel), Some(Channel::Stable));
    assert_eq!(tie.map(|v| v.manifest().channel), Some(Channel::Stable));
    assert_eq!(newest([]), None);
}

#[test]
fn a_download_is_held_to_its_size_and_digest() {
    let keys = TestKeys::new();
    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);
    let verified =
        check(&json, &signature, &keys.keys(), &expect(Channel::Stable)).expect("a good manifest");
    let size = Bytes(PAYLOAD.len() as u64);

    let mut long = verified.payload_check();
    long.update(PAYLOAD).expect("the payload");
    assert_eq!(long.update(b"x"), Err(PayloadError::TooLong { size }));
    assert_eq!(
        long.update(b""),
        Err(PayloadError::TooLong { size }),
        "a check past its size stays refused"
    );
    assert_eq!(
        long.finish(),
        Err(PayloadError::TooLong { size }),
        "even when the bytes counted match"
    );

    let mut short = verified.payload_check();
    short.update(&PAYLOAD[..3]).expect("a part");
    assert_eq!(
        short.finish(),
        Err(PayloadError::Short {
            read: Bytes(3),
            size
        })
    );

    let mut other = verified.payload_check();
    other
        .update(&vec![b'x'; PAYLOAD.len()])
        .expect("as many bytes");
    assert!(matches!(other.finish(), Err(PayloadError::Digest { .. })));
}

#[test]
fn keys_take_the_pub_file_or_its_line_and_refuse_the_same_key_twice() {
    let keys = TestKeys::new();
    let file = keys.release.pk.to_box().expect("a .pub file").into_string();
    let line = keys.release.pk.to_base64();
    let backup = keys.backup.pk.to_base64();

    let (json, signature) = signed(&sample(Channel::Stable, 41, "0.28.0"), &keys.release);
    let from_file = Keys::new(&file, &backup).expect("the .pub file");
    check(&json, &signature, &from_file, &expect(Channel::Stable))
        .expect("the key read from its file");

    assert!(matches!(Keys::new(&file, &line), Err(KeyError::Same)));
    assert!(matches!(
        Keys::new("not a key", &backup),
        Err(KeyError::Release(_))
    ));
    assert!(matches!(Keys::new(&line, ""), Err(KeyError::Backup(_))));
}

/// The schema 1 format, held: the sample manifest writes exactly the snapshot, and the snapshot reads back.
#[test]
fn schema_1_matches_its_snapshot() {
    let snapshot = include_str!("snapshots/manifest-schema-1.json");
    let manifest = sample(Channel::Stable, 41, "0.28.0");

    assert_eq!(
        manifest.to_json().expect("a valid manifest"),
        snapshot.trim_end()
    );
    assert_eq!(
        Manifest::parse(snapshot.as_bytes()).expect("the snapshot"),
        manifest
    );
}
