//! The message ids `t!` calls name in a crate's sources, found by reading the text: `t!("id")`,
//! `t!("id.attribute", ...)`, `t!(in lang, "id")`, `ve_i18n::t!(...)`.

use std::collections::BTreeSet;
use std::path::Path;

/// The ids (without attribute) of every `t!` in the `.rs` files under `dir`.
pub(super) fn ids(dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for path in super::sorted_dir(&d) {
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                out.extend(in_text(&text));
            }
        }
    }
    out
}

fn in_text(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("t!(") {
        let before = rest[..at].chars().next_back();
        rest = &rest[at + 3..];
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue; // format!(, print!(...
        }
        let Some(open) = rest.find('"') else { break };
        let Some(len) = rest[open + 1..].find('"') else {
            break;
        };
        let literal = &rest[open + 1..open + 1 + len];
        let id = literal.split('.').next().unwrap_or(literal);
        out.push(id.to_owned());
        rest = &rest[open + 1 + len..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_ids_and_skips_other_macros() {
        let text = r#"
            ui.label(t!("height-auto"));
            ui.button(ve_i18n::t!("hidden-n.tooltip", n = 3));
            let s = format!("{}", x); let p = print!("no");
            t!(in &lang, "language-name")
        "#;
        assert_eq!(in_text(text), ["height-auto", "hidden-n", "language-name"]);
    }
}
