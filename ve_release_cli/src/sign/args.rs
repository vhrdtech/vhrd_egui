//! `ve-release sign`'s arguments. No password and no key is ever one of them.

use std::path::PathBuf;

use ve_release::manifest::Version;

use super::web::args::SiteArgs;

/// `ve-release sign`'s arguments.
#[derive(clap::Args)]
pub(crate) struct SignArgs {
    /// The app the manifest is for
    #[arg(long)]
    pub(crate) app: String,
    /// The GitHub repository, OWNER/NAME
    #[arg(long)]
    pub(crate) repo: String,
    /// The release's version; its tag is vVERSION, a -beta.N version goes to the beta channel
    #[arg(long, value_parser = parse_version)]
    pub(crate) version: Version,
    /// The folder with release.pub and backup.pub, the public keys the app embeds
    #[arg(long)]
    pub(crate) keys: PathBuf,
    #[command(flatten)]
    pub(crate) key: KeyArgs,
    /// The release workflow's file in .github/workflows, which made the attestations
    #[arg(long, default_value = "release.yml")]
    pub(crate) workflow: String,
    /// Wait for the workflow run that builds the draft before signing
    #[arg(long)]
    pub(crate) wait: bool,
    #[command(flatten)]
    pub(crate) site: SiteArgs,
    #[command(flatten)]
    pub(crate) end: EndArgs,
    /// The gh command
    #[arg(long, default_value = "gh")]
    pub(crate) gh: PathBuf,
}

/// Where the secret key and its passphrase come from: a file, a pipe or a KeePassXC database, exactly one.
#[derive(clap::Args)]
#[group(skip)]
#[command(group = clap::ArgGroup::new("key-source")
    .required(true)
    .args(["secret_key", "key_database", "key_database_env"]))]
pub(crate) struct KeyArgs {
    /// The minisign secret key file (minisign -G), encrypted with a passphrase; `-` reads it from stdin
    #[arg(long, value_name = "FILE")]
    pub(crate) secret_key: Option<PathBuf>,
    /// The KeePassXC database that has the secret key file attached to an entry; read with keepassxc-cli
    #[arg(
        long,
        value_name = "FILE",
        requires = "key_entry",
        requires = "key_attachment"
    )]
    pub(crate) key_database: Option<PathBuf>,
    /// The environment variable that holds the path of the KeePassXC database
    #[arg(
        long,
        value_name = "VARIABLE",
        requires = "key_entry",
        requires = "key_attachment"
    )]
    pub(crate) key_database_env: Option<String>,
    /// The database's entry with the key, GROUP/ENTRY for one in a group
    #[arg(long, value_name = "ENTRY", conflicts_with = "secret_key")]
    pub(crate) key_entry: Option<String>,
    /// The name of the key file attached to the entry
    #[arg(long, value_name = "NAME", conflicts_with = "secret_key")]
    pub(crate) key_attachment: Option<String>,
    /// The keepassxc-cli command
    #[arg(long, value_name = "PROGRAM", default_value = "keepassxc-cli")]
    pub(crate) keepassxc_cli: PathBuf,
    /// Read the passphrase of --secret-key from the first line of stdin instead of the terminal
    #[arg(long, conflicts_with_all = ["key_database", "key_database_env"])]
    pub(crate) passphrase_stdin: bool,
}

/// How the run ends: with a question, unless one of these is given.
#[derive(clap::Args)]
pub(crate) struct EndArgs {
    /// Publish without asking, for scripts
    #[arg(long, conflicts_with = "dry_run")]
    pub(crate) yes: bool,
    /// Do everything up to the first change, say what would change, and upload and publish nothing
    #[arg(long)]
    pub(crate) dry_run: bool,
}

pub(crate) fn parse_version(s: &str) -> Result<Version, String> {
    s.parse().map_err(|e: semver::Error| e.to_string())
}
