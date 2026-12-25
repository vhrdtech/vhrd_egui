//! [`Forge`] on GitHub through the `gh` command, logged in as the person who signs.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use ve_release::manifest::{Bytes, Sha256Digest};

use super::forge::{Asset, Forge, ForgeError, Release};

/// The most releases listed to find a tag; a repository with more lists the newest this many.
const RELEASES_LISTED_MAX: u32 = 1000;

/// How often the workflow run of a freshly pushed tag is looked for before giving up.
const RUN_LOOKS_MAX: u32 = 60;

/// The wait between two looks for the workflow run.
const RUN_LOOK_EVERY: Duration = Duration::from_secs(10);

/// The most of a failed command's stderr kept in its error.
const STDERR_KEPT_MAX: usize = 1024;

/// How often a running download is looked at.
const DOWNLOAD_LOOK_EVERY: Duration = Duration::from_millis(100);

/// The `gh` command on one repository.
pub(crate) struct Gh {
    program: PathBuf,
    repo: String,
    workflow: String,
}

#[derive(Deserialize)]
struct Listed {
    #[serde(rename = "tagName")]
    tag_name: String,
}

#[derive(Deserialize)]
struct Viewed {
    #[serde(rename = "isDraft")]
    is_draft: bool,
    #[serde(rename = "isPrerelease")]
    is_prerelease: bool,
    assets: Vec<ViewedAsset>,
}

#[derive(Deserialize)]
struct ViewedAsset {
    name: String,
    size: u64,
    /// `sha256:HEX`; `null` for an asset GitHub has none for, and not there before `gh` listed digests.
    digest: Option<String>,
}

#[derive(Deserialize)]
struct Run {
    #[serde(rename = "databaseId")]
    database_id: u64,
}

impl Gh {
    /// `gh` at `program` on `repo` (`owner/name`), whose release workflow is `.github/workflows/WORKFLOW`.
    pub(crate) fn new(program: PathBuf, repo: String, workflow: String) -> Self {
        Self {
            program,
            repo,
            workflow,
        }
    }

    /// Runs `gh ARGS -R REPO` and gives its stdout. Nothing secret is ever an argument.
    fn run<I, S>(&self, args: I) -> Result<Vec<u8>, ForgeError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<OsString> = args.into_iter().map(|a| a.as_ref().to_owned()).collect();
        let out = self
            .command(&args)
            .output()
            .map_err(|source| self.not_run(source))?;
        if !out.status.success() {
            return Err(ForgeError::Failed {
                command: describe(&args),
                stderr: tail(&out.stderr),
            });
        }
        Ok(out.stdout)
    }

    /// `gh ARGS -R REPO`, which never asks and never colours.
    fn command<S: AsRef<OsStr>>(&self, args: &[S]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .arg("-R")
            .arg(&self.repo)
            .env("GH_PROMPT_DISABLED", "1")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null());
        command
    }

    fn not_run(&self, source: io::Error) -> ForgeError {
        ForgeError::Start {
            program: self.program.clone(),
            source,
        }
    }

    fn json<T: for<'de> Deserialize<'de>>(&self, args: &[&str]) -> Result<T, ForgeError> {
        let out = self.run(args)?;
        serde_json::from_slice(&out).map_err(|source| ForgeError::Output {
            command: describe(args),
            source,
        })
    }

    fn build_run(&self, tag: &str) -> Result<Option<u64>, ForgeError> {
        let runs: Vec<Run> = self.json(&[
            "run",
            "list",
            "-w",
            &self.workflow,
            "-b",
            tag,
            "-L",
            "1",
            "--json",
            "databaseId",
        ])?;
        Ok(runs.first().map(|r| r.database_id))
    }
}

impl Forge for Gh {
    fn wait_for_build(&mut self, tag: &str) -> Result<(), ForgeError> {
        let mut looks = 0;
        let id = loop {
            if let Some(id) = self.build_run(tag)? {
                break id;
            }
            looks += 1;
            if looks >= RUN_LOOKS_MAX {
                return Err(ForgeError::NoBuild {
                    tag: tag.to_owned(),
                });
            }
            thread::sleep(RUN_LOOK_EVERY);
        };
        let id = id.to_string();
        self.run(["run", "watch", &id, "--exit-status", "--interval", "10"])?;
        Ok(())
    }

    fn release(&mut self, tag: &str) -> Result<Option<Release>, ForgeError> {
        let limit = RELEASES_LISTED_MAX.to_string();
        let listed: Vec<Listed> =
            self.json(&["release", "list", "--limit", &limit, "--json", "tagName"])?;
        if !listed.iter().any(|r| r.tag_name == tag) {
            return Ok(None);
        }
        let viewed: Viewed = self.json(&[
            "release",
            "view",
            tag,
            "--json",
            "isDraft,isPrerelease,assets",
        ])?;
        Ok(Some(Release {
            draft: viewed.is_draft,
            prerelease: viewed.is_prerelease,
            assets: viewed
                .assets
                .into_iter()
                .map(|a| Asset {
                    name: a.name,
                    size: Bytes(a.size),
                    digest: a.digest.as_deref().and_then(sha256),
                })
                .collect(),
        }))
    }

    fn download(
        &self,
        tag: &str,
        name: &str,
        dir: &Path,
        going: &mut dyn FnMut() -> ControlFlow<()>,
    ) -> Result<(), ForgeError> {
        let args: [&OsStr; 8] = [
            "release".as_ref(),
            "download".as_ref(),
            tag.as_ref(),
            "-p".as_ref(),
            name.as_ref(),
            "-D".as_ref(),
            dir.as_os_str(),
            "--clobber".as_ref(),
        ];
        // a file rather than a pipe: nothing has to read it while gh runs
        let mut stderr = tempfile::tempfile().map_err(|e| self.not_run(e))?;
        let child = stderr
            .try_clone()
            .and_then(|to| self.command(&args).stdout(Stdio::null()).stderr(to).spawn());
        let mut child = child.map_err(|e| self.not_run(e))?;
        let Some(status) = watch(&mut child, going).map_err(|e| self.not_run(e))? else {
            return Err(ForgeError::Stopped);
        };
        if !status.success() {
            return Err(ForgeError::Failed {
                command: format!("gh release download {tag} -p {name}"),
                stderr: file_tail(&mut stderr).map_err(|e| self.not_run(e))?,
            });
        }
        Ok(())
    }

    fn verify_attestation(
        &mut self,
        file: &Path,
        tag: &str,
        commit: Option<&str>,
    ) -> Result<(), ForgeError> {
        let signer = format!("{}/.github/workflows/{}", self.repo, self.workflow);
        let source_ref = format!("refs/tags/{tag}");
        let mut args: Vec<&OsStr> = vec![
            "attestation".as_ref(),
            "verify".as_ref(),
            file.as_os_str(),
            "--signer-workflow".as_ref(),
            signer.as_ref(),
            "--source-ref".as_ref(),
            source_ref.as_ref(),
            "--deny-self-hosted-runners".as_ref(),
        ];
        if let Some(commit) = commit {
            args.extend::<[&OsStr; 2]>(["--source-digest".as_ref(), commit.as_ref()]);
        }
        self.run(args)?;
        Ok(())
    }

    fn upload(&mut self, tag: &str, files: &[&Path]) -> Result<(), ForgeError> {
        let mut args: Vec<&OsStr> = vec!["release".as_ref(), "upload".as_ref(), tag.as_ref()];
        args.extend(files.iter().map(|f| f.as_os_str()));
        args.push("--clobber".as_ref());
        self.run(args)?;
        Ok(())
    }

    fn publish(&mut self, tag: &str, latest: bool) -> Result<(), ForgeError> {
        let latest = format!("--latest={latest}");
        self.run(["release", "edit", tag, "--draft=false", &latest])?;
        Ok(())
    }

    fn create(&mut self, tag: &str, title: &str, notes: &str) -> Result<(), ForgeError> {
        self.run([
            "release",
            "create",
            tag,
            "--latest=false",
            "--title",
            title,
            "--notes",
            notes,
        ])?;
        Ok(())
    }
}

/// `gh` and the first three arguments, for an error: enough to tell the step, never a whole path list.
fn describe<S: AsRef<OsStr>>(args: &[S]) -> String {
    let words: Vec<String> = args
        .iter()
        .take(3)
        .map(|a| a.as_ref().to_string_lossy().into_owned())
        .collect();
    format!("gh {}", words.join(" "))
}

/// Waits for `child` and calls `going` meanwhile. `None`: `going` broke off, and the child is killed.
pub(crate) fn watch(
    child: &mut Child,
    going: &mut dyn FnMut() -> ControlFlow<()>,
) -> io::Result<Option<ExitStatus>> {
    loop {
        let ended = child.try_wait();
        if let Ok(Some(status)) = ended {
            return Ok(Some(status));
        }
        if ended.is_err() || going().is_break() {
            // it may have ended by itself just now
            child.kill().ok();
            child.wait()?;
            return ended;
        }
        thread::sleep(DOWNLOAD_LOOK_EVERY);
    }
}

/// The digest of `sha256:HEX`, `None` for another algorithm.
fn sha256(digest: &str) -> Option<Sha256Digest> {
    digest.strip_prefix("sha256:")?.parse().ok()
}

/// [`tail`] of a command's stderr in a file.
pub(crate) fn file_tail(stderr: &mut File) -> io::Result<String> {
    let kept_max = STDERR_KEPT_MAX as u64;
    let len = stderr.seek(SeekFrom::End(0))?;
    stderr.seek(SeekFrom::Start(len.saturating_sub(kept_max)))?;
    let mut end = Vec::new();
    stderr.take(kept_max).read_to_end(&mut end)?;
    Ok(tail(&end))
}

/// The last [`STDERR_KEPT_MAX`] bytes of a command's stderr, trimmed.
pub(crate) fn tail(stderr: &[u8]) -> String {
    let start = stderr.len().saturating_sub(STDERR_KEPT_MAX);
    String::from_utf8_lossy(&stderr[start..]).trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_sha256_is_a_digest() {
        let hex = "ab".repeat(32);
        assert_eq!(
            sha256(&format!("sha256:{hex}")),
            Some(Sha256Digest([0xab; 32]))
        );
        for other in [
            hex.clone(),
            format!("sha512:{hex}"),
            "sha256:".to_owned(),
            format!("sha256:{hex}00"),
        ] {
            assert_eq!(sha256(&other), None, "{other}");
        }
    }
}
