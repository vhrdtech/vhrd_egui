//! The address of a GitHub issue that is already filled in. Nothing of a report goes into it.

use std::borrow::Cow;
use std::{error, fmt};

use crate::code;
use crate::limits::ISSUE_ADDRESS_BYTES_MAX;

/// Most bytes of the title in the address, encoded.
const TITLE_ENCODED_MAX: usize = 1 << 10;

/// Most bytes of the versions in the address, encoded.
const VERSIONS_ENCODED_MAX: usize = 1 << 10;

/// Most bytes of a GitHub owner or repository name, each.
const REPO_NAME_BYTES_MAX: usize = 100;

/// What stands where text was cut off.
const CUT: &str = " [... cut]";

/// A public issue as its writer typed it, and the versions they run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Issue<'a> {
    /// The title.
    pub title: &'a str,
    /// The text.
    pub text: &'a str,
    /// Names and versions, listed below the text: the app, its commit, the system.
    pub versions: &'a [(&'a str, &'a str)],
}

/// The repository is not `OWNER/NAME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepoError;

impl Issue<'_> {
    /// The address that opens this issue in `repo`, `OWNER/NAME` on GitHub, for the person to look at and post.
    ///
    /// At most [`ISSUE_ADDRESS_BYTES_MAX`] long: a title, versions or text that do not fit end in `[... cut]`.
    pub fn address(&self, repo: &str) -> Result<String, RepoError> {
        let named = |name: &str| {
            !name.is_empty()
                && name.len() <= REPO_NAME_BYTES_MAX
                && !matches!(name, "." | "..")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        if !repo
            .split_once('/')
            .is_some_and(|(owner, name)| named(owner) && named(name))
        {
            return Err(RepoError);
        }
        let versions: String = self
            .versions
            .iter()
            .map(|(name, version)| format!("\n- {}: {}", plain(name), plain(version)))
            .collect();
        let title = encoded(self.title, TITLE_ENCODED_MAX);
        let versions = if versions.is_empty() {
            versions
        } else {
            encoded(&format!("\n{versions}"), VERSIONS_ENCODED_MAX)
        };
        let start = format!("https://github.com/{repo}/issues/new?title={title}&body=");
        let left = ISSUE_ADDRESS_BYTES_MAX - start.len() - versions.len();
        let text = encoded(self.text, left);
        Ok(format!("{start}{text}{versions}"))
    }
}

const _: () = assert!(
    // the fixed letters of the address take less than 100 bytes
    ISSUE_ADDRESS_BYTES_MAX
        > 2 * REPO_NAME_BYTES_MAX + TITLE_ENCODED_MAX + VERSIONS_ENCODED_MAX + 100 + 1024,
    "the longest repository, title and versions leave room for the text"
);

/// `text` as it is when nothing in it means more to GitHub, else as code: a graphics driver may call itself anything.
fn plain(text: &str) -> Cow<'_, str> {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || " .,-+()".contains(c);
    if text.chars().all(is_plain) && !text.to_ascii_lowercase().contains("www.") {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(code(text))
    }
}

/// `text` percent-encoded in at most `bytes_max` bytes, cut between two characters with [`CUT`] at the end.
fn encoded(text: &str, bytes_max: usize) -> String {
    let mut whole = String::new();
    let mark = percent(CUT);
    let mut cut_at = 0;
    for c in text.chars() {
        whole.push_str(&percent(c.encode_utf8(&mut [0; 4])));
        if whole.len() + mark.len() <= bytes_max {
            cut_at = whole.len();
        }
        if whole.len() > bytes_max {
            whole.truncate(cut_at);
            whole.push_str(&mark);
            break;
        }
    }
    whole
}

/// `text` with every byte but the unreserved ones as `%XX`.
fn percent(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl fmt::Display for RepoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the repository is not OWNER/NAME")
    }
}

impl error::Error for RepoError {}

#[cfg(test)]
mod tests {
    use super::{Issue, RepoError};
    use crate::limits::ISSUE_ADDRESS_BYTES_MAX;

    const VERSIONS: &[(&str, &str)] = &[("app", "1.2.0 (a1b2c3d)")];

    #[test]
    fn a_short_issue_is_whole() {
        let issue = Issue {
            title: "Crash & burn",
            text: "It #1 é",
            versions: VERSIONS,
        };
        assert_eq!(
            issue.address("example/app").as_deref(),
            Ok(
                "https://github.com/example/app/issues/new?title=Crash%20%26%20burn&body=It%20%231%20%C3%A9\
                 %0A%0A-%20app%3A%201.2.0%20%28a1b2c3d%29"
            )
        );
    }

    #[test]
    fn a_version_stays_text() {
        let issue = Issue {
            title: "",
            text: "",
            versions: &[("gpu", "<!-- @ada fixes #1"), ("app", "1.2.0")],
        };
        let address = issue.address("example/app").expect("an address");
        let body = "%0A%0A-%20gpu%3A%20%60%3C%21--%20%40ada%20fixes%20%231%60%0A-%20app%3A%201.2.0";
        assert!(address.ends_with(body), "{address}");
    }

    #[test]
    fn a_long_issue_is_cut_with_a_mark_and_keeps_its_versions() {
        let long = "é ".repeat(10_000);
        let issue = Issue {
            title: &long,
            text: &long,
            versions: VERSIONS,
        };
        let address = issue.address("example/app").expect("an address");
        assert!(
            address.len() <= ISSUE_ADDRESS_BYTES_MAX,
            "{}",
            address.len()
        );
        assert!(
            address.len() > ISSUE_ADDRESS_BYTES_MAX - 32,
            "{}",
            address.len()
        );
        assert_eq!(address.matches("%5B...%20cut%5D").count(), 2);
        assert!(address.ends_with("%0A%0A-%20app%3A%201.2.0%20%28a1b2c3d%29"));
    }

    #[test]
    fn only_a_repository_is_one() {
        let issue = Issue {
            title: "",
            text: "",
            versions: &[],
        };
        for bad in [
            "", "app", "/app", "example/", "a/b/c", "a/b?x=1", "a/..", "a b/c",
        ] {
            assert_eq!(issue.address(bad), Err(RepoError), "{bad}");
        }
    }
}
