//! `ve-release sign` with a person at the terminal: the passwords and the answer typed in a pty.

use std::path::Path;

use vc_test::{Pty, Scratch};
use ve_release::manifest::Channel;

use crate::attach::attach_args;
use crate::harness::{ATTACHMENT, Bench, DATABASE_PASSWORD, ENTRY, PASSPHRASE, Run, called};

const DATABASE_VARIABLE: &str = "APP_RELEASE_KDBX";
const PUBLISH: &str = "Publish v0.28.0? [y/N] ";

/// A signing run in a pty, with all it wrote.
struct Typed<'a> {
    bench: &'a Bench,
    pty: Pty,
    seen: String,
    _home: Scratch,
}

impl<'a> Typed<'a> {
    /// Starts a run for 0.28.0 with `extra` arguments; `stdin` is a file it gets as a pipe.
    fn start(bench: &'a Bench, extra: &[&str], stdin: Option<&Path>) -> Self {
        Self::command(bench, &bench.sign_args("0.28.0"), extra, stdin)
    }

    /// Starts `ve-release` with `command` and `extra` arguments.
    fn command(bench: &'a Bench, command: &[String], extra: &[&str], stdin: Option<&Path>) -> Self {
        let home = Scratch::new("ve-release-typed");
        let database = bench.database().display().to_string();
        let (host, tmp) = (bench.path("host"), bench.path("tmp"));
        let cache = bench.path("cache");
        let env = [
            ("FAKE_GH_DIR", host.to_str().expect("a UTF-8 path")),
            ("TMPDIR", tmp.to_str().expect("a UTF-8 path")),
            ("XDG_CACHE_HOME", cache.to_str().expect("a UTF-8 path")),
            (DATABASE_VARIABLE, database.as_str()),
        ];
        // $0 is the file for the pipe, "$@" the command
        let script = match stdin {
            Some(_) => "cat \"$0\" | \"$@\"; echo \"code $?\"; echo end",
            None => "\"$@\"; echo \"code $?\"; echo end",
        };
        let piped = stdin.map_or("sh".to_owned(), |p| p.display().to_string());
        let mut args = vec!["-c", script, &piped, env!("CARGO_BIN_EXE_sign-under-test")];
        args.extend(command.iter().map(String::as_str));
        args.extend(extra);
        let pty = Pty::start(&home, Path::new("/bin/sh"), &args, &env);
        Self {
            bench,
            pty,
            seen: String::new(),
            _home: home,
        }
    }

    /// With the key in the stand-in database.
    fn database(bench: &'a Bench, extra: &[&str]) -> Self {
        let mut args = vec!["--key-database-env", DATABASE_VARIABLE];
        args.extend(["--key-entry", ENTRY, "--key-attachment", ATTACHMENT]);
        args.extend(["--keepassxc-cli", env!("CARGO_BIN_EXE_fake-keepassxc")]);
        args.extend(extra);
        Self::start(bench, &args, None)
    }

    fn wait(&mut self, marker: &str) -> String {
        let got = self.pty.wait(marker);
        self.seen += &got;
        got
    }

    /// Types `password` at `prompt` and sees a star for each character.
    fn password(&mut self, prompt: &str, password: &str) {
        self.wait(prompt);
        self.pty.wait_echo_off();
        self.pty.send(password);
        let stars = "*".repeat(password.chars().count());
        assert_eq!(self.wait(&stars), stars, "only stars show");
        self.pty.send("\r");
    }

    /// The right passwords, up to the question.
    fn passwords(&mut self) {
        self.password("Database password: ", DATABASE_PASSWORD);
        self.password("Key password: ", PASSPHRASE);
    }

    fn answer(&mut self, question: &str, answer: &str) {
        self.wait(question);
        self.pty.send(answer);
        self.pty.send("\r");
    }

    /// The end of the run; no secret is in what it wrote or left.
    fn end(mut self) -> Run {
        let end = self.wait("end\r\n");
        self.bench.assert_no_secret(&self.seen, "the terminal");
        self.bench.assert_no_secret_left();
        Run {
            ok: end.contains("code 0\r\n"),
            stderr: self.seen,
            stdout: String::new(),
        }
    }
}

/// Asserts the draft of 0.28.0 is as the workflow left it.
fn untouched(bench: &Bench) {
    assert_eq!(bench.state("v0.28.0")["isDraft"], true);
    assert!(
        !bench
            .assets("v0.28.0")
            .contains(&"stable.json.minisig".to_owned())
    );
    let calls = bench.calls();
    for write in ["release upload", "release edit", "release create"] {
        assert!(!called(&calls, write), "{write}:\n{calls}");
    }
}

#[test]
fn a_key_from_the_database_signs_and_a_yes_publishes() {
    let bench = Bench::new();
    bench.draft("0.28.0", 41);
    let hash = bench.sha256("v0.28.0", "stable.json");
    let mut run = Typed::database(&bench, &["--wait"]);
    let first = run.wait("Database password: ");
    // a frame with what is signed comes before the first password, the checks before the frame
    let frame = first.find("Your turn: the password of the KeePassXC database");
    let checked = first.find("Checksums and manifest match the packages; serial 41");
    assert!(checked.is_some() && checked < frame, "{first}");
    assert!(first.contains("\x1b[33m"), "the frame is yellow: {first}");
    for fact in ["v0.28.0", "owner/app", "stable.json", &hash, ENTRY] {
        assert!(
            first[frame.expect("a frame")..].contains(fact),
            "{fact}: {first}"
        );
    }
    run.pty.wait_echo_off();
    run.pty.send("wrong one\r");
    run.wait("Wrong password for the KeePassXC database");
    run.wait("Try again, 2 tries left.");
    run.passwords();
    let question = run.wait(PUBLISH);
    assert!(
        question.contains("Your turn: publish v0.28.0?"),
        "{question}"
    );
    assert!(question.contains(&hash), "{question}");
    assert_eq!(
        bench.state("v0.28.0")["isDraft"],
        true,
        "nothing before the yes"
    );
    run.pty.send("y\r");
    run.wait("Published v0.28.0");
    let run = run.end();
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(bench.state("v0.28.0")["isDraft"], false);
    let verified = bench.check("manifest", Channel::Stable, None);
    assert_eq!(verified.manifest().serial, 41);
}

#[test]
fn a_no_ends_well_and_leaves_the_draft() {
    for answer in ["", "n", "yep"] {
        let bench = Bench::new();
        bench.draft("0.28.0", 1);
        let mut run = Typed::database(&bench, &[]);
        run.passwords();
        run.answer(PUBLISH, answer);
        let run = run.end();
        assert!(run.ok, "{answer:?}: {}", run.stderr);
        assert!(run.stderr.contains("Not published."), "{}", run.stderr);
        // how to go on, ready to copy
        let again = format!("--key-entry '{ENTRY}'");
        assert!(run.stderr.contains(&again), "{}", run.stderr);
        untouched(&bench);
    }
}

#[test]
fn three_wrong_key_passwords_end_it() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let mut run = Typed::database(&bench, &["--yes"]);
    run.password("Database password: ", DATABASE_PASSWORD);
    for _ in 0..3 {
        run.password("Key password: ", "wrong one");
    }
    let run = run.end();
    assert!(!run.ok, "{}", run.stderr);
    assert!(
        run.stderr.contains("Key password: wrong 3 times"),
        "{}",
        run.stderr
    );
    untouched(&bench);
}

#[test]
fn a_missing_entry_or_attachment_is_named() {
    for (flag, why) in [
        ("--key-entry", "has no entry \"Other\""),
        ("--key-attachment", "has no attachment \"Other\""),
    ] {
        let bench = Bench::new();
        bench.draft("0.28.0", 1);
        let database = bench.database().display().to_string();
        let mut args = vec!["--key-database", database.as_str()];
        args.extend(["--keepassxc-cli", env!("CARGO_BIN_EXE_fake-keepassxc")]);
        for (name, value) in [("--key-entry", ENTRY), ("--key-attachment", ATTACHMENT)] {
            args.extend([name, if name == flag { "Other" } else { value }]);
        }
        let mut run = Typed::start(&bench, &args, None);
        run.password("Database password: ", DATABASE_PASSWORD);
        let run = run.end();
        assert!(!run.ok, "{}", run.stderr);
        assert!(run.stderr.contains(why), "{}", run.stderr);
        untouched(&bench);
    }
}

#[test]
fn a_key_from_a_pipe_leaves_the_typing_to_the_terminal() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let key = bench.secret_key("release");
    let mut run = Typed::start(&bench, &["--secret-key", "-"], Some(&key));
    let frame = run.wait("Your turn: the password of the signing key");
    assert!(!frame.contains("KeePassXC"), "{frame}");
    run.password("Key password: ", PASSPHRASE);
    run.answer(PUBLISH, "yes");
    let run = run.end();
    assert!(run.ok, "{}", run.stderr);
    assert_eq!(bench.state("v0.28.0")["isDraft"], false);
}

#[test]
fn a_dry_run_asks_for_the_passwords_and_not_to_publish() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let mut run = Typed::database(&bench, &["--dry-run"]);
    run.passwords();
    let run = run.end();
    assert!(run.ok, "{}", run.stderr);
    assert!(run.stderr.contains("Dry run"), "{}", run.stderr);
    assert!(!run.stderr.contains(PUBLISH), "{}", run.stderr);
    untouched(&bench);
}

#[test]
fn a_release_signed_before_says_so_and_asks_nothing() {
    let bench = Bench::new();
    bench.draft("0.28.0", 7);
    assert!(bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    let uploads = |calls: &str| calls.matches("release upload").count();
    let before = uploads(&bench.calls());
    let again = Typed::database(&bench, &[]).end();
    assert!(again.ok, "{}", again.stderr);
    let says =
        "v0.28.0 is signed and published already, and the stable channel is at it. Nothing to do.";
    assert!(again.stderr.contains(says), "{}", again.stderr);
    assert!(!again.stderr.contains("[y/N]"), "{}", again.stderr);
    assert!(!again.stderr.contains("password"), "{}", again.stderr);
    assert_eq!(uploads(&bench.calls()), before, "nothing uploaded again");
}

#[test]
fn a_resumed_release_asks_for_no_password() {
    let bench = Bench::new();
    bench.draft("0.28.0", 7);
    assert!(bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    // as if the run had stopped between the publish and the manifest release
    std::fs::remove_dir_all(bench.release_dir("manifest"))
        .expect("the manifest release is removed");
    let question = "Move the stable channel to v0.28.0? [y/N] ";
    let mut no = Typed::database(&bench, &[]);
    no.answer(question, "n");
    let no = no.end();
    assert!(no.ok, "{}", no.stderr);
    assert!(!no.stderr.contains("password"), "{}", no.stderr);
    assert!(!bench.release_dir("manifest").exists());
    let mut yes = Typed::database(&bench, &[]);
    yes.answer(question, "y");
    let yes = yes.end();
    assert!(yes.ok, "{}", yes.stderr);
    assert_eq!(
        bench
            .check("manifest", Channel::Stable, None)
            .manifest()
            .serial,
        7
    );
}

#[test]
fn a_download_shows_how_far_it_is() {
    let bench = Bench::new();
    bench.draft("0.28.0", 1);
    let package = Bench::package_name("0.28.0");
    bench.host_says("held-downloads", &package);
    let mut run = Typed::database(&bench, &["--dry-run"]);
    run.wait(&format!("Downloading {package}"));
    // the fake gh stops at the half of the 22 bytes
    run.wait("11 B of 22 B");
    bench.host_says("go", "");
    run.wait(&format!("Downloaded {package} (1 of 3, 22 B)"));
    run.passwords();
    let run = run.end();
    assert!(run.ok, "{}", run.stderr);
}

#[test]
fn texts_for_the_app_wait_for_a_yes() {
    let bench = Bench::new();
    bench.draft("0.28.0", 41);
    assert!(bench.sign("0.28.0", "release", PASSPHRASE, &[]).ok);
    let command = attach_args(&bench, &[("a-list", "one\n")]);
    let key = bench.secret_key("release").display().to_string();
    for (answer, serial) in [("", 41), ("y", 42)] {
        let mut run = Typed::command(&bench, &command, &["--secret-key", &key], None);
        let frame = run.wait("Key password: ");
        for fact in ["stable.json", "a-list", "the same release"] {
            assert!(frame.contains(fact), "{fact}: {frame}");
        }
        run.pty.wait_echo_off();
        run.pty.send(&format!("{PASSPHRASE}\r"));
        run.answer("Replace stable.json? [y/N] ", answer);
        let run = run.end();
        assert!(run.ok, "{}", run.stderr);
        let verified = bench.check("manifest", Channel::Stable, None);
        assert_eq!(verified.manifest().serial, serial, "answered {answer:?}");
    }
}
