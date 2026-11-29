//! The settings search: which rows a query keeps.

/// The words of `query`, lower-cased; empty when nothing is searched.
pub(super) fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether every word is in one of `fields`, case-insensitive. No words: everything matches.
pub(super) fn matches<'a>(words: &[String], fields: impl IntoIterator<Item = &'a str>) -> bool {
    if words.is_empty() {
        return true;
    }
    let hay = fields
        .into_iter()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("\n");
    words.iter().all(|w| hay.contains(w.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_must_match_some_field() {
        let w = words("  Saved   ADDR ");
        assert_eq!(w, ["saved", "addr"]);
        assert!(matches(&w, ["Saved addresses", "Tried in order"]));
        assert!(matches(&w, ["Saved", "the addresses"]));
        assert!(!matches(&w, ["Saved people"]));
    }

    #[test]
    fn no_words_match_everything() {
        assert!(matches(&words(""), ["anything"]));
        assert!(matches(&words("   "), std::iter::empty()));
    }

    #[test]
    fn non_ascii_matches_case_insensitive() {
        assert!(matches(&words("ТЕЛЕ"), ["Телевизор"]));
    }
}
