//! What a Fluent `.ftl` source holds, read the way ve_i18n needs it: message and term ids, their attributes, the
//! variables each pattern uses (through the messages it references), the terms and messages it references, and its
//! selectors with their keys.
//!
//! ve_i18n's `t!` macro reads a crate's English files with it at compile time, and ve_i18n's locale check reads
//! every language with it in a test. Neither formats anything; ve_i18n formats with fluent-bundle.

use std::collections::btree_map::Entry as Slot;
use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::ast;

/// One message's or term's texts: its value (a term always has one) and its attributes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// The value's pattern, `None` for a message with attributes only.
    pub value: Option<Part>,
    /// Each attribute's pattern by name.
    pub attributes: BTreeMap<String, Part>,
}

impl Entry {
    /// The value (`attribute` `None`) or the named attribute.
    #[must_use]
    pub fn part(&self, attribute: Option<&str>) -> Option<&Part> {
        match attribute {
            None => self.value.as_ref(),
            Some(a) => self.attributes.get(a),
        }
    }
}

/// What one pattern uses directly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// Variables (`$n`) the pattern itself names.
    pub variables: BTreeSet<String>,
    /// Messages it references (`{ other }`, `{ other.tooltip }`), with the attribute.
    pub messages: BTreeSet<(String, Option<String>)>,
    /// Terms it references (`{ -app-name }`), without the dash.
    pub terms: BTreeSet<String>,
    /// Its select expressions.
    pub selects: Vec<Select>,
}

/// One select expression (`{ $n -> [one] ... *[other] ... }`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Select {
    /// The selector is a variable or `NUMBER(...)`, so a number can choose a plural category.
    pub on_number: bool,
    /// The variants' identifier keys (`one`, `other`); number keys (`[0]`) are left out.
    pub keys: BTreeSet<String>,
}

/// The plural categories of CLDR, the identifier keys a plural selector uses.
pub const PLURAL_CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

impl Select {
    /// The selector picks a plural form: it is on a number and every identifier key is a plural category.
    #[must_use]
    pub fn is_plural(&self) -> bool {
        self.on_number
            && !self.keys.is_empty()
            && self
                .keys
                .iter()
                .all(|k| PLURAL_CATEGORIES.contains(&k.as_str()))
    }
}

/// A syntax error in a source, at a 1-based line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The line it starts on.
    pub line: usize,
    /// What fluent-syntax says, as its debug form names the kind.
    pub what: String,
}

/// The messages and terms of one or more sources.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    /// Messages by id.
    pub messages: BTreeMap<String, Entry>,
    /// Terms by id, without the dash.
    pub terms: BTreeMap<String, Entry>,
}

/// One parsed source: what it defines and what did not parse.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// Its messages and terms.
    pub catalog: Catalog,
    /// Syntax errors; the entries around them still parse.
    pub problems: Vec<Problem>,
    /// Ids defined twice in this source, messages as `id`, terms as `-id`.
    pub duplicates: Vec<String>,
}

/// Parses one `.ftl` text.
#[must_use]
pub fn parse(text: &str) -> Source {
    let (resource, errors) = match fluent_syntax::parser::parse(text) {
        Ok(r) => (r, Vec::new()),
        Err((r, e)) => (r, e),
    };
    let mut source = Source {
        problems: errors
            .iter()
            .map(|e| Problem {
                line: line_of(text, e.pos.start),
                what: format!("{:?}", e.kind),
            })
            .collect(),
        ..Source::default()
    };
    for entry in &resource.body {
        let (map, id, prefix, e) = match entry {
            ast::Entry::Message(m) => (
                &mut source.catalog.messages,
                m.id.name,
                "",
                Entry {
                    value: m.value.as_ref().map(part),
                    attributes: attributes(&m.attributes),
                },
            ),
            ast::Entry::Term(t) => (
                &mut source.catalog.terms,
                t.id.name,
                "-",
                Entry {
                    value: Some(part(&t.value)),
                    attributes: attributes(&t.attributes),
                },
            ),
            _ => continue,
        };
        if map.insert(id.to_owned(), e).is_some() {
            source.duplicates.push(format!("{prefix}{id}"));
        }
    }
    source
}

impl Catalog {
    /// Adds another source's entries; an id already here is kept and returned.
    #[must_use = "a clash is an id defined in two files"]
    pub fn extend(&mut self, other: Catalog) -> Vec<String> {
        let mut clashes = Vec::new();
        for (id, e) in other.messages {
            match self.messages.entry(id) {
                Slot::Occupied(o) => clashes.push(o.key().clone()),
                Slot::Vacant(v) => {
                    v.insert(e);
                }
            }
        }
        for (id, e) in other.terms {
            match self.terms.entry(id) {
                Slot::Occupied(o) => clashes.push(format!("-{}", o.key())),
                Slot::Vacant(v) => {
                    v.insert(e);
                }
            }
        }
        clashes
    }

    /// The pattern of a message's value or attribute.
    #[must_use]
    pub fn part(&self, id: &str, attribute: Option<&str>) -> Option<&Part> {
        self.messages.get(id)?.part(attribute)
    }

    /// Every variable a message's value or attribute needs, through the messages it references. `None` when the
    /// message or attribute is not here; a referenced message that is missing adds nothing.
    #[must_use]
    pub fn variables(&self, id: &str, attribute: Option<&str>) -> Option<BTreeSet<String>> {
        let start = self.part(id, attribute)?;
        let mut out = BTreeSet::new();
        let mut seen = BTreeSet::from([(id.to_owned(), attribute.map(str::to_owned))]);
        let mut todo = vec![start];
        while let Some(p) = todo.pop() {
            out.extend(p.variables.iter().cloned());
            for r in &p.messages {
                if seen.insert(r.clone())
                    && let Some(next) = self.part(&r.0, r.1.as_deref())
                {
                    todo.push(next);
                }
            }
        }
        Some(out)
    }
}

fn attributes(list: &[ast::Attribute<&str>]) -> BTreeMap<String, Part> {
    list.iter()
        .map(|a| (a.id.name.to_owned(), part(&a.value)))
        .collect()
}

fn part(pattern: &ast::Pattern<&str>) -> Part {
    let mut p = Part::default();
    walk_pattern(pattern, &mut p);
    p
}

fn walk_pattern(pattern: &ast::Pattern<&str>, p: &mut Part) {
    for el in &pattern.elements {
        if let ast::PatternElement::Placeable { expression } = el {
            walk_expression(expression, p);
        }
    }
}

fn walk_expression(e: &ast::Expression<&str>, p: &mut Part) {
    match e {
        ast::Expression::Inline(i) => walk_inline(i, p),
        ast::Expression::Select { selector, variants } => {
            let on_number = match selector {
                ast::InlineExpression::VariableReference { .. } => true,
                ast::InlineExpression::FunctionReference { id, .. } => id.name == "NUMBER",
                _ => false,
            };
            walk_inline(selector, p);
            let keys = variants
                .iter()
                .filter_map(|v| match &v.key {
                    ast::VariantKey::Identifier { name } => Some((*name).to_owned()),
                    ast::VariantKey::NumberLiteral { .. } => None,
                })
                .collect();
            p.selects.push(Select { on_number, keys });
            for v in variants {
                walk_pattern(&v.value, p);
            }
        }
    }
}

fn walk_inline(i: &ast::InlineExpression<&str>, p: &mut Part) {
    match i {
        ast::InlineExpression::VariableReference { id } => {
            p.variables.insert(id.name.to_owned());
        }
        ast::InlineExpression::MessageReference { id, attribute } => {
            p.messages.insert((
                id.name.to_owned(),
                attribute.as_ref().map(|a| a.name.to_owned()),
            ));
        }
        ast::InlineExpression::TermReference { id, arguments, .. } => {
            p.terms.insert(id.name.to_owned());
            if let Some(args) = arguments {
                walk_arguments(args, p);
            }
        }
        ast::InlineExpression::FunctionReference { arguments, .. } => walk_arguments(arguments, p),
        ast::InlineExpression::Placeable { expression } => walk_expression(expression, p),
        ast::InlineExpression::StringLiteral { .. }
        | ast::InlineExpression::NumberLiteral { .. } => {}
    }
}

fn walk_arguments(args: &ast::CallArguments<&str>, p: &mut Part) {
    for a in &args.positional {
        walk_inline(a, p);
    }
    for a in &args.named {
        walk_inline(&a.value, p);
    }
}

fn line_of(text: &str, byte: usize) -> usize {
    text.as_bytes()
        .iter()
        .take(byte)
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str = r#"
-app-name = App
hidden-n = { $n ->
    [one] { $n } more item
   *[other] { $n } more items
}
    .tooltip = Show { $what } in { -app-name }
quit = Quit { -app-name }? { hidden-n }
plain = Plain text
gender = { $who ->
    [male] his
   *[other] their
}
"#;

    #[test]
    fn reads_ids_attributes_and_terms() {
        let s = parse(EN);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        let c = &s.catalog;
        assert_eq!(
            c.messages.keys().collect::<Vec<_>>(),
            ["gender", "hidden-n", "plain", "quit"]
        );
        assert!(c.terms.contains_key("app-name"));
        assert!(c.part("hidden-n", Some("tooltip")).is_some());
        assert!(c.part("plain", Some("tooltip")).is_none());
        assert_eq!(
            c.part("quit", None).map(|p| p.terms.clone()),
            Some(BTreeSet::from(["app-name".to_owned()]))
        );
    }

    #[test]
    fn variables_follow_message_references() {
        let c = parse(EN).catalog;
        let v = |id, a| {
            c.variables(id, a)
                .map(|s| s.into_iter().collect::<Vec<_>>())
        };
        assert_eq!(v("hidden-n", None), Some(vec!["n".to_owned()]));
        assert_eq!(
            v("hidden-n", Some("tooltip")),
            Some(vec!["what".to_owned()])
        );
        assert_eq!(v("quit", None), Some(vec!["n".to_owned()]));
        assert_eq!(v("plain", None), Some(vec![]));
        assert_eq!(v("missing", None), None);
    }

    #[test]
    fn a_plural_selector_is_told_from_a_string_one() {
        let c = parse(EN).catalog;
        let sel = |id| c.part(id, None).map(|p| p.selects[0].is_plural());
        assert_eq!(sel("hidden-n"), Some(true));
        assert_eq!(sel("gender"), Some(false));
    }

    #[test]
    fn reference_cycles_end() {
        let c = parse("a = { b } { $x }\nb = { a } { $y }\n").catalog;
        let v: Vec<_> = c.variables("a", None).into_iter().flatten().collect();
        assert_eq!(v, ["x", "y"]);
    }

    #[test]
    fn problems_and_duplicates_carry_their_line() {
        let s = parse("ok = Fine\nbroken = { $\nok = Again\n");
        assert_eq!(s.problems.first().map(|p| p.line), Some(2));
        assert_eq!(s.duplicates, ["ok"]);
    }
}
