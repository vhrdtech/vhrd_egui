//! `ve-release`: the owner's release CLI. `ve-release manifest` (CHR-52) writes a release's unsigned manifest
//! from its built packages, each named `TARGET=FILE`: a build's size and SHA-256, streamed rather than read whole,
//! and its download URL, the base URL and the file's own name. `ve-release sign` (CHR-56) checks a draft release's
//! attestations and checksums, signs its manifest with the owner's minisign key, and publishes it.
//!
//! The library holds the whole command, so a test crate can build the same binary beside its fakes.

mod hash;
mod manifest;
mod sign;

use std::error::Error;
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use vc_ui::{ColorFlag, Paint};

use crate::manifest::ManifestArgs;
use crate::sign::{Ended, SignArgs};

/// `--version`: `0.69.0 (a1b2c3d-dirty, commit 6 Dec 2026 18:20 UTC)`, stamped by `build.rs`.
const VERSION_TEXT: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("GIT_SHA"),
    ", commit ",
    env!("BUILD_TIME"),
    ")"
);

#[derive(Parser)]
#[command(
    name = "ve-release",
    version = VERSION_TEXT,
    about = "Writes and signs a native app's release manifest",
    after_help = "Completion: source <(COMPLETE=bash ve-release)"
)]
struct Args {
    #[command(flatten)]
    color: ColorFlag,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write a release's unsigned manifest from its built packages
    #[command(
        after_help = "Example:\n  ve-release manifest --app scopewright --channel stable --version 0.28.0 \\\n    \
                      --commit ef34aa0 --serial 41 --base-url https://example.org/dl --out stable.json \\\n    \
                      x86_64-unknown-linux-gnu=scopewright-0.28.0-x86_64.tar.gz"
    )]
    Manifest(ManifestArgs),
    /// Check a draft release, sign its manifest with a minisign key, publish it and move the channel's manifest
    #[command(
        after_help = "Examples:\n  The key is attached to an entry of the KeePassXC database in $RELEASE_KDBX:\n    \
                      ve-release sign --app scopewright --repo owner/scopewright --version 0.28.0 \\\n      \
                      --keys deploy/release-keys --key-database-env RELEASE_KDBX \\\n      \
                      --key-entry \"Scopewright signing key\" --key-attachment scopewright.key --wait\n\n  \
                      The key is a file:\n    \
                      ve-release sign --app scopewright --repo owner/scopewright --version 0.28.0 \\\n      \
                      --keys deploy/release-keys --secret-key ~/keys/release.key\n\n\
                      Finished downloads stay in the user's cache folder, ve-release/OWNER/NAME/TAG, for the next \
                      run.\nThey are deleted once the release is published."
    )]
    Sign(SignArgs),
}

/// The `ve-release` command: parses the arguments, runs the subcommand and prints how it ended.
pub fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    args.color.apply();
    let result: Result<(), Box<dyn Error>> = match &args.command {
        Command::Manifest(a) => manifest::manifest(a).map_err(Into::into),
        Command::Sign(a) => sign::sign(a).map(|e| say_end(&e)).map_err(Into::into),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!(
                "{}",
                vc_ui::error_line("ve-release", e.as_ref(), Paint::stderr())
            );
            ExitCode::FAILURE
        }
    }
}

/// What the steps of `ve-release sign` have not said yet.
fn say_end(ended: &Ended) {
    match ended {
        Ended::Published => {}
        Ended::Already(done) => eprintln!("{done}"),
        Ended::DryRun => eprintln!("Dry run: nothing uploaded or published."),
        Ended::Declined(left) => {
            // no argument is a secret
            let words: Vec<String> = std::env::args_os()
                .map(|a| shell_word(&a.to_string_lossy()))
                .collect();
            let next = format!("next: to go on later, {}", words.join(" "));
            eprintln!("{left}\n{}", Paint::stderr().next_hint(&next));
        }
    }
}

/// `word` as one word of a shell line.
fn shell_word(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+=:@%,".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_are_sound() {
        Args::command().debug_assert();
    }

    #[test]
    fn a_word_with_a_space_or_quote_is_quoted() {
        assert_eq!(shell_word("--key-entry"), "--key-entry");
        assert_eq!(shell_word("App signing key"), "'App signing key'");
        assert_eq!(shell_word("it's"), r"'it'\''s'");
        assert_eq!(shell_word(""), "''");
    }
}
