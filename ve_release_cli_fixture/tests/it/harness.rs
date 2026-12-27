//! A scratch bench: throwaway encrypted keys, a fake release host, drafts as the release workflow leaves them.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use minisign::{KeyAlgorithm, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
pub use ve_release::manifest::Channel;
use ve_release::manifest::{Bytes, Expect, Keys, Verified, check};

/// Set (to anything) where stock minisign must run: a missing minisign fails the signature tests then.
pub const MINISIGN_REQUIRED: &str = "MINISIGN_REQUIRED";

pub const PASSPHRASE: &str = "correct horse battery staple";
pub const STRANGER_PASSPHRASE: &str = "a stranger's passphrase";
pub const DATABASE_PASSWORD: &str = "the database's password";
/// The stand-in database's entry and its attachment, the release key.
pub const ENTRY: &str = "App signing key";
pub const ATTACHMENT: &str = "app.key";
/// A variable no run has.
pub const UNSET_VARIABLE: &str = "VE_RELEASE_TEST_NO_KDBX";
pub const APP: &str = "app";
pub const REPO: &str = "owner/app";
pub const TARGET: &str = "x86_64-unknown-linux-gnu";

/// A scratch root with the trusted keys, the owner's secret keys and the release host.
pub struct Bench {
    pub root: TempDir,
    /// The base64 lines of every secret key file, which must never show up anywhere else.
    secret_lines: Vec<String>,
    /// Variables every run gets besides the bench's own.
    pub env: Vec<(&'static str, PathBuf)>,
}

/// One signing run's result.
pub struct Run {
    pub ok: bool,
    pub stderr: String,
    pub stdout: String,
}

impl Bench {
    pub fn new() -> Self {
        let root = tempfile::tempdir().expect("a scratch root");
        for dir in [
            "keys",
            "owner",
            "host/releases",
            "build",
            "tmp",
            "cache",
            "gh-config",
        ] {
            fs::create_dir_all(root.path().join(dir)).expect("a scratch folder");
        }
        let mut bench = Self {
            root,
            secret_lines: Vec::new(),
            env: Vec::new(),
        };
        bench.key("release", PASSPHRASE, true);
        bench.key("backup", PASSPHRASE, true);
        bench.key("stranger", STRANGER_PASSPHRASE, false);
        bench
    }

    /// Makes an encrypted key pair as `minisign -G` does; a trusted one's public key goes to the keys folder.
    fn key(&mut self, name: &str, passphrase: &str, trusted: bool) {
        let pair =
            KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(passphrase.to_owned()))
                .expect("a key pair");
        let secret = pair
            .sk
            .to_box(None)
            .expect("a secret key box")
            .into_string();
        self.secret_lines
            .push(secret.lines().last().expect("a key line").to_owned());
        fs::write(self.secret_key(name), secret).expect("a secret key file");
        let public = pair.pk.to_box().expect("a public key box").into_string();
        let dir = if trusted { "keys" } else { "owner" };
        fs::write(self.path(dir).join(format!("{name}.pub")), public).expect("a public key file");
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.path().join(rel)
    }

    pub fn secret_key(&self, name: &str) -> PathBuf {
        self.path("owner").join(format!("{name}.key"))
    }

    pub fn release_dir(&self, tag: &str) -> PathBuf {
        self.path("host/releases").join(tag)
    }

    pub fn asset(&self, tag: &str, name: &str) -> PathBuf {
        self.release_dir(tag).join("assets").join(name)
    }

    /// The folder of the kept downloads of `tag`.
    pub fn kept(&self, tag: &str) -> PathBuf {
        self.path("cache/ve-release").join(REPO).join(tag)
    }

    /// The names in the folder of the kept downloads of `tag`, but the run's own `.lock`.
    pub fn kept_names(&self, tag: &str) -> Vec<String> {
        let mut names = names(&self.kept(tag));
        names.retain(|n| n != ".lock");
        names
    }

    /// Tells the fake `gh` about downloads and digests: see its README.
    pub fn host_says(&self, file: &str, text: &str) {
        fs::write(self.path("host").join(file), text).expect("a file for the fake gh");
    }

    pub fn package_name(version: &str) -> String {
        format!("{APP}-{version}-{TARGET}.tar.gz")
    }

    /// A draft of `version` as the release workflow leaves it: the package, its `.sha256`, the unsigned manifest
    /// written by `ve-release manifest`.
    pub fn draft(&self, version: &str, serial: u64) {
        let tag = format!("v{version}");
        let channel = if version.contains("-beta.") {
            "beta"
        } else {
            "stable"
        };
        let assets = self.release_dir(&tag).join("assets");
        fs::create_dir_all(&assets).expect("an assets folder");
        let package = Self::package_name(version);
        fs::write(
            assets.join(&package),
            format!("the {APP} {version} package"),
        )
        .expect("a package");
        self.write_checksum(&tag, &package);
        let out = Command::new(env!("CARGO_BIN_EXE_sign-under-test"))
            .args([
                "manifest",
                "--app",
                APP,
                "--channel",
                channel,
                "--version",
                version,
            ])
            .args(["--commit", "ef34aa0", "--serial", &serial.to_string()])
            .arg("--base-url")
            .arg(format!("https://github.com/{REPO}/releases/download/{tag}"))
            .arg("--out")
            .arg(assets.join(format!("{channel}.json")))
            .arg(format!("{TARGET}={}", assets.join(&package).display()))
            .output()
            .expect("ve-release manifest runs");
        assert!(
            out.status.success(),
            "manifest: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let state = json!({ "isDraft": true, "isPrerelease": channel == "beta", "latest": null });
        fs::write(
            self.release_dir(&tag).join("release.json"),
            state.to_string(),
        )
        .expect("a release state");
    }

    /// The SHA-256 of the asset `name` of `tag`, in hex.
    pub fn sha256(&self, tag: &str, name: &str) -> String {
        let bytes = fs::read(self.asset(tag, name)).expect("the asset");
        Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Writes `NAME.sha256` for the asset `name` of `tag`, as `sha256sum` does.
    pub fn write_checksum(&self, tag: &str, name: &str) {
        let hex = self.sha256(tag, name);
        fs::write(
            self.asset(tag, &format!("{name}.sha256")),
            format!("{hex}  {name}\n"),
        )
        .expect("a checksum");
    }

    /// The arguments every signing run of `version` has: all but the key's and how it ends.
    pub fn sign_args(&self, version: &str) -> Vec<String> {
        let keys = self.path("keys").display().to_string();
        let gh = env!("CARGO_BIN_EXE_fake-gh");
        [
            "sign",
            "--app",
            APP,
            "--repo",
            REPO,
            "--version",
            version,
            "--keys",
            &keys,
            "--gh",
            gh,
        ]
        .map(str::to_owned)
        .to_vec()
    }

    /// Runs `ve-release sign` as a script does, for `version` with the owner key `key`, the passphrase piped on
    /// stdin. It publishes without a question unless `extra` holds `--dry-run`.
    pub fn sign(&self, version: &str, key: &str, passphrase: &str, extra: &[&str]) -> Run {
        let key = self.secret_key(key).display().to_string();
        let mut args = vec!["--secret-key", &key, "--passphrase-stdin"];
        if !extra.contains(&"--dry-run") {
            args.push("--yes");
        }
        args.extend(extra);
        self.sign_piped(version, format!("{passphrase}\n").as_bytes(), &args)
    }

    /// Runs `ve-release sign` for `version` without a terminal, with `input` piped on stdin and `extra` arguments.
    pub fn sign_piped(&self, version: &str, input: &[u8], extra: &[&str]) -> Run {
        let mut args = self.sign_args(version);
        args.extend(extra.iter().map(|&arg| arg.to_owned()));
        self.piped(&args, input)
    }

    /// Runs `ve-release` with `args` without a terminal, with `input` piped on stdin.
    pub fn piped(&self, args: &[String], input: &[u8]) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sign-under-test"));
        command
            .args(args)
            .env("FAKE_GH_DIR", self.path("host"))
            .env("TMPDIR", self.path("tmp"))
            .env("XDG_CACHE_HOME", self.path("cache"))
            .env_remove(UNSET_VARIABLE)
            .envs(self.env.iter().map(|(name, path)| (name, path)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("ve-release sign starts");
        let mut stdin = child.stdin.take().expect("its stdin");
        // a run refused before it reads its stdin closes its end first
        if let Err(e) = stdin.write_all(input) {
            assert_eq!(e.kind(), ErrorKind::BrokenPipe, "stdin is written: {e}");
        }
        drop(stdin);
        let out: Output = child.wait_with_output().expect("ve-release sign ends");
        let run = Run {
            ok: out.status.success(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        };
        self.assert_no_secret(&format!("{}{}", run.stdout, run.stderr), "its output");
        run
    }

    /// A stand-in KeePassXC database with the release key attached to [`ENTRY`] as [`ATTACHMENT`].
    pub fn database(&self) -> PathBuf {
        let key = fs::read_to_string(self.secret_key("release")).expect("the key file");
        let path = self.path("owner").join("keys.kdbx");
        let text = format!("{DATABASE_PASSWORD}\n{ENTRY}\n{ATTACHMENT}\n{key}");
        fs::write(&path, text).expect("a database");
        path
    }

    /// Asserts neither the passphrases nor a secret key shows up in `text`.
    pub fn assert_no_secret(&self, text: &str, what: &str) {
        for secret in [PASSPHRASE, STRANGER_PASSPHRASE, DATABASE_PASSWORD] {
            assert!(!text.contains(secret), "a password in {what}");
        }
        for line in &self.secret_lines {
            assert!(!text.contains(line.as_str()), "a secret key in {what}");
        }
    }

    /// Asserts no secret is in the host's files, the gh calls, the kept downloads or the scratch work folder.
    pub fn assert_no_secret_left(&self) {
        let mut files = vec![self.path("host"), self.path("cache")];
        while let Some(path) = files.pop() {
            if path.is_dir() {
                files.extend(
                    fs::read_dir(&path)
                        .expect("a folder")
                        .map(|e| e.expect("an entry").path()),
                );
            } else {
                let text = String::from_utf8_lossy(&fs::read(&path).expect("a file")).into_owned();
                self.assert_no_secret(&text, &path.display().to_string());
            }
        }
        let left = fs::read_dir(self.path("tmp"))
            .expect("the scratch tmp")
            .count();
        assert_eq!(left, 0, "the work folder is removed");
    }

    pub fn state(&self, tag: &str) -> Value {
        let text = fs::read_to_string(self.release_dir(tag).join("release.json"))
            .expect("a release state");
        serde_json::from_str(&text).expect("a release state")
    }

    pub fn calls(&self) -> String {
        fs::read_to_string(self.path("host/calls.log")).unwrap_or_default()
    }

    pub fn assets(&self, tag: &str) -> Vec<String> {
        names(&self.release_dir(tag).join("assets"))
    }

    /// The app's own check of `CHANNEL.json` and its signature on the release `tag`.
    pub fn check(&self, tag: &str, channel: Channel, serial_seen: Option<u64>) -> Verified {
        let name = format!("{}.json", channel.name());
        let manifest = fs::read(self.asset(tag, &name)).expect("the manifest");
        let signature =
            fs::read(self.asset(tag, &format!("{name}.minisig"))).expect("its signature");
        let read =
            |name: &str| fs::read_to_string(self.path("keys").join(name)).expect("a public key");
        let keys = Keys::new(&read("release.pub"), &read("backup.pub")).expect("the trusted keys");
        let expect = Expect {
            app: APP,
            channel,
            serial_seen,
            target: TARGET,
            download_max: Bytes(1 << 20),
            now: std::time::SystemTime::now(),
        };
        check(&manifest, &signature, &keys, &expect).expect("the app accepts the signed manifest")
    }

    /// Stock `minisign -Vm` on `CHANNEL.json` of `tag`, where minisign is on PATH. With [`MINISIGN_REQUIRED`] set,
    /// as CI sets it, a missing minisign fails the test.
    pub fn minisign_verifies(&self, tag: &str, channel: Channel) {
        let name = format!("{}.json", channel.name());
        let out = Command::new("minisign")
            .arg("-Vm")
            .arg(self.asset(tag, &name))
            .arg("-x")
            .arg(self.asset(tag, &format!("{name}.minisig")))
            .arg("-p")
            .arg(self.path("keys/release.pub"))
            .output();
        match out {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                assert!(
                    std::env::var_os(MINISIGN_REQUIRED).is_none(),
                    "{MINISIGN_REQUIRED} is set but minisign is not on PATH"
                );
                println!("skipped: minisign missing, stock minisign -Vm not run");
            }
            Err(e) => panic!("minisign does not start: {e}"),
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                assert!(
                    out.status.success(),
                    "minisign -Vm refuses: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
                assert!(
                    stdout.contains(&format!("file:{name}")),
                    "trusted comment: {stdout}"
                );
            }
        }
    }
}

/// The names in `dir`, sorted; none where it is missing.
fn names(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).into_iter().flatten();
    let mut names: Vec<String> = entries
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// Whether the gh calls include one starting with `words`.
pub fn called(calls: &str, words: &str) -> bool {
    calls.lines().any(|l| l.starts_with(words))
}

pub fn file(path: &Path) -> Vec<u8> {
    fs::read(path).expect("a file")
}
