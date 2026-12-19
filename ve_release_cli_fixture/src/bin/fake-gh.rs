//! A fake `gh` with the subcommands `ve-release sign` runs, on a release host kept in the folder `FAKE_GH_DIR`.
//! See the crate's README for the layout.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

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
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("calls.log"))?;
    writeln!(log, "{}", args.join(" "))?;
    if flag(args, "-R").is_none() {
        return Err(Refusal("no -R OWNER/REPO".into()));
    }
    let words: Vec<&str> = args.iter().take(2).map(String::as_str).collect();
    let releases = root.join("releases");
    match words.as_slice() {
        ["release", "list"] => list(&releases),
        ["release", "view"] => view(&releases.join(arg(args, 2)?)),
        ["release", "download"] => {
            let name = flag(args, "-p").ok_or_else(|| Refusal("no -p".into()))?;
            let dir = flag(args, "-D").ok_or_else(|| Refusal("no -D".into()))?;
            let from = releases.join(arg(args, 2)?).join("assets").join(name);
            fs::copy(&from, Path::new(dir).join(name))
                .map_err(|e| Refusal(format!("{}: {e}", from.display())))?;
            Ok(String::new())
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

fn view(release: &Path) -> Result<String, Refusal> {
    let mut state = state(release)?;
    let mut assets = Vec::new();
    for entry in fs::read_dir(release.join("assets"))? {
        let entry = entry?;
        assets.push(
            json!({ "name": entry.file_name().to_string_lossy(), "size": entry.metadata()?.len() }),
        );
    }
    state["assets"] = Value::Array(assets);
    Ok(state.to_string())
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
    let bad = fs::read_to_string(root.join("bad-attestations")).unwrap_or_default();
    if bad.lines().any(|l| l == name) || !file.is_file() {
        return Err(Refusal(format!(
            "no attestation for {name} matches the policy"
        )));
    }
    Ok(String::new())
}
