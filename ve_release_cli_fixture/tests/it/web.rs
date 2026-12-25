//! The web build of a release on its way to a site: a scratch folder behind the real sshd and rrsync.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::json;
use vc_test::{Pty, Scratch};

use crate::harness::{PASSPHRASE, called};
use crate::site::{
    Agent, BIG, Build, CUT, HOST, KEY_VARIABLE, LATER, ON_DISK_KIB, Site, noise, web_name,
};

/// The files of 0.28.0 on a site that had nothing before.
const FILES: [&str; 7] = [
    "app/0.28.0/app.js",
    "app/0.28.0/app.js.br",
    "app/0.28.0/app.js.gz",
    "app/0.28.0/app.wasm",
    "index.html",
    "ui/box-0.13/app.js",
    "ui/lamp-0.2/app.js",
];

fn text(site: &Site, path: &str) -> String {
    String::from_utf8(site.served(path).unwrap_or_default()).expect("text")
}

#[test]
fn signing_publishes_the_web_build_and_refuses_an_api_the_build_is_too_old_for() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    let run = site.sign("0.28.0", &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    assert_eq!(site.files(), FILES);
    assert_eq!(site.served("app/0.28.0/app.wasm"), Some(noise("0.28.0")));
    assert_eq!(text(&site, "index.html"), "index.html loads 0.28.0\n");
    let mode = fs::metadata(site.bench.path("site/app/0.28.0/app.wasm"))
        .expect("the app")
        .permissions();
    assert_eq!(mode.mode() & 0o777, 0o644, "the web server may read it");
    let refused = "/ui/box-0.14/ is not moved: the build holds box_api 0.13.2, older than 0.14";
    assert!(run.stderr.contains(refused), "{}", run.stderr);
    assert!(
        run.stderr.contains(&format!("{HOST} is at 0.28.0.")),
        "{}",
        run.stderr
    );
    let attested = format!("{} --signer-workflow", web_name("0.28.0"));
    assert!(
        site.bench.calls().contains(&attested),
        "{}",
        site.bench.calls()
    );
    assert!(
        !site.bench.kept("v0.28.0").exists(),
        "the downloads are gone"
    );
    site.bench.assert_no_secret_left();
}

#[test]
fn an_upload_that_breaks_leaves_the_release_good_and_goes_on_later() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    site.cut_after(Some(CUT));
    let run = site.sign("0.28.0", &[]);
    assert!(run.ok, "the release is good: {}", run.stderr);
    assert!(
        run.stderr.contains("Only the site is not updated."),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains(LATER), "{}", run.stderr);
    assert_eq!(site.bench.state("v0.28.0")["isDraft"], false);
    let arrived = site.partial();
    assert!(
        arrived > ON_DISK_KIB * 1024,
        "a part of the app arrived: {arrived}"
    );
    assert_eq!(
        site.served("app/0.28.0/app.wasm"),
        None,
        "never half a file"
    );
    assert_eq!(
        site.served("index.html"),
        None,
        "nothing points to a version that is not whole"
    );
    assert_eq!(
        site.bench.kept_names("v0.28.0").len(),
        2,
        "the web build and its checksum are kept"
    );

    site.cut_after(None);
    let run = site.web_publish("0.28.0", &[]);
    assert!(run.ok, "go on: {}", run.stderr);
    assert_eq!(site.files(), FILES);
    assert_eq!(site.served("app/0.28.0/app.wasm"), Some(noise("0.28.0")));
    let sent = site.sent();
    assert!(
        sent < BIG - arrived + BIG / 20,
        "only the rest is sent: {sent} after {arrived} of {BIG}"
    );
    let calls = site.bench.calls();
    let count = |words: &str| calls.lines().filter(|line| line.starts_with(words)).count();
    assert_eq!(count("release edit"), 1, "published once:\n{calls}");
    let downloads = calls
        .lines()
        .filter(|line| line.contains(&format!("-p {} ", web_name("0.28.0"))));
    assert_eq!(downloads.count(), 1, "downloaded once:\n{calls}");
}

#[test]
fn a_run_on_a_site_that_is_at_the_version_changes_nothing() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    assert!(site.sign("0.28.0", &[]).ok);
    let index = site.bench.path("site/index.html");
    let before = fs::metadata(&index)
        .expect("the start page")
        .modified()
        .expect("its time");
    for run in [site.sign("0.28.0", &[]), site.web_publish("0.28.0", &[])] {
        assert!(run.ok, "again: {}", run.stderr);
        assert!(
            run.stderr
                .contains(&format!("{HOST} is at 0.28.0 already.")),
            "{}",
            run.stderr
        );
        assert!(site.sent() < BIG / 10, "nothing is sent again");
    }
    let after = fs::metadata(&index)
        .expect("the start page")
        .modified()
        .expect("its time");
    assert_eq!(after, before);
    let calls = site.bench.calls();
    assert_eq!(calls.matches("release edit").count(), 1, "{calls}");
}

#[test]
fn a_dry_run_says_what_would_change_and_changes_nothing() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    for run in [
        site.sign("0.28.0", &["--dry-run"]),
        site.web_publish("0.28.0", &["--dry-run"]),
    ] {
        assert!(run.ok, "dry run: {}", run.stderr);
        for line in [
            "to send    4 files",
            "move       /\n",
            "move       /ui/box-0.13/\n",
            "move       /ui/lamp-0.2/\n",
            "not moved  /ui/box-0.14/: the build holds box_api 0.13.2",
            "Dry run: the site is as it was.",
        ] {
            assert!(run.stderr.contains(line), "{line:?} in {}", run.stderr);
        }
    }
    assert_eq!(site.files(), [""; 0]);
    assert!(!called(&site.bench.calls(), "release edit"));
}

#[test]
fn an_older_version_moves_the_site_back() {
    let Some(site) = Site::new() else { return };
    site.draft("0.27.0", 1, &Build::new("0.27.0"));
    assert!(site.sign("0.27.0", &[]).ok);
    site.draft("0.28.0", 2, &Build::new("0.28.0"));
    assert!(site.sign("0.28.0", &[]).ok);
    assert_eq!(text(&site, "index.html"), "index.html loads 0.28.0\n");

    let run = site.web_publish("0.27.0", &[]);
    assert!(run.ok, "back: {}", run.stderr);
    for path in ["index.html", "ui/box-0.13/app.js", "ui/lamp-0.2/app.js"] {
        assert_eq!(text(&site, path), format!("{path} loads 0.27.0\n"));
    }
    assert!(site.sent() < BIG / 10, "its folder is there already");
    assert_eq!(
        site.served("app/0.28.0/app.wasm"),
        Some(noise("0.28.0")),
        "both versions stay"
    );
}

#[test]
fn a_published_file_that_differs_is_never_replaced() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    let file = site.bench.path("site/app/0.28.0/app.js");
    fs::create_dir_all(file.parent().expect("a folder")).expect("the version's folder");
    fs::write(&file, "other").expect("another file");
    let run = site.sign("0.28.0", &[]);
    assert!(run.ok, "the release is good: {}", run.stderr);
    let why = "the site has another app/0.28.0/app.js than the release";
    assert!(run.stderr.contains(why), "{}", run.stderr);
    assert_eq!(
        site.files(),
        ["app/0.28.0/app.js"],
        "nothing was sent or moved"
    );
    assert_eq!(text(&site, "app/0.28.0/app.js"), "other");
}

#[test]
fn a_pc_without_an_upload_key_publishes_the_release_and_says_what_is_missing() {
    let Some(mut site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    let missing = site.bench.path("ssh/none");
    for (key, why) in [
        (missing, "where no file is"),
        ("".into(), "is not set, and the ssh config names no key for"),
    ] {
        site.bench.env = vec![(KEY_VARIABLE, key)];
        let run = site.sign("0.28.0", &[]);
        assert!(run.ok, "the release is good: {}", run.stderr);
        assert!(
            run.stderr
                .contains("this PC has no upload key for the site"),
            "{}",
            run.stderr
        );
        assert!(run.stderr.contains(why), "{}", run.stderr);
        assert!(run.stderr.contains(LATER), "{}", run.stderr);
        assert!(
            !site.web_publish("0.28.0", &[]).ok,
            "the site alone is what this one is for"
        );
    }
    assert_eq!(site.bench.state("v0.28.0")["isDraft"], false);
    assert_eq!(site.files(), [""; 0]);

    // the ssh config names the key
    let config = site.bench.path("ssh/config");
    let named = format!(
        "{}  IdentityFile {}\n",
        fs::read_to_string(&config).expect("the config"),
        site.bench.path("ssh/upload").display()
    );
    fs::write(&config, named).expect("the config");
    let run = site.web_publish("0.28.0", &[]);
    assert!(run.ok, "with the config's key: {}", run.stderr);
    assert_eq!(site.files(), FILES);
}

#[test]
fn a_site_that_refuses_the_key_leaves_the_release_good() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    fs::write(site.bench.path("ssh/upload.pub"), "").expect("no key is let in");
    let run = site.sign("0.28.0", &[]);
    assert!(run.ok, "the release is good: {}", run.stderr);
    assert!(
        run.stderr.contains("signing in to the site failed"),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains(LATER), "{}", run.stderr);
}

#[test]
fn a_person_types_the_keys_passphrase_and_answers_before_the_site_changes() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    assert!(site.bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    site.lock_key("a passphrase of its own");
    let home = Scratch::new("ve-release-web");
    let folder = |rel: &str| site.bench.path(rel).display().to_string();
    let (host, tmp, cache) = (folder("host"), folder("tmp"), folder("cache"));
    let key = folder("ssh/upload");
    let env = [
        ("FAKE_GH_DIR", host.as_str()),
        ("TMPDIR", tmp.as_str()),
        ("XDG_CACHE_HOME", cache.as_str()),
        (KEY_VARIABLE, key.as_str()),
    ];
    let command = site.publish_args("0.28.0");
    let script = "\"$@\"; echo \"code $?\"; echo end";
    let mut args = vec!["-c", script, "sh", env!("CARGO_BIN_EXE_sign-under-test")];
    args.extend(command.iter().map(String::as_str));
    for (answer, files) in [("n", &[][..]), ("y", &FILES[..])] {
        let mut pty = Pty::start(&home, Path::new("/bin/sh"), &args, &env);
        pty.wait("Enter passphrase for key");
        pty.wait_echo_off();
        pty.send("a passphrase of its own\r");
        let frame = pty.wait(&format!("Move {HOST} to 0.28.0? [y/N] "));
        assert!(
            frame.contains("An address that this version does not have stays as it is."),
            "{frame}"
        );
        assert!(
            frame.contains("/ui/box-0.14/: the build holds box_api"),
            "{frame}"
        );
        assert_eq!(site.files(), [""; 0], "nothing changes before the answer");
        pty.send(answer);
        pty.send("\r");
        let end = pty.wait("end\r\n");
        assert!(end.contains("code 0\r\n"), "{end}");
        assert_eq!(site.files(), files, "after {answer}: {end}");
    }
}

#[test]
fn a_beta_does_not_move_the_site() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0-beta.1", 1, &Build::new("0.28.0-beta.1"));
    let run = site.sign("0.28.0-beta.1", &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    assert!(
        run.stderr
            .contains("A beta release does not move the site."),
        "{}",
        run.stderr
    );
    assert_eq!(site.files(), [""; 0]);
}

#[test]
fn a_draft_does_not_reach_the_site() {
    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    let run = site.web_publish("0.28.0", &[]);
    assert!(!run.ok);
    assert!(run.stderr.contains("v0.28.0 is a draft"), "{}", run.stderr);
    assert_eq!(site.files(), [""; 0]);
}

#[test]
fn a_web_build_that_is_not_what_it_says_is_refused() {
    let Some(site) = Site::new() else { return };
    let good = Build::new("0.28.0");
    site.draft("0.28.0", 1, &good);
    assert!(site.bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    let changed = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut manifest = good.manifest();
        change(&mut manifest);
        good.pack_with(&manifest, &[])
    };
    let moved = |path: &str| {
        let mut build = Build::new("0.28.0");
        path.clone_into(&mut build.files[2].path);
        build
    };
    let mut twin = Build::new("0.28.0");
    twin.files[2].twins = true;
    let cases = [
        (
            "another version",
            changed(&|m| m["version"] = json!("0.27.0")),
            "of version 0.27.0",
        ),
        (
            "another content",
            changed(&|m| m["files"][0]["sha256"] = json!("00".repeat(32))),
            "differs",
        ),
        (
            "another size",
            changed(&|m| m["files"][1]["bytes"] = json!(1)),
            "differs",
        ),
        (
            "a file twice",
            changed(&|m| m["files"][1] = m["files"][0].clone()),
            "missing or named twice",
        ),
        (
            "an unnamed file",
            good.pack_with(&good.manifest(), &[("app/0.28.0/x.js", b"x")]),
            "is not in the build's",
        ),
        (
            "another place",
            moved("other.html").pack(),
            "neither in the version's folder",
        ),
        (
            "another version's folder",
            moved("app/0.27.0/app.js").pack(),
            "neither in the version's folder",
        ),
        (
            "a way out",
            changed(&|m| m["files"][0]["path"] = json!("app/0.28.0/../../x")),
            "no plain path",
        ),
        ("a twin of the start page", twin.pack(), "a compressed twin"),
        (
            "a link",
            good.pack_with_link("index.html", "/etc/passwd"),
            "archive is refused",
        ),
        ("no archive", b"text".to_vec(), "archive is refused"),
    ];
    for (what, archive, why) in cases {
        site.add_web("0.28.0", &archive);
        let run = site.web_publish("0.28.0", &[]);
        assert!(!run.ok, "{what} is refused");
        assert!(run.stderr.contains(why), "{what}: {}", run.stderr);
    }
    site.add_web("0.28.0", &good.pack());
    site.bench
        .host_says("bad-attestations", &web_name("0.28.0"));
    assert!(
        !site.web_publish("0.28.0", &[]).ok,
        "a build without its attestation is refused"
    );
    assert_eq!(site.files(), [""; 0], "none of them reached the site");
}

/// 0.28.0 signed and published, its site not touched yet.
fn published() -> Option<Site> {
    let site = Site::new()?;
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    let run = site.bench.sign("0.28.0", "release", PASSPHRASE, &[]);
    assert!(run.ok, "sign: {}", run.stderr);
    Some(site)
}

fn assert_refused(site: &Site, why: &str) {
    let run = site.web_publish("0.28.0", &[]);
    assert!(!run.ok, "refused: {}", run.stderr);
    assert!(run.stderr.contains(why), "{why:?} in {}", run.stderr);
    assert_eq!(site.files(), [""; 0], "nothing reached the site");
}

#[test]
fn only_a_build_of_the_commit_the_signed_manifest_names_reaches_the_site() {
    let other = format!("{} 0123abc", web_name("0.28.0"));
    let Some(site) = published() else { return };
    site.bench.host_says("built-from", &other);
    assert_refused(&site, "expected SourceRepositoryDigest to be ef34aa0");
    site.bench
        .host_says("built-from", &format!("{} ef34aa0", web_name("0.28.0")));
    let run = site.web_publish("0.28.0", &[]);
    assert!(run.ok, "the signed commit's build: {}", run.stderr);
    assert_eq!(site.files(), FILES);

    let Some(site) = Site::new() else { return };
    site.draft("0.28.0", 1, &Build::new("0.28.0"));
    site.bench.host_says("built-from", &other);
    let run = site.sign("0.28.0", &[]);
    assert!(run.ok, "the release is good: {}", run.stderr);
    assert!(
        run.stderr.contains("Only the site is not updated."),
        "{}",
        run.stderr
    );
    assert_eq!(site.files(), [""; 0]);
}

#[test]
fn a_release_without_a_good_signature_does_not_reach_the_site() {
    let Some(site) = published() else { return };
    let manifest = site.bench.asset("v0.28.0", "stable.json");
    let mut text = fs::read_to_string(&manifest).expect("the manifest");
    text.push(' ');
    fs::write(&manifest, text).expect("another manifest");
    assert_refused(&site, "the published manifest is refused");
    fs::remove_file(site.bench.asset("v0.28.0", "stable.json.minisig")).expect("the signature");
    assert_refused(&site, "is published but has no signed manifest");
}

#[test]
fn a_server_with_an_unknown_or_changed_key_ends_the_step() {
    let Some(site) = published() else { return };
    let config = site.bench.path("ssh/config");
    let lax = fs::read_to_string(&config).expect("the config") + "  StrictHostKeyChecking no\n";
    fs::write(&config, lax).expect("a config that lets every server in");
    let known = site.bench.path("ssh/known");
    let right = fs::read_to_string(&known).expect("the known key");
    let other = fs::read_to_string(site.bench.path("ssh/upload.pub")).expect("another key");
    for keys in [String::new(), format!("{HOST} {other}")] {
        fs::write(&known, &keys).expect("the known keys");
        assert_refused(&site, "Host key verification failed");
        let after = fs::read_to_string(&known).expect("the known keys");
        assert_eq!(after, keys, "no key is learned");
    }
    fs::write(&known, right).expect("the known key");
    let run = site.web_publish("0.28.0", &[]);
    assert!(run.ok, "the known server: {}", run.stderr);
}

#[test]
fn the_upload_key_stays_out_of_the_agent() {
    let Some(mut site) = published() else { return };
    let config = site.bench.path("ssh/config");
    let adds = fs::read_to_string(&config).expect("the config") + "  AddKeysToAgent yes\n";
    fs::write(&config, adds).expect("a config that fills the agent");
    let agent = Agent::start(&site.bench.path("ssh/agent"));
    site.bench.env.push(("SSH_AUTH_SOCK", agent.socket.clone()));
    let run = site.web_publish("0.28.0", &[]);
    assert!(run.ok, "{}", run.stderr);
    assert!(agent.is_empty(), "the agent holds no key");
}

#[test]
fn what_the_key_variable_holds_is_never_said() {
    let Some(mut site) = published() else { return };
    site.bench.env = vec![(KEY_VARIABLE, "the text of a key".into())];
    let run = site.web_publish("0.28.0", &[]);
    assert!(!run.ok);
    assert!(run.stderr.contains(KEY_VARIABLE), "{}", run.stderr);
    assert!(!run.stderr.contains("the text of a key"), "{}", run.stderr);
}
