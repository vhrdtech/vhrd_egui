//! The locale check of one domain, run by the test [`locales!`](crate::locales) adds to each crate: the files on
//! disk against what is embedded, syntax, translations against English, terms and references, plural forms, and
//! English messages no `t!` uses.
//!
//! `t!` checks each lookup while the crate compiles; this checks the files as a whole. A translation that lacks
//! messages is fine: they fall back to English.
#![expect(
    clippy::disallowed_methods,
    reason = "the check runs in a crate's tests, natively, and reads its locales and src directories"
)]

mod scan;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use intl_pluralrules::{PluralCategory, PluralRuleType, PluralRules};
use unic_langid::LanguageIdentifier;
use ve_i18n_ftl::{Catalog, Part};

use crate::Domain;

/// What is wrong with a domain's files, one line each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Findings {
    /// The domain's name.
    pub domain: String,
    /// One finding per line: where, then what.
    pub lines: Vec<String>,
}

impl fmt::Display for Findings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{}: {} locale problem(s):",
            self.domain,
            self.lines.len()
        )?;
        for line in &self.lines {
            writeln!(f, "  {line}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Findings {}

/// Fails the calling test with every finding of [`domain`].
///
/// # Panics
///
/// When the domain has findings: that is the test failing.
pub fn assert_domain(domain: &Domain, manifest_dir: &str) {
    let result = self::domain(domain, Path::new(manifest_dir));
    assert!(result.is_ok(), "{}", result.err().unwrap_or_default());
}

/// Checks `domain`, whose crate's manifest is in `manifest_dir`.
///
/// # Errors
///
/// [`Findings`] listing every problem.
pub fn domain(domain: &Domain, manifest_dir: &Path) -> Result<(), Findings> {
    let mut f = Findings {
        domain: domain.name().to_owned(),
        lines: Vec::new(),
    };
    on_disk(domain, &manifest_dir.join("locales"), &mut f.lines);
    let catalogs = parse(domain, &mut f.lines);
    let defaults = default_terms();
    match catalogs.get("en") {
        None => f.lines.push("locales/en: no English files".to_owned()),
        Some(en) => {
            for (lang, catalog) in &catalogs {
                if lang != "en" {
                    against_english(lang, catalog, en, &mut f.lines);
                }
                references(lang, catalog, &defaults, &mut f.lines);
                plurals(lang, catalog, &mut f.lines);
            }
            unused(en, &manifest_dir.join("src"), &mut f.lines);
        }
    }
    if f.lines.is_empty() { Ok(()) } else { Err(f) }
}

/// Every `locales/<lang>/*.ftl` on disk is embedded, and nothing embedded is gone.
fn on_disk(domain: &Domain, dir: &Path, out: &mut Vec<String>) {
    let mut disk = BTreeSet::new();
    for lang in sorted_dir(dir).into_iter().filter(|p| p.is_dir()) {
        for file in sorted_dir(&lang) {
            if file.extension().is_some_and(|e| e == "ftl") {
                disk.insert((name(&lang), name(&file)));
            }
        }
    }
    let embedded: BTreeSet<(String, String)> = domain
        .sources()
        .iter()
        .map(|s| (s.lang.to_owned(), s.file.to_owned()))
        .collect();
    for (lang, file) in disk.difference(&embedded) {
        out.push(format!(
            "locales/{lang}/{file}: not embedded yet; rebuild the crate (touch the file with locales!())"
        ));
    }
    for (lang, file) in embedded.difference(&disk) {
        out.push(format!(
            "locales/{lang}/{file}: embedded but gone from disk; rebuild the crate"
        ));
    }
}

/// Each language's files as one catalog, with syntax errors, duplicates and misplaced entries reported.
fn parse(domain: &Domain, out: &mut Vec<String>) -> BTreeMap<String, Catalog> {
    let mut catalogs: BTreeMap<String, Catalog> = BTreeMap::new();
    for s in domain.sources() {
        let at = format!("locales/{}/{}", s.lang, s.file);
        if s.lang.parse::<LanguageIdentifier>().is_err() {
            out.push(format!("locales/{}: not a language tag", s.lang));
        }
        let source = ve_i18n_ftl::parse(s.text);
        for p in &source.problems {
            out.push(format!("{at}:{}: {}", p.line, p.what));
        }
        for d in &source.duplicates {
            out.push(format!("{at}: `{d}` is defined twice"));
        }
        if s.file == "terms.ftl" {
            for id in source.catalog.messages.keys() {
                out.push(format!(
                    "{at}: `{id}` is a message; terms.ftl holds terms only"
                ));
            }
        }
        for clash in catalogs
            .entry(s.lang.to_owned())
            .or_default()
            .extend(source.catalog)
        {
            out.push(format!(
                "{at}: `{clash}` is defined in another file of locales/{} too",
                s.lang
            ));
        }
    }
    catalogs
}

/// A translation has no message, attribute or variable English lacks.
fn against_english(lang: &str, catalog: &Catalog, en: &Catalog, out: &mut Vec<String>) {
    for (id, entry) in &catalog.messages {
        let Some(en_entry) = en.messages.get(id) else {
            out.push(format!("locales/{lang}: `{id}` is not in English"));
            continue;
        };
        let parts = std::iter::once(None).chain(entry.attributes.keys().map(|a| Some(a.as_str())));
        for attribute in parts {
            let shown = attribute.map_or(String::new(), |a| format!(".{a}"));
            if entry.part(attribute).is_none() {
                continue;
            }
            if en_entry.part(attribute).is_none() {
                out.push(format!("locales/{lang}: `{id}{shown}` is not in English"));
                continue;
            }
            let theirs = catalog.variables(id, attribute).unwrap_or_default();
            let ours = en.variables(id, attribute).unwrap_or_default();
            for v in theirs.difference(&ours) {
                out.push(format!(
                    "locales/{lang}: `{id}{shown}` uses ${v}, which English does not pass"
                ));
            }
        }
    }
}

/// Every term and message a pattern references exists in the same language (terms also among the defaults).
fn references(lang: &str, catalog: &Catalog, defaults: &BTreeSet<String>, out: &mut Vec<String>) {
    for (id, shown, part) in parts(catalog) {
        for term in &part.terms {
            if !catalog.terms.contains_key(term) && !defaults.contains(term) {
                out.push(format!(
                    "locales/{lang}: `{id}{shown}` uses the term -{term}, which neither the crate nor ve_i18n defines"
                ));
            }
        }
        for (m, a) in &part.messages {
            if catalog.part(m, a.as_deref()).is_none() {
                let a = a.as_deref().map_or(String::new(), |a| format!(".{a}"));
                out.push(format!(
                    "locales/{lang}: `{id}{shown}` references `{m}{a}`, which locales/{lang} lacks"
                ));
            }
        }
    }
}

/// A plural selector has a variant for every plural category whole numbers reach in its language.
fn plurals(lang: &str, catalog: &Catalog, out: &mut Vec<String>) {
    let Some(needed) = integer_categories(lang) else {
        out.push(format!("locales/{lang}: no plural rules for this language"));
        return;
    };
    for (id, shown, part) in parts(catalog) {
        for select in part.selects.iter().filter(|s| s.is_plural()) {
            let missing: Vec<String> = needed
                .iter()
                .filter(|c| !select.keys.contains(**c))
                .map(|c| format!("[{c}]"))
                .collect();
            if !missing.is_empty() {
                out.push(format!(
                    "locales/{lang}: `{id}{shown}` lacks {}",
                    missing.join(", ")
                ));
            }
        }
    }
}

/// English messages that neither a `t!` under `src/` nor another message names.
fn unused(en: &Catalog, src: &Path, out: &mut Vec<String>) {
    let mut used = scan::ids(src);
    for (_, _, part) in parts(en) {
        used.extend(part.messages.iter().map(|(m, _)| m.clone()));
    }
    for id in en.messages.keys().filter(|id| !used.contains(*id)) {
        out.push(format!(
            "locales/en: `{id}` is not used: no t! in src/ names it"
        ));
    }
}

/// Every message part and term part of a catalog, with its id and `.attribute`.
fn parts(catalog: &Catalog) -> impl Iterator<Item = (String, String, &Part)> {
    let messages = catalog.messages.iter().map(|(id, e)| (id.clone(), e));
    let terms = catalog.terms.iter().map(|(id, e)| (format!("-{id}"), e));
    messages.chain(terms).flat_map(|(id, e)| {
        let value = e.value.iter().map({
            let id = id.clone();
            move |p| (id.clone(), String::new(), p)
        });
        let attributes = e
            .attributes
            .iter()
            .map(move |(a, p)| (id.clone(), format!(".{a}"), p));
        value.chain(attributes)
    })
}

/// The plural categories whole numbers reach in `lang` (`one`, `few`, `many` in Russian).
fn integer_categories(lang: &str) -> Option<Vec<&'static str>> {
    let id: LanguageIdentifier = lang.parse().ok()?;
    let rules = PluralRules::create(id, PluralRuleType::CARDINAL).ok()?;
    let mut found = Vec::new();
    for n in 0..=1000_u32 {
        let name = match rules.select(n).ok()? {
            PluralCategory::ZERO => "zero",
            PluralCategory::ONE => "one",
            PluralCategory::TWO => "two",
            PluralCategory::FEW => "few",
            PluralCategory::MANY => "many",
            PluralCategory::OTHER => "other",
        };
        if !found.contains(&name) {
            found.push(name);
        }
    }
    Some(found)
}

/// The terms ve_i18n defines in English for every crate.
fn default_terms() -> BTreeSet<String> {
    crate::LOCALES
        .sources()
        .iter()
        .filter(|s| s.lang == "en" && s.file == "terms.ftl")
        .flat_map(|s| ve_i18n_ftl::parse(s.text).catalog.terms.into_keys())
        .collect()
}

fn sorted_dir(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/broken");

    static BROKEN: Domain = Domain::new(
        "broken",
        &[
            Source {
                lang: "en",
                file: "broken.ftl",
                text: include_str!("../../tests/fixtures/broken/locales/en/broken.ftl"),
            },
            Source {
                lang: "ru",
                file: "broken.ftl",
                text: include_str!("../../tests/fixtures/broken/locales/ru/broken.ftl"),
            },
            Source {
                lang: "ru",
                file: "gone.ftl",
                text: "",
            },
        ],
    );

    #[test]
    fn every_kind_of_problem_is_found() {
        let found = domain(&BROKEN, Path::new(FIXTURE)).expect_err("the fixture is broken");
        let expected = [
            "locales/en/terms.ftl: not embedded yet; rebuild the crate (touch the file with locales!())",
            "locales/ru/gone.ftl: embedded but gone from disk; rebuild the crate",
            "locales/ru/broken.ftl: `twice` is defined twice",
            "locales/ru: `only-ru` is not in English",
            "locales/ru: `hidden-n.tooltip` is not in English",
            "locales/ru: `greeting` uses $name, which English does not pass",
            "locales/ru: `hidden-n` lacks [few]",
            "locales/en: `quit` uses the term -brand, which neither the crate nor ve_i18n defines",
            "locales/en: `quit` references `nowhere`, which locales/en lacks",
            "locales/en: `hidden-n` lacks [one]",
            "locales/en: `dead` is not used: no t! in src/ names it",
        ];
        for e in expected {
            assert!(
                found.lines.iter().any(|l| l == e),
                "missing: {e}\nfound:\n{found}"
            );
        }
        assert!(
            found
                .lines
                .iter()
                .any(|l| l.starts_with("locales/ru/broken.ftl:") && l.contains("Expected")),
            "no syntax error found:\n{found}"
        );
        assert_eq!(found.lines.len(), expected.len() + 1, "{found}");
    }

    #[test]
    fn russian_whole_numbers_reach_one_few_many() {
        assert_eq!(integer_categories("ru"), Some(vec!["many", "one", "few"]));
        assert_eq!(integer_categories("en"), Some(vec!["other", "one"]));
    }
}
