//! The fake `gh` against the real one: every flag `ve-release sign` passes is one the real `gh` knows.

use std::process::Command;

/// Each `gh` subcommand `ve-release sign` runs and the flags it passes (`-R` with every one).
const CALLS: &[(&[&str], &[&str])] = &[
    (&["release", "list"], &["--limit", "--json"]),
    (&["release", "view"], &["--json"]),
    (
        &["release", "download"],
        &["--pattern", "--dir", "--clobber"],
    ),
    (&["release", "upload"], &["--clobber"]),
    (&["release", "edit"], &["--draft", "--latest"]),
    (&["release", "create"], &["--latest", "--title", "--notes"]),
    (
        &["run", "list"],
        &["--workflow", "--branch", "--limit", "--json"],
    ),
    (&["run", "watch"], &["--exit-status", "--interval"]),
    (
        &["attestation", "verify"],
        &[
            "--signer-workflow",
            "--source-ref",
            "--source-digest",
            "--deny-self-hosted-runners",
        ],
    ),
];

#[test]
fn every_flag_passed_to_gh_is_one_the_real_gh_knows() {
    let config = tempfile::tempdir().expect("a scratch gh config");
    for (words, flags) in CALLS {
        let out = Command::new("gh")
            .args(*words)
            .arg("--help")
            .env("GH_CONFIG_DIR", config.path())
            .env("GH_PROMPT_DISABLED", "1")
            .output();
        let out = match out {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("skipped: gh missing, the fake gh is not held to the real one");
                return;
            }
            Err(e) => panic!("gh does not start: {e}"),
            Ok(out) => out,
        };
        let help = String::from_utf8_lossy(&out.stdout);
        for flag in flags.iter().chain(&["--repo"]) {
            assert!(
                help.contains(flag),
                "gh {} has no {flag}:\n{help}",
                words.join(" ")
            );
        }
    }
}

#[cfg(unix)]
mod downloads {
    //! The real `gh` on a stand-in for GitHub: plain HTTP for the host `github.localhost`, over the Unix socket its
    //! config names. Nothing leaves the PC and no login is used.

    use std::fs;
    use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use tempfile::TempDir;

    /// The asset, larger than any buffer on its way to the disk.
    const SIZE: usize = 200_000;
    const HALF: usize = SIZE / 2;
    /// Turns a hang into a failure; it decides no outcome.
    const WAIT_MAX: Duration = Duration::from_secs(60);

    /// What the host does after the first half of the asset.
    enum Then {
        SendTheRest,
        Cut,
    }

    struct Host {
        root: TempDir,
        then: Sender<Then>,
    }

    impl Host {
        fn start() -> Self {
            let root = tempfile::tempdir().expect("a scratch folder");
            let socket = root.path().join("s");
            let config = format!("http_unix_socket: {}\n", socket.display());
            fs::write(root.path().join("config.yml"), config).expect("a gh config");
            let listener = UnixListener::bind(&socket).expect("a socket");
            let (then, orders) = channel();
            let orders = Arc::new(Mutex::new(orders));
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let orders = Arc::clone(&orders);
                    // gh drops a connection whose answer it no longer needs
                    thread::spawn(move || answer(stream, &orders).ok());
                }
            });
            Self { root, then }
        }

        /// The real `gh` on this host, or `None` with a line where there is none.
        fn gh(&self, args: &[&str]) -> Option<Command> {
            let found = Command::new("gh").arg("--version").output();
            if matches!(&found, Err(e) if e.kind() == ErrorKind::NotFound) {
                println!(
                    "skipped: gh missing, the fake gh's downloads are not held to the real one"
                );
                return None;
            }
            let mut gh = Command::new("gh");
            gh.args(args)
                .args(["-R", "owner/app"])
                .env("GH_CONFIG_DIR", self.root.path())
                .env("GH_HOST", "github.localhost")
                .env("GH_TOKEN", "none")
                .env("GH_ENTERPRISE_TOKEN", "none")
                .env("GH_PROMPT_DISABLED", "1")
                .env("GH_NO_UPDATE_NOTIFIER", "1")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            Some(gh)
        }
    }

    fn answer(mut stream: UnixStream, orders: &Mutex<Receiver<Then>>) -> std::io::Result<()> {
        let mut request = BufReader::new(stream.try_clone()?);
        let mut first = String::new();
        request.read_line(&mut first)?;
        let mut body_len = 0;
        loop {
            let mut line = String::new();
            request.read_line(&mut line)?;
            let line = line.trim().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(len) = line.strip_prefix("content-length:") {
                body_len = len.trim().parse().expect("a length");
            }
        }
        request.take(body_len).read_to_end(&mut Vec::new())?;
        let release = json!({ "databaseId": 1, "isDraft": true });
        let body = if first.contains("/assets/") {
            let half = [b'x'; HALF];
            write!(stream, "{}", head("application/octet-stream", SIZE))?;
            stream.write_all(&half)?;
            let order = orders.lock().expect("the orders").recv();
            if matches!(order, Ok(Then::SendTheRest)) {
                stream.write_all(&half)?;
            }
            return Ok(());
        } else if first.contains("graphql") {
            json!({ "data": { "repository": { "release": release } } })
        } else {
            json!({
                "id": 1, "tag_name": "v1", "draft": true, "prerelease": false,
                "assets": [{
                    "id": 5, "name": "a.bin", "size": SIZE, "state": "uploaded", "digest": digest(),
                    "url": "http://api.github.localhost/repos/owner/app/releases/assets/5",
                }],
            })
        };
        let body = body.to_string();
        write!(stream, "{}{body}", head("application/json", body.len()))
    }

    fn head(kind: &str, len: usize) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nConnection: close\r\nContent-Length: {len}\r\n\r\n"
        )
    }

    fn digest() -> String {
        format!("sha256:{}", "ab".repeat(32))
    }

    fn len(path: &Path) -> usize {
        let len = fs::metadata(path).map_or(0, |found| found.len());
        usize::try_from(len).expect("a small file")
    }

    /// Downloads the asset, sees its first half on the disk while `gh` runs, then lets the host do `then`. Gives
    /// whether `gh` ended well, its stderr and the file's length, or `None` without a `gh`.
    fn download(then: Then) -> Option<(bool, String, usize)> {
        let host = Host::start();
        let dir = host.root.path().join("to");
        let to = dir.to_str().expect("a UTF-8 path");
        let args = [
            "release",
            "download",
            "v1",
            "-p",
            "a.bin",
            "-D",
            to,
            "--clobber",
        ];
        let mut gh = host.gh(&args)?.spawn().expect("gh starts");
        let file = dir.join("a.bin");
        let since = Instant::now();
        while len(&file) < HALF {
            let ended = gh.try_wait().expect("gh's state");
            if ended.is_some() || since.elapsed() > WAIT_MAX {
                gh.kill().ok();
                let out = gh.wait_with_output().expect("gh ends");
                let stderr = String::from_utf8_lossy(&out.stderr);
                panic!("gh wrote {} bytes, not {HALF}: {stderr}", len(&file));
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(len(&file), HALF, "what has come is on the disk, no more");
        assert!(
            gh.try_wait().expect("gh's state").is_none(),
            "gh still runs"
        );
        host.then.send(then).expect("the host waits");
        let out = gh.wait_with_output().expect("gh ends");
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        Some((out.status.success(), stderr, len(&file)))
    }

    #[test]
    fn gh_writes_a_download_as_it_comes() {
        if let Some(ended) = download(Then::SendTheRest) {
            assert_eq!(ended, (true, String::new(), SIZE));
        }
    }

    #[test]
    fn gh_fails_and_leaves_half_a_file_when_the_connection_is_cut() {
        if let Some((ok, stderr, len)) = download(Then::Cut) {
            assert!(!ok);
            assert_eq!(stderr.trim(), "unexpected EOF");
            assert_eq!(len, HALF);
        }
    }

    #[test]
    fn gh_lists_a_release_as_the_fake_does() {
        let host = Host::start();
        let args = [
            "release",
            "view",
            "v1",
            "--json",
            "isDraft,isPrerelease,assets",
        ];
        let Some(mut gh) = host.gh(&args) else {
            return;
        };
        let out = gh.stdout(Stdio::piped()).output().expect("gh runs");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let release: Value = serde_json::from_slice(&out.stdout).expect("JSON");
        assert_eq!(release["isDraft"], true);
        assert_eq!(release["isPrerelease"], false);
        let asset = &release["assets"][0];
        assert_eq!(asset["name"], "a.bin");
        assert_eq!(asset["size"], SIZE);
        match asset.get("digest") {
            Some(listed) => assert_eq!(*listed, digest()),
            None => println!("skipped: this gh is too old to list digests"),
        }
    }
}
