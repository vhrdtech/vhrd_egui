//! An installed app in a scratch root, a release server for it, throwaway keys and a way to wait for the
//! updater's view.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, SystemTime};

use flate2::Compression;
use flate2::write::GzEncoder;
use minisign::{KeyAlgorithm, KeyPair};
use ve_release::layout::{Layout, ReleaseId, ReleaseInfo, Source};
use ve_release::manifest::{
    Attached, Bytes, Channel, Keys, Manifest, Sha256Digest, Target, Version,
};
use ve_release::trial;
use ve_release::unpack::Limits;
use ve_release::view::{Releases, View};
use ve_self_update::{Config, Mib, Mode, Secs, SelfManaged, Settings, TARGET};

use crate::server::{Reply, Server};

pub const APP: &str = "scopewright";
pub const PROGRAM: &str = "scopewright-app";
pub const RUNNING: &str = "0.27.0-ab12cd3";
pub const NEW: &str = "0.28.0-ef34aa0";

/// How long a test waits for a change of the view before it fails: far beyond any step, never part of an outcome.
const PATIENCE: Duration = Duration::from_secs(60);

/// The release key, the backup key, the nightly key and a key the app does not trust.
pub struct TestKeys {
    pub release: KeyPair,
    pub backup: KeyPair,
    pub nightly: KeyPair,
    pub stranger: KeyPair,
}

impl TestKeys {
    pub fn new() -> Self {
        let pair = || {
            KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
                .expect("a throwaway key pair")
        };
        Self {
            release: pair(),
            backup: pair(),
            nightly: pair(),
            stranger: pair(),
        }
    }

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

/// The `.minisig` text of `data` by `key`, as `minisign -S` writes it.
pub fn sign(key: &KeyPair, data: &[u8]) -> Vec<u8> {
    minisign::sign(Some(&key.pk), &key.sk, data, Some("timestamp:0"), None)
        .expect("a signature")
        .into_string()
        .into_bytes()
}

pub fn sha256(data: &[u8]) -> Sha256Digest {
    let mut digest = [0u8; 32];
    digest.copy_from_slice(&<sha2::Sha256 as sha2::Digest>::digest(data));
    Sha256Digest(digest)
}

/// A release archive: the program, as a release folder holds it.
pub fn archive(version: &str) -> Vec<u8> {
    let program = format!("#!/bin/sh\necho {version}\n");
    let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let mut header = tar::Header::new_gnu();
    header.set_size(program.len() as u64);
    header.set_mode(0o755);
    header.set_entry_type(tar::EntryType::Regular);
    tar.append_data(&mut header, PROGRAM, program.as_bytes())
        .expect("a tar entry");
    let mut gz = tar.into_inner().expect("a tar");
    gz.flush().expect("flushed");
    gz.finish().expect("a tar.gz")
}

/// The payload's path on the server.
pub fn payload_path(version: &str) -> String {
    format!("/app-{version}-{TARGET}.tar.gz")
}

/// A manifest of release `version` for this target, its payload `payload` at `server`.
pub fn manifest(
    server: &Server,
    channel: Channel,
    serial: u64,
    version: &str,
    payload: &[u8],
) -> Manifest {
    Manifest {
        app: APP.to_owned(),
        channel,
        serial,
        version: Version::parse(version).expect("a version"),
        commit: "ef34aa0".to_owned(),
        published: None,
        notes_url: None,
        launcher: None,
        attached: Attached::default(),
        targets: BTreeMap::from([(
            TARGET.to_owned(),
            Target {
                url: format!("{}{}", server.url(), payload_path(version)),
                size: Bytes(payload.len() as u64),
                sha256: sha256(payload),
            },
        )]),
    }
}

/// An app installed in a scratch root, running release [`RUNNING`], which proved itself; and a release server
/// with its keys.
pub struct Fixture {
    pub root: tempfile::TempDir,
    pub layout: Layout,
    pub server: Server,
    pub keys: TestKeys,
}

impl Fixture {
    pub fn new() -> Self {
        let root = tempfile::tempdir().expect("a scratch root");
        let layout = Layout::new(root.path(), PROGRAM);
        let f = Self {
            root,
            layout,
            server: Server::start(),
            keys: TestKeys::new(),
        };
        let id = f.add_release("0.27.0", "ab12cd3");
        f.layout.switch(&id).expect("installed");
        trial::mark_good(&f.layout, &id).expect("proved itself");
        f
    }

    /// Keeps release `version` of `commit`, as the installer adds it, without switching to it.
    pub fn add_release(&self, version: &str, commit: &str) -> ReleaseId {
        let build = self.root.path().join("build");
        fs::create_dir_all(&build).expect("a build folder");
        fs::write(build.join(PROGRAM), format!("#!/bin/sh\necho {version}\n")).expect("a program");
        let info = ReleaseInfo {
            version: version.to_owned(),
            commit: Some(commit.to_owned()),
            source: Source::Installer,
            installed: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        };
        let id = self.layout.add_dir(&build, &info).expect("a kept release");
        fs::remove_dir_all(&build).expect("the build folder gone");
        id
    }

    /// Publishes `manifest` on its channel, signed by `key`, with `payload` at its URL.
    pub fn publish(&self, manifest: &Manifest, key: &KeyPair, payload: Reply) {
        let json = manifest.to_json().expect("a manifest");
        let path = format!("/{}.json", manifest.channel.name());
        self.server
            .route(&path, Reply::Body(json.clone().into_bytes()));
        self.server.route(
            &format!("{path}.minisig"),
            Reply::Body(sign(key, json.as_bytes())),
        );
        self.server
            .route(&payload_path(&manifest.version.to_string()), payload);
    }

    /// Publishes nightly `count` of 27 Dec 2026, signed by the nightly key; its version.
    pub fn publish_nightly(&self, count: u64) -> String {
        self.publish_nightly_of(20_261_227, count, &self.keys.nightly)
    }

    /// Publishes nightly `count` of `day`, signed by `key`; its version.
    pub fn publish_nightly_of(&self, day: u64, count: u64, key: &KeyPair) -> String {
        let version = format!("0.28.0-nightly.{day}.{count}");
        let payload = archive(&version);
        let serial = day * 10_000 + count;
        let m = manifest(&self.server, Channel::Nightly, serial, &version, &payload);
        self.publish(&m, key, Reply::Body(payload));
        version
    }

    /// The updater's configuration of an app with a nightly channel, `running` running.
    pub fn nightly_config(&self, running: &str) -> Config {
        Config {
            exe: self.layout.program(&id(running)),
            keys: Some(self.keys.with_nightly()),
            ..self.config()
        }
    }

    /// Publishes release 0.28.0 on stable with serial 41, signed by the release key, with its payload.
    pub fn publish_new(&self) -> Vec<u8> {
        let payload = archive("0.28.0");
        let m = manifest(&self.server, Channel::Stable, 41, "0.28.0", &payload);
        self.publish(&m, &self.keys.release, Reply::Body(payload.clone()));
        payload
    }

    /// Publishes release 0.28.0 as [`Self::publish_new`] does; its payload stalls after the first half, whose
    /// length comes back with the payload.
    pub fn publish_stalling(&self) -> (Vec<u8>, usize) {
        let payload = self.publish_new();
        let half = payload.len() / 2;
        self.serve(Reply::Stalls {
            body: payload.clone(),
            until: half,
        });
        (payload, half)
    }

    /// Answers requests for the payload of 0.28.0 with `reply` from now on.
    pub fn serve(&self, reply: Reply) {
        self.server.route(&payload_path("0.28.0"), reply);
    }

    /// The range each request for the payload of 0.28.0 asked for.
    pub fn asked(&self) -> Vec<Option<String>> {
        self.server.ranges(&payload_path("0.28.0"))
    }

    /// Ends every stalled connection and waits until no download of a dropped updater runs.
    pub fn end_downloads(&self) {
        self.server.release();
        let lock = fs::File::options()
            .write(true)
            .open(self.root.path().join("downloads/.lock"))
            .expect("the downloads' lock");
        lock.lock().expect("no download runs");
    }

    pub fn running_exe(&self) -> PathBuf {
        self.layout.program(&id(RUNNING))
    }

    pub fn config(&self) -> Config {
        self.config_at(&self.server.url())
    }

    pub fn config_at(&self, manifests_url: &str) -> Config {
        Config {
            app: APP.to_owned(),
            program: PROGRAM.to_owned(),
            exe: self.running_exe(),
            manifests_url: manifests_url.to_owned(),
            keys: Some(self.keys.keys()),
            attached: None,
            target: TARGET.to_owned(),
            launcher: None,
            launcher_file: None,
            unpack: Limits::default(),
            packaged: None,
            #[cfg(target_os = "linux")]
            place: None,
        }
    }

    /// Everything that decides what runs: `state.toml` and the kept release folders.
    pub fn snapshot(&self) -> (Vec<u8>, Vec<ReleaseId>) {
        let state = fs::read(self.layout.state_path()).expect("state.toml");
        let kept = self
            .layout
            .releases()
            .expect("releases")
            .into_iter()
            .map(|k| k.id)
            .collect();
        (state, kept)
    }

    /// What the downloads folder holds besides its lock.
    pub fn leftovers(&self) -> Vec<PathBuf> {
        let Ok(dir) = fs::read_dir(self.root.path().join("downloads")) else {
            return Vec::new();
        };
        dir.flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n != ".lock"))
            .collect()
    }
}

pub fn id(id: &str) -> ReleaseId {
    ReleaseId::new(id).expect("a release id")
}

/// Settings for a test: the given mode, no check of its own unless `at_start`, short timeouts, a 1 MiB limit, no try
/// after a broken download.
pub fn settings(mode: Mode, at_start: bool) -> Settings {
    Settings {
        mode,
        start_delay: Secs(if at_start { 0 } else { 24 * 3600 }),
        connect_timeout: Secs(5),
        manifest_timeout: Secs(5),
        stall_timeout: Secs(5),
        download_max: Mib(NonZeroU32::new(1).expect("not zero")),
        retries_max: 0,
        retry_wait: Secs(0),
        ..Settings::default()
    }
}

/// An updater and a way to wait for its view.
pub struct Watched {
    pub releases: SelfManaged,
    changed: Receiver<()>,
}

impl Watched {
    pub fn start(config: Config, settings: Settings) -> Self {
        let (tx, changed) = sync_channel(1);
        let releases = SelfManaged::start(config, settings, move || {
            // a full channel already holds a wake-up
            tx.try_send(()).ok();
        });
        Self { releases, changed }
    }

    /// The first view that meets `done`.
    pub fn until(&self, what: &str, done: impl Fn(&View) -> bool) -> Arc<View> {
        loop {
            let view = self.releases.view();
            if done(&view) {
                return view;
            }
            self.changed
                .recv_timeout(PATIENCE)
                .unwrap_or_else(|_| panic!("waited in vain for {what}; the view: {view:#?}"));
        }
    }
}
