//! Throwaway keys made per test run and manifests to sign with them: no real key is anywhere in the tests.

use std::collections::BTreeMap;

use minisign::{KeyAlgorithm, KeyPair};
use ve_release::manifest::{
    Attached, Bytes, Channel, Expect, Keys, Launcher, Manifest, Target, Version,
};

pub const APP: &str = "scopewright";

pub const TARGET: &str = "x86_64-unknown-linux-gnu";

/// The payload the sample manifests describe.
pub const PAYLOAD: &[u8] = b"a release folder, packed";

/// A release key, a backup key, a nightly key and a key the app does not trust.
pub struct TestKeys {
    pub release: KeyPair,
    pub backup: KeyPair,
    pub nightly: KeyPair,
    pub stranger: KeyPair,
}

impl TestKeys {
    pub fn new() -> Self {
        Self {
            release: pair(KeyAlgorithm::Ed25519),
            backup: pair(KeyAlgorithm::Ed25519),
            nightly: pair(KeyAlgorithm::Ed25519),
            stranger: pair(KeyAlgorithm::Ed25519),
        }
    }

    /// The release and backup keys as an app embeds them.
    pub fn keys(&self) -> Keys {
        Keys::new(&self.release.pk.to_base64(), &self.backup.pk.to_base64()).expect("two test keys")
    }

    /// The keys of an app with a nightly channel.
    pub fn with_nightly(&self) -> Keys {
        self.keys()
            .with_nightly(&self.nightly.pk.to_base64())
            .expect("a third test key")
    }
}

pub fn pair(algorithm: KeyAlgorithm) -> KeyPair {
    KeyPair::generate_unencrypted_keypair(algorithm).expect("a throwaway key pair")
}

/// The `.minisig` text of `data` by `key`, as `minisign -S` writes it.
pub fn sign(key: &KeyPair, data: &[u8]) -> Vec<u8> {
    minisign::sign(
        Some(&key.pk),
        &key.sk,
        data,
        Some("timestamp:0\tfile:stable.json"),
        None,
    )
    .expect("a signature")
    .into_string()
    .into_bytes()
}

/// A manifest of the payload [`PAYLOAD`] for [`TARGET`] and one more target.
pub fn sample(channel: Channel, serial: u64, version: &str) -> Manifest {
    let payload = Target {
        url: format!("https://example.org/app-{version}-{TARGET}.tar.gz"),
        size: Bytes(PAYLOAD.len() as u64),
        sha256: sha256(PAYLOAD),
    };
    let windows = Target {
        url: format!("https://example.org/app-{version}-x86_64-pc-windows-msvc.zip"),
        size: Bytes(31_457_280),
        sha256: "ab".repeat(32).parse().expect("a digest"),
    };
    Manifest {
        app: APP.to_owned(),
        channel,
        serial,
        version: Version::parse(version).expect("a version"),
        commit: "ef34aa0".to_owned(),
        published: Some("2026-12-20T10:00:00Z".to_owned()),
        notes_url: Some(format!("https://example.org/notes/{version}")),
        launcher: Some(Launcher { version: 2 }),
        attached: Attached::default(),
        targets: BTreeMap::from([
            (TARGET.to_owned(), payload),
            ("x86_64-pc-windows-msvc".to_owned(), windows),
        ]),
    }
}

/// What an app on `channel` that saw serial 40 before expects, with a 1 MiB download limit, on
/// 27 Dec 2026.
pub fn expect(channel: Channel) -> Expect<'static> {
    Expect {
        app: APP,
        channel,
        serial_seen: Some(40),
        target: TARGET,
        download_max: Bytes(1 << 20),
        now: std::time::UNIX_EPOCH + std::time::Duration::from_secs(20_814 * 86_400),
    }
}

pub fn sha256(data: &[u8]) -> ve_release::manifest::Sha256Digest {
    let mut check_digest = [0u8; 32];
    check_digest.copy_from_slice(&<sha2::Sha256 as sha2::Digest>::digest(data));
    ve_release::manifest::Sha256Digest(check_digest)
}
