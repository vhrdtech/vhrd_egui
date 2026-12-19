//! `ve-release`: the owner's release CLI. `ve-release manifest` (CHR-52) writes a release's unsigned manifest
//! from its built packages, each named `TARGET=FILE`: a build's size and SHA-256, streamed rather than read whole,
//! and its download URL, the base URL and the file's own name. `ve-release sign` (CHR-56) checks a draft release's
//! attestations and checksums, signs its manifest with the owner's minisign key, and publishes it.
//!
//! The library holds the whole command, so a test crate can build the same binary beside its fakes.

mod hash;
mod manifest;
mod sign;

use std::process::ExitCode;

use anstyle::{AnsiColor, Style};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};

use crate::manifest::ManifestArgs;
use crate::sign::SignArgs;

/// `--version`: `0.69.0 (a1b2c3d-dirty, commit 6 Dec 2026 18:20 UTC)`, stamped by `build.rs`.
const VERSION_TEXT: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("GIT_SHA"),
    ", commit ",
    env!("BUILD_TIME"),
    ")"
);

const STEP: Style = AnsiColor::Cyan.on_default().bold();
const ERROR: Style = AnsiColor::Red.on_default().bold();

#[derive(Parser)]
#[command(
    name = "ve-release",
    version = VERSION_TEXT,
    about = "Writes and signs a native app's release manifest",
    after_help = "Completion: source <(COMPLETE=bash ve-release)"
)]
struct Args {
    /// When to colour the output
    #[arg(long, value_enum, default_value_t = Color::Auto, global = true)]
    color: Color,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Color {
    /// When the output is a terminal and NO_COLOR is not set
    Auto,
    Always,
    Never,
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
        after_help = "Example:\n  keepassxc-cli show -s -a Password ~/keys.kdbx release | \\\n    \
                      ve-release sign --app scopewright --repo owner/scopewright --version 0.28.0 \\\n    \
                      --keys deploy/release-keys --secret-key ~/keys/release.key --passphrase-stdin --wait"
    )]
    Sign(SignArgs),
}

/// The `ve-release` command: parses the arguments, runs the subcommand and prints its progress and error.
pub fn main() -> ExitCode {
    clap_complete::CompleteEnv::with_factory(Args::command).complete();
    let args = Args::parse();
    match args.color {
        Color::Auto => {}
        Color::Always => anstream::ColorChoice::Always.write_global(),
        Color::Never => anstream::ColorChoice::Never.write_global(),
    }
    let result = match &args.command {
        Command::Manifest(a) => manifest::manifest(a).map_err(|e| e.to_string()),
        Command::Sign(a) => sign::sign(a, &mut |step| {
            anstream::eprintln!("{STEP}sign:{STEP:#} {step}")
        })
        .map_err(|e| e.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            anstream::eprintln!("{ERROR}error:{ERROR:#} {e}");
            ExitCode::FAILURE
        }
    }
}
