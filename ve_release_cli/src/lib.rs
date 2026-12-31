//! `ve-release`: the owner's release CLI. `ve-release manifest` (CHR-52) writes a release's unsigned manifest
//! from its built packages, each named `TARGET=FILE`: a build's size and SHA-256, streamed rather than read whole,
//! and its download URL, the base URL and the file's own name. `ve-release sign` (CHR-56) checks a draft release's
//! attestations and checksums, signs its manifest with the owner's minisign key, and publishes it. `ve-release attach`
//! (CHR-74) signs a channel's published manifest anew with other texts for the app.
//!
//! The library holds the whole command, so a test crate can build the same binary beside its fakes.

mod attach;
mod hash;
mod manifest;
mod sign;

use std::error::Error;
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use vc_ui::{ColorFlag, Paint};

use crate::manifest::ManifestArgs;
use crate::sign::{AttachArgs, Ended, SignArgs, Signing, WebPublishArgs};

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
    /// Put texts for the app into a channel's published manifest: its next serial, signed anew, for the same release
    #[command(
        after_help = "Example:\n  ve-release attach --app scopewright --repo owner/scopewright --channel stable \\\n    \
                      --keys deploy/release-keys --secret-key ~/keys/release.key \\\n    \
                      withdrawn=deploy/withdrawn.txt withdrawn.minisig=deploy/withdrawn.txt.minisig\n\n\
                      Apps get the texts with their next check for updates. Nothing else of the release changes."
    )]
    Attach(AttachArgs),
    /// Move a site to the web build of a published release: a newer version, or back to an older one
    #[command(
        after_help = "Examples:\n  ve-release web-publish --app scopewright --repo owner/scopewright --version 0.28.0 \\\n    \
                      --keys deploy/release-keys --web-host app.example.org --web-user upload --web-key-env APP_WEB_KEY \\\n    \
                      --web-entry index.html --web-entry 'ui/box-{api}/app.js=box_api'\n\n  \
                      With --dry-run it says what would change. With an older --version it moves the site back.\n\n\
                      A version's own files are never changed on the site. A run after a broken upload sends the rest."
    )]
    WebPublish(WebPublishArgs),
}

/// The `ve-release` command: parses the arguments, runs the subcommand and prints how it ended.
pub fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    args.color.apply();
    let result: Result<(), Box<dyn Error>> = match &args.command {
        Command::Manifest(a) => manifest::manifest(a).map_err(Into::into),
        Command::Sign(a) => sign::sign(a)
            .map(|e| say_signing(&e, a))
            .map_err(Into::into),
        Command::Attach(a) => sign::attach_published(a)
            .map(|ended| say_end(&ended))
            .map_err(Into::into),
        Command::WebPublish(a) => sign::web_publish(a)
            .map(|ended| eprintln!("{ended}"))
            .map_err(Into::into),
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

/// How the release and its site ended. A site that failed is said, with the way to do it later: the release is good.
fn say_signing(signing: &Signing, args: &SignArgs) {
    say_end(&signing.release);
    match &signing.site {
        None => {}
        Some(Ok(ended)) => eprintln!("{ended}"),
        Some(Err(e)) => {
            let paint = Paint::stderr();
            let later = args.site.web_later.clone().unwrap_or_else(|| {
                format!(
                    "ve-release web-publish --version {} with the same --web options",
                    args.version
                )
            });
            eprintln!(
                "{}\nOnly the site is not updated. The release needs nothing more.\n{}",
                vc_ui::error_line("site", e, paint),
                paint.next_hint(&format!("next: {later}"))
            );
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
