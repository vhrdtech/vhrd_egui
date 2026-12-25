//! The arguments that name the site of the web build, shared by `ve-release sign` and `ve-release web-publish`.

use std::path::PathBuf;

use ve_release::manifest::Version;

use super::super::args::{EndArgs, parse_version};
use super::entry::EntryRule;

/// The site the web build goes to. None of it is secret: the upload key is named by a variable or the ssh config.
#[derive(clap::Args)]
pub(crate) struct SiteArgs {
    /// Publish the release's web build to the site on this host, over ssh
    #[arg(long, value_name = "HOST", value_parser = plain_word, requires = "web_user", requires = "web_entry")]
    pub(crate) web_host: Option<String>,
    /// The ssh port; without it the ssh config's, else 22
    #[arg(long, value_name = "PORT", requires = "web_host")]
    pub(crate) web_port: Option<u16>,
    /// The upload user on the host
    #[arg(long, value_name = "USER", value_parser = plain_word, requires = "web_host")]
    pub(crate) web_user: Option<String>,
    /// The site's folder as the upload user sees it; `.` where the server fixes the folder
    #[arg(long, value_name = "FOLDER", value_parser = plain_folder, default_value = ".")]
    pub(crate) web_folder: String,
    /// A file that moves to the release last, such as index.html; `{api}` stands for a version X.Y in its path.
    /// With =LIBRARY it moves only when the build holds that library at X.Y or newer. Repeat it for each
    #[arg(long, value_name = "PATH[=LIBRARY]", requires = "web_host")]
    pub(crate) web_entry: Vec<EntryRule>,
    /// The environment variable that holds the path of the upload key; where it is not set, the ssh config names it
    #[arg(long, value_name = "VARIABLE", requires = "web_host")]
    pub(crate) web_key_env: Option<String>,
    /// The command to name for publishing the web build later
    #[arg(long, value_name = "COMMAND", requires = "web_host")]
    pub(crate) web_later: Option<String>,
    /// The ssh command
    #[arg(long, value_name = "PROGRAM", default_value = "ssh")]
    pub(crate) web_ssh: PathBuf,
    /// The rsync command
    #[arg(long, value_name = "PROGRAM", default_value = "rsync")]
    pub(crate) web_rsync: PathBuf,
}

/// `ve-release web-publish`'s arguments.
#[derive(clap::Args)]
#[command(mut_arg("web_host", |arg| arg.required(true)))]
pub(crate) struct WebPublishArgs {
    /// The app; its web build is the asset APP-VERSION-web.tar.gz of the release
    #[arg(long)]
    pub(crate) app: String,
    /// The GitHub repository, OWNER/NAME
    #[arg(long)]
    pub(crate) repo: String,
    /// The folder with release.pub and backup.pub: the release must be signed with one of them
    #[arg(long)]
    pub(crate) keys: PathBuf,
    /// The published version the site goes to, a newer or an older one
    #[arg(long, value_parser = parse_version)]
    pub(crate) version: Version,
    /// The release workflow's file in .github/workflows, which made the attestations
    #[arg(long, default_value = "release.yml")]
    pub(crate) workflow: String,
    #[command(flatten)]
    pub(crate) site: SiteArgs,
    #[command(flatten)]
    pub(crate) end: EndArgs,
    /// The gh command
    #[arg(long, default_value = "gh")]
    pub(crate) gh: PathBuf,
}

/// A host or user name: no option, no second word.
fn plain_word(word: &str) -> Result<String, String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_');
    if word.is_empty() || word.starts_with('-') || !word.bytes().all(plain) {
        return Err("only letters, digits, `.`, `-` and `_`".to_owned());
    }
    Ok(word.to_owned())
}

fn plain_folder(folder: &str) -> Result<String, String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'/');
    if folder.is_empty() || folder.starts_with('-') || !folder.bytes().all(plain) {
        return Err("only letters, digits, `.`, `-`, `_` and `/`".to_owned());
    }
    Ok(folder.to_owned())
}
