//! `ve-release`: the owner's release-signing CLI (CHR-52). `ve-release manifest` writes a release's unsigned
//! manifest from its built packages, each named `TARGET=FILE`: a build's size and SHA-256, streamed rather than
//! read whole, and its download URL, the base URL and the file's own name. `ve-release sign` joins later.

mod hash;
mod manifest;

use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};

use crate::manifest::ManifestArgs;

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
}

fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    let result = match &args.command {
        Command::Manifest(a) => manifest::manifest(a),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
