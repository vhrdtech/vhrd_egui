//! The site over ssh: one connection that rsync runs through, for an upload user who may only write.
//!
//! The server lets the upload user start `rrsync -wo -no-del` on the site's folder and nothing else: no listing, no
//! reading, no deleting, no links. That is enough:
//!
//! - **What is there** is asked with a dry run by checksum: the server compares, and rsync says of each file whether
//!   it is new, another one or the same.
//! - **A file is there whole or not at all.** rsync writes under another name and renames, so a visitor gets the old
//!   file or the new one.
//! - **An upload goes on.** Whole files are not sent again, and the part of a file that arrived before a break stays
//!   in a folder of its own on the server ([`HOLD`]), for the next run to continue.
//!
//! The server's key must be one this PC knows for the host already. A new or a changed one ends the step, whatever the ssh
//! config says: nobody can tell at this prompt whether it is the right one. The upload key never goes into an agent,
//! where every program of the user could sign in with it later.
//!
//! The first ssh signs in, and is the only one that touches the upload key; ssh itself asks for its passphrase at the
//! terminal. The others share its connection (a control socket in the run's private work folder), and end with it.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Seek as _, SeekFrom};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use vc_steps::Bar;
use ve_release::manifest::Bytes;

use super::super::gh;
use super::WebError;
use super::args::SiteArgs;

/// How often the connection is looked for while ssh signs in.
const CONNECT_LOOK_EVERY: Duration = Duration::from_millis(50);

/// The most of rsync's list of changes that is read: a build has at most a thousand files with short paths.
const CHANGES_BYTES_MAX: u64 = 4 << 20;

/// Has the server keep what arrives in a folder `.~tmp~` beside its place, and rename all of it at the end. What is there
/// after a break is where the next run goes on. `--partial-dir` would do so too, but a newer `rrsync` replaces its
/// folder with one that rsync cannot keep a part in.
const HOLD: &str = "--delay-updates";

/// ssh's options that let no server in but one whose key this PC knows. They win over the person's ssh config.
const KNOWN_HOST_ONLY: [&str; 2] = ["StrictHostKeyChecking=yes", "VerifyHostKeyDNS=no"];

/// Where the upload key comes from.
#[derive(Debug)]
pub(crate) enum UploadKey {
    /// This file.
    File(PathBuf),
    /// The ssh config names it.
    Config,
}

/// How a file on the site compares with the build's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// Not there.
    New,
    /// There, with another content.
    Other,
}

/// A connection to the site, closed when dropped.
pub(crate) struct Site<'a> {
    args: &'a SiteArgs,
    /// `USER@HOST:FOLDER/`.
    target: String,
    master: Child,
    socket: PathBuf,
    /// The run's private folder, for the lists of files.
    work: &'a Path,
}

/// The host and the upload user of `args`; clap has made sure of both where the web step is on.
pub(crate) fn host_and_user(args: &SiteArgs) -> Result<(&str, &str), WebError> {
    match (&args.web_host, &args.web_user) {
        (Some(host), Some(user)) => Ok((host, user)),
        _ => Err(WebError::NoSite),
    }
}

/// Finds the upload key without reading it.
pub(crate) fn find_key(args: &SiteArgs) -> Result<UploadKey, WebError> {
    let (host, user) = host_and_user(args)?;
    let variable = args.web_key_env.as_deref();
    let named = variable
        .and_then(std::env::var_os)
        .filter(|path| !path.is_empty());
    if let Some(path) = named.map(PathBuf::from) {
        // the value is not said: it may be the key itself, set by mistake
        return if path.is_file() {
            Ok(UploadKey::File(path))
        } else {
            Err(WebError::NoKey(format!(
                "{} holds a path where no file is",
                variable.unwrap_or_default()
            )))
        };
    }
    // ssh lists its default keys too: only a name the person's config adds is the upload key
    let default = identities(args, &["-F", "none"], host, user)?;
    let configured = identities(args, &[], host, user)?;
    if configured.is_subset(&default) {
        let unset = variable.map(|v| format!("{v} is not set, and "));
        return Err(WebError::NoKey(format!(
            "{}the ssh config names no key for {user}@{host}",
            unset.unwrap_or_default()
        )));
    }
    Ok(UploadKey::Config)
}

/// The key files ssh would try, with `options` before the host. `ssh -G` prints them and connects to nothing.
fn identities(
    args: &SiteArgs,
    options: &[&str],
    host: &str,
    user: &str,
) -> Result<BTreeSet<String>, WebError> {
    let mut command = Command::new(&args.web_ssh);
    command
        .arg("-G")
        .args(options)
        .args(port(args))
        .args(["-l", user, "--", host]);
    let out = command
        .stdin(Stdio::null())
        .output()
        .map_err(|e| WebError::start(&args.web_ssh, e))?;
    if !out.status.success() {
        return Err(WebError::Failed {
            what: "reading the ssh config",
            stderr: gh::tail(&out.stderr),
        });
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let keys = text
        .lines()
        .filter_map(|line| line.strip_prefix("identityfile "));
    Ok(keys.map(str::to_owned).collect())
}

fn port(args: &SiteArgs) -> Vec<String> {
    args.web_port
        .map_or_else(Vec::new, |port| vec!["-p".to_owned(), port.to_string()])
}

impl<'a> Site<'a> {
    /// Signs in with `key`. ssh asks the person at the terminal where the key has a passphrase; without a terminal
    /// (`asks` is false) that is an error instead.
    pub(crate) fn connect(
        args: &'a SiteArgs,
        key: &UploadKey,
        work: &'a Path,
        asks: bool,
    ) -> Result<Self, WebError> {
        let (host, user) = host_and_user(args)?;
        let socket = work.join("ssh");
        let mut command = Command::new(&args.web_ssh);
        command.args(["-M", "-N", "-T", "-S"]).arg(&socket);
        for option in [
            "ControlPersist=no",
            "ForwardAgent=no",
            "ClearAllForwardings=yes",
            "PreferredAuthentications=publickey",
            "IdentitiesOnly=yes",
            "ConnectTimeout=20",
            "ServerAliveInterval=15",
            "ServerAliveCountMax=4",
            "AddKeysToAgent=no",
        ]
        .into_iter()
        .chain(KNOWN_HOST_ONLY)
        {
            command.args(["-o", option]);
        }
        if !asks {
            command.args(["-o", "BatchMode=yes"]);
        }
        if let UploadKey::File(path) = key {
            command.arg("-i").arg(path);
        }
        command.args(port(args)).args(["-l", user, "--", host]);
        let mut stderr = tempfile::tempfile().map_err(|e| WebError::start(&args.web_ssh, e))?;
        let master = stderr
            .try_clone()
            .and_then(|to| {
                command
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(to)
                    .spawn()
            })
            .map_err(|e| WebError::start(&args.web_ssh, e))?;
        let folder = args.web_folder.trim_end_matches('/');
        let mut site = Self {
            args,
            target: format!("{user}@{host}:{folder}/"),
            master,
            socket,
            work,
        };
        // ssh makes the socket once it is signed in
        while !site.socket.exists() {
            if site
                .master
                .try_wait()
                .map_err(|e| WebError::start(&args.web_ssh, e))?
                .is_some()
            {
                return Err(WebError::Failed {
                    what: "signing in to the site",
                    stderr: gh::file_tail(&mut stderr)
                        .map_err(|e| WebError::start(&args.web_ssh, e))?,
                });
            }
            thread::sleep(CONNECT_LOOK_EVERY);
        }
        Ok(site)
    }

    /// Which of `files` below `dir` the site does not have as they are. Changes nothing.
    pub(crate) fn compare(
        &self,
        dir: &Path,
        files: &BTreeMap<String, Bytes>,
    ) -> Result<BTreeMap<String, State>, WebError> {
        if files.is_empty() {
            return Ok(BTreeMap::new());
        }
        let mut stdout =
            tempfile::tempfile().map_err(|e| WebError::start(&self.args.web_rsync, e))?;
        let mut command = self.rsync(dir, files.keys(), &["--dry-run", "--out-format=%i %n"])?;
        let to = stdout
            .try_clone()
            .map_err(|e| WebError::start(&self.args.web_rsync, e))?;
        self.finish("comparing with the site", command.stdout(to), &mut || {})?;
        let mut text = String::new();
        stdout
            .seek(SeekFrom::Start(0))
            .and_then(|_| stdout.take(CHANGES_BYTES_MAX).read_to_string(&mut text))
            .map_err(|e| WebError::start(&self.args.web_rsync, e))?;
        Ok(changes(&text))
    }

    /// Sends `files` below `dir`; `bar` follows the bytes. Files of a published version (`keep`) are never replaced,
    /// also when one appeared since the comparison.
    pub(crate) fn send(
        &self,
        dir: &Path,
        files: &BTreeMap<String, Bytes>,
        keep: bool,
        bar: &mut Bar,
    ) -> Result<(), WebError> {
        let mut options = vec![
            "--compress",
            HOLD,
            "--info=progress2",
            "--no-human-readable",
        ];
        if keep {
            options.push("--ignore-existing");
        }
        let mut command = self.rsync(dir, files.keys(), &options)?;
        let (from, to) = io::pipe().map_err(|e| WebError::start(&self.args.web_rsync, e))?;
        command.stdout(to);
        let sent = AtomicU64::new(0);
        thread::scope(|scope| {
            scope.spawn(|| follow(from, &sent));
            let result = self.finish("the upload", &mut command, &mut || {
                bar.at(vc_steps::Bytes(sent.load(Ordering::Relaxed)));
            });
            // it holds the pipe's other end: the reader ends once rsync and this are gone
            drop(command);
            result
        })
    }

    /// `rsync` from `dir` to the site for `paths`, compared by checksum. No times are sent: a server's validator is
    /// often a file's time and size, and two releases' entry points can have the same of both.
    fn rsync<'p>(
        &self,
        dir: &Path,
        paths: impl Iterator<Item = &'p String>,
        options: &[&str],
    ) -> Result<Command, WebError> {
        let list = self.work.join("files");
        let lines: String = paths.map(|path| format!("{path}\n")).collect();
        fs::write(&list, lines).map_err(|source| WebError::Io {
            path: list.clone(),
            source,
        })?;
        let mut from: OsString = "--files-from=".into();
        from.push(&list);
        let mut source = dir.as_os_str().to_owned();
        source.push("/");
        let mut command = Command::new(&self.args.web_rsync);
        command
            .args(["--checksum", "--perms", "--chmod=D755,F644"])
            .args(options)
            .arg("-e")
            .arg(self.shell())
            .arg(from)
            .arg("--")
            .arg(source)
            .arg(&self.target)
            .env("LC_ALL", "C")
            .stdin(Stdio::null());
        Ok(command)
    }

    /// The ssh rsync starts: through the open connection, and never a sign-in of its own.
    fn shell(&self) -> OsString {
        let mut words: Vec<String> = vec![
            self.args.web_ssh.display().to_string(),
            "-S".to_owned(),
            self.socket.display().to_string(),
        ];
        for option in [
            "ControlMaster=no",
            "BatchMode=yes",
            "PreferredAuthentications=none",
        ]
        .into_iter()
        .chain(KNOWN_HOST_ONLY)
        {
            words.extend(["-o".to_owned(), option.to_owned()]);
        }
        words.extend(port(self.args));
        let quoted: Vec<String> = words.iter().map(|word| rsync_word(word)).collect();
        quoted.join(" ").into()
    }

    /// Runs `command` to its end, calling `going` meanwhile.
    fn finish(
        &self,
        what: &'static str,
        command: &mut Command,
        going: &mut dyn FnMut(),
    ) -> Result<(), WebError> {
        let failed = |e| WebError::start(&self.args.web_rsync, e);
        let mut stderr = tempfile::tempfile().map_err(failed)?;
        let to = stderr.try_clone().map_err(failed)?;
        let mut child = command.stderr(to).spawn().map_err(failed)?;
        let ended = gh::watch(&mut child, &mut || {
            going();
            ControlFlow::Continue(())
        });
        match ended.map_err(failed)? {
            Some(status) if status.success() => Ok(()),
            _ => Err(WebError::Failed {
                what,
                stderr: gh::file_tail(&mut stderr).map_err(failed)?,
            }),
        }
    }
}

impl Drop for Site<'_> {
    fn drop(&mut self) {
        // it may have ended by itself
        self.master.kill().ok();
        self.master.wait().ok();
        fs::remove_file(&self.socket).ok();
    }
}

/// `word` as one word of rsync's `-e`, where a doubled quote stands for itself.
fn rsync_word(word: &str) -> String {
    format!("'{}'", word.replace('\'', "''"))
}

/// The files of rsync's change list (`%i %n`): `<f+++++++++ PATH` is new, `<fcs...... PATH` is another one. Folders,
/// and files that differ in their mode only, are left out.
fn changes(text: &str) -> BTreeMap<String, State> {
    text.lines()
        .filter_map(|line| {
            let (what, path) = line.strip_prefix("<f")?.split_once(' ')?;
            let state = if what.starts_with('+') {
                State::New
            } else {
                State::Other
            };
            Some((path.to_owned(), state))
        })
        .collect()
}

/// Puts the bytes done into `sent`, from rsync's `--info=progress2` lines, which end in `\r`.
fn follow(mut from: impl Read, sent: &AtomicU64) {
    let mut line = Vec::new();
    let mut buffer = [0; 4096];
    // a pipe that cannot be read costs the bar, not the upload
    while let Ok(n @ 1..) = from.read(&mut buffer) {
        for &byte in &buffer[..n] {
            match byte {
                b'\r' | b'\n' => {
                    if let Some(done) = progress(&line) {
                        sent.store(done, Ordering::Relaxed);
                    }
                    line.clear();
                }
                _ if line.len() < 256 => line.push(byte),
                _ => {}
            }
        }
    }
}

/// The bytes done of a progress line such as `   32768B   1%  0B/s  0:00:00`.
fn progress(line: &[u8]) -> Option<u64> {
    let line = std::str::from_utf8(line).ok()?;
    let first = line.split_whitespace().next()?;
    first.trim_end_matches('B').parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_change_list_tells_new_files_from_other_ones() {
        let text = "cd+++++++++ app/\n<f+++++++++ app/1/a.js\n<fc.T...... app/1/b.js\n<fcsT...... index.html\n\
                    .f...p..... app/1/c.js\n";
        let expected = [
            ("app/1/a.js", State::New),
            ("app/1/b.js", State::Other),
            ("index.html", State::Other),
        ];
        assert_eq!(
            changes(text),
            expected
                .map(|(path, state)| (path.to_owned(), state))
                .into()
        );
    }

    #[test]
    fn the_bytes_done_are_read_from_the_progress_lines() {
        let sent = AtomicU64::new(0);
        let lines = "\n          32768B   1%       0B/s    0:00:00  \r        2000000  99% 109290666B/s    0:00:00\r";
        follow(lines.as_bytes(), &sent);
        assert_eq!(sent.into_inner(), 2_000_000);
        assert_eq!(progress(b"sending incremental file list"), None);
    }

    #[test]
    fn a_quote_in_a_path_stays_in_its_word() {
        assert_eq!(rsync_word("/tmp/it's a/ssh"), "'/tmp/it''s a/ssh'");
    }
}
