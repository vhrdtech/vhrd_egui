//! `ROOT/choice.json`: what a person chose, kept between starts.
//!
//! A file of its own: a launcher or an app of an older release writes `state.toml` and `updates.json` anew without
//! the keys it does not know, and neither touches this one.

use serde::{Deserialize, Serialize};

use ve_release::manifest::Channel;

use crate::stored::Stored;

/// What a person chose about updates.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Choice {
    /// The release a person switched to; no update moves the install away from it. `None`: updates are followed.
    #[serde(default)]
    pub release: Option<String>,
    /// A person paused the download; none starts by itself.
    #[serde(default)]
    pub paused: bool,
    /// The channel the settings named when they were last read.
    #[serde(default)]
    pub channel: Option<Channel>,
    /// The person chose a channel across the line between nightly and the others, and no release of that side has
    /// proved itself here yet. Only then does an update cross it.
    #[serde(default)]
    pub moves: bool,
}

impl Stored for Choice {
    const FILE: &'static str = "choice.json";
    const REPLACEABLE: bool = true;
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_malformed_choice_is_an_error_until_the_person_chooses_again() {
        let root = tempfile::tempdir().expect("a scratch root");
        assert_eq!(
            Choice::read(root.path()).expect("none yet"),
            Choice::default()
        );
        fs::write(root.path().join(Choice::FILE), b"{ not json").expect("a broken choice");
        assert!(Choice::read(root.path()).is_err());
        Choice::update(root.path(), |c| c.release = Some("a".to_owned())).expect("written");
        let kept = Choice::read(root.path()).expect("read");
        assert_eq!(kept.release.as_deref(), Some("a"));
    }
}
