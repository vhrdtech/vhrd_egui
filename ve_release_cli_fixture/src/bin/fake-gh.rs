//! A fake `gh` with the subcommands `ve-release sign` runs, on a release host kept in the folder `FAKE_GH_DIR`.
//! See the crate's README for the layout.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// How long a download waits for its condition. It only turns a hang into a failure; it decides no outcome.
const WAIT_MAX: Duration = Duration::from_secs(60);

/// A refused call: its message goes to stderr, as `gh` writes its errors.
struct Refusal(String);

impl From<io::Error> for Refusal {
    fn from(e: io::Error) -> Self {
        Self(e.to_string())
    }
}

impl From<serde_json::Error> for Refusal {
    fn from(e: serde_json::Error) -> Self {
        Self(e.to_string())
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(Refusal(e)) => {
            eprintln!("fake-gh: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, Refusal> {
    let root = PathBuf::from(
        env::var_os("FAKE_GH_DIR").ok_or_else(|| Refusal("FAKE_GH_DIR is not set".into()))?,
    );
    append(&root.join("calls.log"), &args.join(" "))?;
    if flag(args, "-R").is_none() {
        return Err(Refusal("no -R OWNER/REPO".into()));
    }
    let words: Vec<&str> = args.iter().take(2).map(String::as_str).collect();
    let releases = root.join("releases");
    match words.as_slice() {
        ["release", "list"] => list(&releases),
        ["release", "view"] => view(&root, &releases.join(arg(args, 2)?)),
        ["release", "download"] => {
            let name = flag(args, "-p").ok_or_else(|| Refusal("no -p".into()))?;
            let dir = flag(args, "-D").ok_or_else(|| Refusal("no -D".into()))?;
            download(&root, &releases.join(arg(args, 2)?), name, Path::new(dir))
        }
        ["release", "upload"] => upload(&releases.join(arg(args, 2)?), args),
        ["release", "edit"] => edit(&releases.join(arg(args, 2)?), args),
        ["release", "create"] => create(&releases.join(arg(args, 2)?), args),
        ["run", "list"] => Ok(json!([{ "databaseId": 7 }]).to_string()),
        ["run", "watch"] => Ok(String::new()),
        ["attestation", "verify"] => attest(&root, args),
        _ => Err(Refusal(format!("unknown command {}", args.join(" ")))),
    }
}

/// Appends `line` to `log` in one write: several fakes run at once, and `writeln!` writes the line's end by itself.
fn append(log: &Path, line: &str) -> io::Result<()> {
    let mut log = fs::OpenOptions::new().create(true).append(true).open(log)?;
    log.write_all(format!("{line}\n").as_bytes())
}

fn arg(args: &[String], index: usize) -> Result<&str, Refusal> {
    args.get(index)
        .map(String::as_str)
        .ok_or_else(|| Refusal(format!("no argument {index}")))
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let at = args.iter().position(|a| a == name)?;
    args.get(at + 1).map(String::as_str)
}

fn list(releases: &Path) -> Result<String, Refusal> {
    let mut tags = Vec::new();
    if releases.exists() {
        for entry in fs::read_dir(releases)? {
            tags.push(json!({ "tagName": entry?.file_name().to_string_lossy() }));
        }
    }
    Ok(Value::Array(tags).to_string())
}

fn state(release: &Path) -> Result<Value, Refusal> {
    let text = fs::read_to_string(release.join("release.json"))
        .map_err(|e| Refusal(format!("release not found: {}: {e}", release.display())))?;
    Ok(serde_json::from_str(&text)?)
}

fn view(root: &Path, release: &Path) -> Result<String, Refusal> {
    let mut state = state(release)?;
    let mut assets = Vec::new();
    let mut entries = fs::read_dir(release.join("assets"))?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let bytes = fs::read(entry.path())?;
        let digest = if listed(root, "no-digests", &name) {
            Value::Null
        } else {
            json!(format!("sha256:{}", hex(&bytes)))
        };
        assets.push(json!({ "name": name, "size": bytes.len(), "digest": digest }));
    }
    state["assets"] = Value::Array(assets);
    Ok(state.to_string())
}

/// Whether the host's file `list` has a line `name`.
fn listed(root: &Path, list: &str, name: &str) -> bool {
    let lines = fs::read_to_string(root.join(list)).unwrap_or_default();
    lines.lines().any(|line| line == name)
}

fn hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Writes the asset in two halves, as `gh` writes what has come. Between them it waits for as many downloads as
/// `together` says to have started, fails for a name in `bad-downloads`, and waits for the file `go` for a name in
/// `held-downloads`. Each call puts the number of downloads that run then into `running.log`.
fn download(root: &Path, release: &Path, name: &str, dir: &Path) -> Result<String, Refusal> {
    let from = release.join("assets").join(name);
    let bytes = fs::read(&from).map_err(|e| Refusal(format!("{}: {e}", from.display())))?;
    let running = root.join("running");
    let started = root.join("started");
    fs::create_dir_all(&running)?;
    fs::create_dir_all(&started)?;
    fs::write(running.join(name), "")?;
    append(&root.join("running.log"), &count(&running)?.to_string())?;
    // after the count: none that waits for this one has ended before it
    fs::write(started.join(name), "")?;

    let mut to = fs::File::create(dir.join(name))?;
    let (first, rest) = bytes.split_at(bytes.len() / 2);
    to.write_all(first)?;
    let together = fs::read_to_string(root.join("together")).unwrap_or_default();
    let together: usize = together.trim().parse().unwrap_or(0);
    wait("other downloads", || Ok(count(&started)? >= together))?;
    if listed(root, "bad-downloads", name) {
        fs::remove_file(running.join(name))?;
        return Err(Refusal("unexpected EOF".into()));
    }
    if listed(root, "held-downloads", name) {
        wait("the file go", || Ok(root.join("go").exists()))?;
    }
    fs::remove_file(running.join(name))?;
    to.write_all(rest)?;
    Ok(String::new())
}

fn count(dir: &Path) -> io::Result<usize> {
    Ok(fs::read_dir(dir)?.count())
}

fn wait(what: &str, is_there: impl Fn() -> io::Result<bool>) -> Result<(), Refusal> {
    let since = Instant::now();
    while !is_there()? {
        if since.elapsed() > WAIT_MAX {
            return Err(Refusal(format!("waited too long for {what}")));
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

fn upload(release: &Path, args: &[String]) -> Result<String, Refusal> {
    state(release)?;
    if !args.iter().any(|a| a == "--clobber") {
        return Err(Refusal("upload without --clobber".into()));
    }
    for file in args.iter().skip(3).take_while(|a| !a.starts_with('-')) {
        let file = Path::new(file);
        let name = file
            .file_name()
            .ok_or_else(|| Refusal("no file name".into()))?;
        fs::copy(file, release.join("assets").join(name))?;
    }
    Ok(String::new())
}

fn edit(release: &Path, args: &[String]) -> Result<String, Refusal> {
    let mut state = state(release)?;
    for a in args {
        if let Some(v) = a.strip_prefix("--draft=") {
            state["isDraft"] = json!(v == "true");
        }
        if let Some(v) = a.strip_prefix("--latest=") {
            state["latest"] = json!(v == "true");
        }
    }
    fs::write(release.join("release.json"), state.to_string())?;
    Ok(String::new())
}

fn create(release: &Path, args: &[String]) -> Result<String, Refusal> {
    if release.exists() {
        return Err(Refusal("release exists".into()));
    }
    fs::create_dir_all(release.join("assets"))?;
    let latest = args.iter().any(|a| a == "--latest=true");
    let state = json!({ "isDraft": false, "isPrerelease": false, "latest": latest });
    fs::write(release.join("release.json"), state.to_string())?;
    Ok(String::new())
}

fn attest(root: &Path, args: &[String]) -> Result<String, Refusal> {
    let file = Path::new(arg(args, 2)?);
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if listed(root, "bad-attestations", &name) || !file.is_file() {
        return Err(Refusal(format!(
            "no attestation for {name} matches the policy"
        )));
    }
    // a line `NAME COMMIT` in `built-from` is a file built from that commit
    let built = fs::read_to_string(root.join("built-from")).unwrap_or_default();
    let built = built
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{name} ")));
    if let (Some(built), Some(wanted)) = (built, flag(args, "--source-digest"))
        && built != wanted
    {
        return Err(Refusal(format!(
            "expected SourceRepositoryDigest to be {wanted}, got {built}"
        )));
    }
    Ok(String::new())
}
