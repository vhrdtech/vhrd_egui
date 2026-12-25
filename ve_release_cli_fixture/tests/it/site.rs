//! A scratch site: the real sshd, rrsync and rsync on a folder, with throwaway keys. ssh starts the sshd itself and
//! talks to it through a pipe, so nothing listens anywhere and no port is taken.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::harness::{APP, Bench, PASSPHRASE, REPO, Run};

/// Set (to anything) where the site tests must run: a missing program fails them then.
const SITE_REQUIRED: &str = "SITE_REQUIRED";

/// The variable that names the upload key.
pub const KEY_VARIABLE: &str = "VE_RELEASE_TEST_WEB_KEY";

pub const HOST: &str = "site.test";

/// The command a run names for later.
pub const LATER: &str = "just web-publish 0.28.0";

/// How long a test waits for the server's side. It only turns a hang into a failure; it decides no outcome.
const WAIT_MAX: Duration = Duration::from_secs(60);

/// The app's file: random bytes, so no compression makes it small, and larger than what the pipes on the way hold.
pub const BIG: usize = 8_000_000;

/// How many bytes pass the line before it breaks, in the middle of [`BIG`].
pub const CUT: usize = 6_000_000;

/// The line breaks once this much of the app's file is on the server's disk: buffers on the way hold the rest.
pub const ON_DISK_KIB: usize = 3_000;

/// A bench with a site beside its release host.
pub struct Site {
    pub bench: Bench,
}

/// An ssh agent of the test's own, ended when dropped.
pub struct Agent {
    child: Child,
    pub socket: PathBuf,
}

impl Agent {
    pub fn start(socket: &Path) -> Self {
        let child = Command::new("ssh-agent")
            .args(["-D", "-a"])
            .arg(socket)
            .stdout(Stdio::null())
            .spawn()
            .expect("ssh-agent starts");
        let agent = Self {
            child,
            socket: socket.to_owned(),
        };
        let since = Instant::now();
        while !agent.socket.exists() {
            assert!(since.elapsed() < WAIT_MAX, "the agent makes no socket");
            std::thread::sleep(Duration::from_millis(5));
        }
        agent
    }

    /// Whether it answers and holds no key.
    pub fn is_empty(&self) -> bool {
        let listed = Command::new("ssh-add")
            .arg("-l")
            .env("SSH_AUTH_SOCK", &self.socket)
            .env("LC_ALL", "C")
            .output()
            .expect("ssh-add runs");
        String::from_utf8_lossy(&listed.stdout).contains("The agent has no identities")
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

/// A file of a web build.
pub struct File {
    pub path: String,
    pub bytes: Vec<u8>,
    /// Its compressed twins are in the build too.
    pub twins: bool,
}

/// A web build as the release workflow packs it, to change before it is packed.
pub struct Build {
    pub version: String,
    pub libraries: Value,
    pub files: Vec<File>,
}

impl Site {
    /// `None` where a program is missing: the test is skipped, unless [`SITE_REQUIRED`] is set.
    pub fn new() -> Option<Self> {
        let sshd = program("sshd")?;
        let rrsync = program("rrsync")?;
        for name in ["ssh", "ssh-keygen", "ssh-agent", "ssh-add", "rsync"] {
            program(name)?;
        }
        let mut bench = Bench::new();
        let at = |rel: &str| bench.path(rel).display().to_string();
        fs::create_dir_all(bench.path("site")).expect("the site's folder");
        fs::create_dir_all(bench.path("ssh")).expect("a folder for ssh");
        for key in ["ssh/host", "ssh/upload"] {
            let made = Command::new("ssh-keygen")
                .args(["-q", "-t", "ed25519", "-N", "", "-f", &at(key)])
                .status()
                .expect("ssh-keygen runs");
            assert!(made.success(), "a throwaway key is made");
        }
        let host_key = fs::read_to_string(bench.path("ssh/host.pub")).expect("the host's key");
        write(&bench, "ssh/known", &format!("{HOST} {host_key}"));
        // the upload user's rules, as the web server has them
        write(
            &bench,
            "ssh/sshd.conf",
            &format!(
                "HostKey {}\nAuthorizedKeysFile {}\nStrictModes no\nUsePAM no\nPidFile none\n\
                 AuthenticationMethods publickey\nPasswordAuthentication no\nKbdInteractiveAuthentication no\n\
                 AllowTcpForwarding no\nAllowStreamLocalForwarding no\nAllowAgentForwarding no\nX11Forwarding no\n\
                 PermitTTY no\nPermitTunnel no\nPermitUserRC no\n\
                 ForceCommand {} -wo -no-del -munge {}\n",
                at("ssh/host"),
                at("ssh/upload.pub"),
                rrsync.display(),
                at("site"),
            ),
        );
        // `ssh/cut` holds how many bytes reach the server before the line breaks; `ssh/sent` is what was sent
        script(
            &bench,
            "ssh/line",
            &format!(
                "if [ -f '{cut}' ]; then '{pass}' \"$(cat '{cut}')\"; \
                 until find '{site}' -name '.app.wasm.*' -size +{ON_DISK_KIB}k | grep -q .; do sleep 0.02; done; \
                 else tee '{sent}'; fi \
                 | '{sshd}' -i -E '{log}' -f '{conf}'",
                pass = env!("CARGO_BIN_EXE_pass-bytes"),
                cut = at("ssh/cut"),
                site = at("site"),
                sent = at("ssh/sent"),
                sshd = sshd.display(),
                log = at("ssh/sshd.log"),
                conf = at("ssh/sshd.conf"),
            ),
        );
        let config = format!(
            "Host {HOST}\n  ProxyCommand '{}'\n  UserKnownHostsFile {}\n  GlobalKnownHostsFile none\n",
            at("ssh/line"),
            at("ssh/known"),
        );
        write(&bench, "ssh/config", &config);
        // never the config of the person who runs the tests
        script(
            &bench,
            "ssh/ssh",
            &format!("exec ssh -F '{}' \"$@\"", at("ssh/config")),
        );
        let key = bench.path("ssh/upload");
        bench.env.push((KEY_VARIABLE, key));
        Some(Self { bench })
    }

    /// The options that name the site, for `sign` and `web-publish`.
    fn options(&self) -> Vec<String> {
        let user = Command::new("id").arg("-un").output().expect("id runs");
        let user = String::from_utf8(user.stdout).expect("a user name");
        let ssh = self.bench.path("ssh/ssh").display().to_string();
        [
            "--web-host",
            HOST,
            "--web-user",
            user.trim(),
            "--web-entry",
            "index.html",
            "--web-entry",
            "ui/box-{api}/app.js=box_api",
            "--web-entry",
            "ui/lamp-{api}/app.js",
            "--web-key-env",
            KEY_VARIABLE,
            "--web-later",
            LATER,
            "--web-ssh",
            &ssh,
        ]
        .map(str::to_owned)
        .to_vec()
    }

    /// Signs and publishes `version` with the site's options.
    pub fn sign(&self, version: &str, extra: &[&str]) -> Run {
        let options = self.options();
        let mut args: Vec<&str> = options.iter().map(String::as_str).collect();
        args.extend(extra);
        self.bench.sign(version, "release", PASSPHRASE, &args)
    }

    /// Gives the upload key a passphrase.
    pub fn lock_key(&self, passphrase: &str) {
        let key = self.bench.path("ssh/upload");
        let changed = Command::new("ssh-keygen")
            .args(["-q", "-p", "-P", "", "-N", passphrase, "-f"])
            .arg(key)
            .stdout(Stdio::null())
            .status()
            .expect("ssh-keygen runs");
        assert!(changed.success(), "the key has a passphrase");
    }

    /// The arguments of `ve-release web-publish` for `version`.
    pub fn publish_args(&self, version: &str) -> Vec<String> {
        let keys = self.bench.path("keys").display().to_string();
        let gh = env!("CARGO_BIN_EXE_fake-gh");
        let mut args = [
            "web-publish",
            "--app",
            APP,
            "--repo",
            REPO,
            "--version",
            version,
            "--keys",
            &keys,
        ]
        .map(str::to_owned)
        .to_vec();
        args.extend(["--gh".to_owned(), gh.to_owned()]);
        args.extend(self.options());
        args
    }

    /// Runs `ve-release web-publish` for `version`; without `--dry-run` in `extra` it does not ask.
    pub fn web_publish(&self, version: &str, extra: &[&str]) -> Run {
        let mut args = self.publish_args(version);
        args.extend(extra.iter().map(|&arg| arg.to_owned()));
        if !extra.contains(&"--dry-run") {
            args.push("--yes".to_owned());
        }
        self.bench.piped(&args, b"")
    }

    /// A draft of `version` with the web build `build`.
    pub fn draft(&self, version: &str, serial: u64, build: &Build) {
        self.bench.draft(version, serial);
        self.add_web(version, &build.pack());
    }

    /// Puts `archive` on the release of `version` as its web build, with its checksum.
    pub fn add_web(&self, version: &str, archive: &[u8]) {
        let tag = format!("v{version}");
        let name = web_name(version);
        fs::write(self.bench.asset(&tag, &name), archive).expect("a web build");
        self.bench.write_checksum(&tag, &name);
    }

    /// Breaks the line of the next runs once `bytes` have reached the server; `None` mends it.
    pub fn cut_after(&self, bytes: Option<usize>) {
        let cut = self.bench.path("ssh/cut");
        match bytes {
            Some(bytes) => fs::write(cut, bytes.to_string()).expect("the line's limit"),
            None => fs::remove_file(cut).expect("the line had a limit"),
        }
    }

    /// The bytes the last run sent to the server.
    pub fn sent(&self) -> usize {
        fs::read(self.bench.path("ssh/sent"))
            .expect("what was sent")
            .len()
    }

    /// The file at `path` on the site.
    pub fn served(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(self.bench.path("site").join(path)).ok()
    }

    /// Every file on the site, but what rsync keeps for itself.
    pub fn files(&self) -> Vec<String> {
        let mut files = below(&self.bench.path("site"));
        files.retain(|path| !path.contains(".~tmp~"));
        files
    }

    /// Waits until the server has put away the part of `app.wasm` that arrived before the line broke; its size.
    pub fn partial(&self) -> usize {
        let since = Instant::now();
        loop {
            let site = self.bench.path("site");
            let files = below(&site);
            // while the server still writes, the part has a name of its own beside the file
            if let Some(path) = files.iter().find(|path| path.ends_with(".~tmp~/app.wasm")) {
                return fs::read(site.join(path)).expect("the part").len();
            }
            assert!(since.elapsed() < WAIT_MAX, "no part is kept: {files:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Build {
    /// A build of `version` with its twins, a start page and three API paths; it holds `box_api` 0.13.2, so
    /// `ui/box-0.14/` is one it cannot serve.
    pub fn new(version: &str) -> Self {
        let own = |name: &str, bytes: Vec<u8>, twins| File {
            path: format!("app/{version}/{name}"),
            bytes,
            twins,
        };
        let entry = |path: &str| File {
            path: path.to_owned(),
            bytes: format!("{path} loads {version}\n").into_bytes(),
            twins: false,
        };
        Self {
            version: version.to_owned(),
            libraries: json!({ "box_api": "0.13.2" }),
            files: vec![
                own("app.js", format!("app {version}").into_bytes(), true),
                own("app.wasm", noise(version), false),
                entry("index.html"),
                entry("ui/box-0.13/app.js"),
                entry("ui/box-0.14/app.js"),
                entry("ui/lamp-0.2/app.js"),
            ],
        }
    }

    pub fn manifest(&self) -> Value {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|file| {
                let mut entry = content(&file.bytes);
                entry["path"] = json!(file.path);
                if file.twins {
                    entry["gzip"] = content(&twin(file, "gz"));
                    entry["brotli"] = content(&twin(file, "br"));
                }
                entry
            })
            .collect();
        json!({ "version": self.version, "apis": [], "libraries": self.libraries, "files": files })
    }

    pub fn pack(&self) -> Vec<u8> {
        self.pack_with(&self.manifest(), &[])
    }

    /// The archive with `manifest` in place of its own, and `more` files the manifest does not know.
    pub fn pack_with(&self, manifest: &Value, more: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(gzip());
        add(&mut tar, "manifest.json", manifest.to_string().as_bytes());
        for file in &self.files {
            add(&mut tar, &file.path, &file.bytes);
            if file.twins {
                for ending in ["gz", "br"] {
                    add(
                        &mut tar,
                        &format!("{}.{ending}", file.path),
                        &twin(file, ending),
                    );
                }
            }
        }
        for (path, bytes) in more {
            add(&mut tar, path, bytes);
        }
        finish(tar)
    }

    /// The archive with a symbolic link to `target` at `path`.
    pub fn pack_with_link(&self, path: &str, target: &str) -> Vec<u8> {
        let mut tar = tar::Builder::new(gzip());
        add(
            &mut tar,
            "manifest.json",
            self.manifest().to_string().as_bytes(),
        );
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        tar.append_link(&mut header, path, target).expect("a link");
        finish(tar)
    }
}

pub fn web_name(version: &str) -> String {
    format!("{APP}-{version}-web.tar.gz")
}

type Gzip = flate2::write::GzEncoder<Vec<u8>>;

fn gzip() -> Gzip {
    Gzip::new(Vec::new(), flate2::Compression::fast())
}

fn finish(tar: tar::Builder<Gzip>) -> Vec<u8> {
    let gzip = tar.into_inner().expect("the archive ends");
    gzip.finish().expect("the archive is compressed")
}

fn add(tar: &mut tar::Builder<Gzip>, path: &str, bytes: &[u8]) {
    let mut header = tar::Header::new_gnu();
    header.set_size(u64::try_from(bytes.len()).expect("a size"));
    header.set_mode(0o600);
    tar.append_data(&mut header, path, bytes).expect("an entry");
}

/// What stands for the compressed twin of `file`: the site never unpacks one.
fn twin(file: &File, ending: &str) -> Vec<u8> {
    format!("{ending} of {}", file.path).into_bytes()
}

fn content(bytes: &[u8]) -> Value {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    json!({ "bytes": bytes.len(), "sha256": hex })
}

/// [`BIG`] bytes that look random and are the same in every run, other ones for each `seed`.
pub fn noise(seed: &str) -> Vec<u8> {
    (0_u32..)
        .flat_map(|n| Sha256::digest(format!("{seed} {n}")))
        .take(BIG)
        .collect()
}

fn write(bench: &Bench, rel: &str, text: &str) {
    fs::write(bench.path(rel), text).expect("a file for ssh");
}

fn script(bench: &Bench, rel: &str, line: &str) {
    write(bench, rel, &format!("#!/bin/sh\n{line}\n"));
    fs::set_permissions(bench.path(rel), fs::Permissions::from_mode(0o755)).expect("a script");
}

/// The program `name` on PATH, or where a system keeps its servers.
fn program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    folders.push("/usr/sbin".into());
    let found = folders
        .iter()
        .map(|dir| dir.join(name))
        .find(|p| p.is_file());
    if found.is_none() {
        assert!(
            std::env::var_os(SITE_REQUIRED).is_none(),
            "{SITE_REQUIRED} is set but {name} is missing"
        );
        println!("skipped: {name} missing, no upload to a site is run");
    }
    found
}

/// The paths of all files below `dir`, sorted.
fn below(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_owned()];
    while let Some(folder) = folders.pop() {
        // the server may be moving things while this looks
        for found in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = found.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let path = path.strip_prefix(dir).expect("a path below");
                files.push(path.display().to_string());
            }
        }
    }
    files.sort();
    files
}
