//! The entry points of a site: the few files that move from release to release, and what each needs.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use ve_release::manifest::Version;

use super::super::check::plain_name;

/// What stands for a version `X.Y` in a rule's path.
const API: &str = "{api}";

/// Which paths are entry points: one path, or one per API version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EntryRule {
    before: String,
    /// What follows `{api}`; `None` for a path without it.
    after: Option<String>,
    /// The library the build must hold at the path's API version or newer.
    library: Option<String>,
}

/// `X.Y` of an API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Api {
    major: u64,
    minor: u64,
}

impl EntryRule {
    /// Whether `path` is one of this rule's entry points, and for which API.
    fn matches(&self, path: &str) -> Option<Option<Api>> {
        let Some(after) = &self.after else {
            return (path == self.before).then_some(None);
        };
        let api = path
            .strip_prefix(&self.before)?
            .strip_suffix(after.as_str())?;
        api.parse().ok().map(Some)
    }
}

/// Whether `path` is an entry point by one of `rules`: `None` when it is none, else why it may not move to this
/// build, if it may not.
pub(crate) fn entry(
    rules: &[EntryRule],
    path: &str,
    libraries: &BTreeMap<String, Version>,
) -> Option<Result<(), String>> {
    let (rule, api) = rules
        .iter()
        .find_map(|rule| rule.matches(path).map(|api| (rule, api)))?;
    let (Some(library), Some(api)) = (&rule.library, api) else {
        return Some(Ok(()));
    };
    Some(match libraries.get(library) {
        None => Err(format!("the build does not say which {library} it holds")),
        Some(held)
            if (Api {
                major: held.major,
                minor: held.minor,
            }) < api =>
        {
            Err(format!(
                "the build holds {library} {held}, older than {api}"
            ))
        }
        Some(_) => Ok(()),
    })
}

/// The address of the entry point `path` on the site: `/` for `index.html`, `/ui/a-0.1/` for `ui/a-0.1/app.js`.
pub(crate) fn address(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((folder, _)) => format!("/{folder}/"),
        None => "/".to_owned(),
    }
}

/// Whether each part of `path` is a plain file name, so it stays below any folder it is put in.
pub(crate) fn plain_path(path: &str) -> bool {
    path.split('/').all(plain_name)
}

impl FromStr for Api {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let number = |part: &str| {
            let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            let exact = digits && (part == "0" || !part.starts_with('0'));
            exact.then(|| part.parse().ok()).flatten()
        };
        text.split_once('.')
            .and_then(|(major, minor)| {
                Some(Self {
                    major: number(major)?,
                    minor: number(minor)?,
                })
            })
            .ok_or_else(|| format!("{text} is no version X.Y"))
    }
}

impl fmt::Display for Api {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for EntryRule {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let (path, library) = match text.split_once('=') {
            Some((path, library)) => (path, Some(library)),
            None => (text, None),
        };
        // a path of the rule, with a version in it
        if !plain_path(&path.replacen(API, "0.0", 1)) {
            return Err(format!("{path} is no plain path below the site"));
        }
        let (before, after) = match path.split_once(API) {
            Some((before, after)) => (before, Some(after.to_owned())),
            None => (path, None),
        };
        if library.is_some_and(|library| library.is_empty() || after.is_none()) {
            return Err(format!("=LIBRARY needs a name, and {API} in the path"));
        }
        Ok(Self {
            before: before.to_owned(),
            after,
            library: library.map(str::to_owned),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Vec<EntryRule> {
        [
            "index.html",
            "ui/box-{api}/app.js=box_api",
            "ui/lamp-{api}/app.js",
        ]
        .map(|rule| rule.parse().expect("a rule"))
        .to_vec()
    }

    fn holds(version: &str) -> BTreeMap<String, Version> {
        BTreeMap::from([("box_api".to_owned(), version.parse().expect("a version"))])
    }

    #[test]
    fn an_api_newer_than_the_library_is_refused_with_the_reason() {
        let rules = rules();
        let of = |path, version| entry(&rules, path, &holds(version)).expect("an entry point");
        assert_eq!(of("ui/box-0.13/app.js", "0.13.0"), Ok(()));
        assert_eq!(
            of("ui/box-0.9/app.js", "0.13.2"),
            Ok(()),
            "numbers, not text"
        );
        assert_eq!(of("ui/box-0.13/app.js", "1.0.0"), Ok(()));
        assert_eq!(
            of("ui/box-0.14/app.js", "0.13.2"),
            Err("the build holds box_api 0.13.2, older than 0.14".to_owned())
        );
        assert_eq!(
            of("ui/lamp-7.1/app.js", "0.1.0"),
            Ok(()),
            "it needs no library"
        );
        assert!(
            entry(&rules, "ui/box-0.13/app.js", &BTreeMap::new())
                .expect("an entry point")
                .is_err(),
            "a build that names no version is not taken for a new one"
        );
    }

    #[test]
    fn only_the_rules_paths_are_entry_points() {
        for path in [
            "other.html",
            "ui/box-0.13/other.js",
            "ui/box-013/app.js",
            "ui/box-0.13.1/app.js",
            "ui/box-0.013/app.js",
            "ui/box-0.1/../app.js",
            "ui/box-/app.js",
        ] {
            assert_eq!(entry(&rules(), path, &holds("9.0.0")), None, "{path}");
        }
    }

    #[test]
    fn a_rule_that_leaves_the_site_or_needs_nothing_nameable_is_refused() {
        for rule in [
            "../index.html",
            "/index.html",
            "",
            "a b",
            "index.html=lib",
            "ui/x-{api}/a.js=",
        ] {
            assert!(rule.parse::<EntryRule>().is_err(), "{rule}");
        }
    }

    #[test]
    fn an_entry_point_is_named_by_its_address() {
        assert_eq!(address("index.html"), "/");
        assert_eq!(address("ui/box-0.13/app.js"), "/ui/box-0.13/");
    }
}
