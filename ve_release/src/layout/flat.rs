//! The flat TOML subset of `state.toml` and `release.toml`: `key = value` lines, a value a string, an unsigned
//! integer or a one-line array of strings; blank lines and `#` comments.
//!
//! Plain `std`, no parser crate: the launcher, a small std-only binary, reads the same files. Every file this
//! writes is valid TOML, so people and other tools read it too. Unknown keys are kept for the caller to ignore.

use std::collections::BTreeMap;
use std::fmt;

/// Biggest file the reader takes.
pub(crate) const FLAT_BYTES_MAX: usize = 64 * 1024;

/// One value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Str(String),
    Int(u64),
    List(Vec<String>),
}

/// Why a flat file does not parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatError {
    /// The 1-based line, 0 for the whole file.
    pub line: usize,
    /// What is wrong there.
    pub problem: &'static str,
}

impl fmt::Display for FlatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            f.write_str(self.problem)
        } else {
            write!(f, "line {}: {}", self.line, self.problem)
        }
    }
}

impl std::error::Error for FlatError {}

/// The keys of a flat file and their values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flat(pub(crate) BTreeMap<String, Value>);

impl Flat {
    pub(crate) fn parse(text: &str) -> Result<Self, FlatError> {
        if text.len() > FLAT_BYTES_MAX {
            return Err(FlatError {
                line: 0,
                problem: "the file is over its size cap",
            });
        }
        let mut map = BTreeMap::new();
        for (at, line) in text.lines().enumerate() {
            let err = |problem| FlatError {
                line: at + 1,
                problem,
            };
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or(err("no `=`"))?;
            let key = key.trim();
            if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err(err("a key other than letters, digits and `_`"));
            }
            let value = parse_value(value.trim()).map_err(err)?;
            if map.insert(key.to_owned(), value).is_some() {
                return Err(err("a key given twice"));
            }
        }
        Ok(Self(map))
    }

    pub(crate) fn render(&self, header: &str) -> String {
        let mut out = String::new();
        for line in header.lines() {
            out.push_str("# ");
            out.push_str(line);
            out.push('\n');
        }
        for (key, value) in &self.0 {
            out.push_str(key);
            out.push_str(" = ");
            match value {
                Value::Str(s) => quote(&mut out, s),
                Value::Int(n) => out.push_str(&n.to_string()),
                Value::List(items) => {
                    out.push('[');
                    for (i, item) in items.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        quote(&mut out, item);
                    }
                    out.push(']');
                }
            }
            out.push('\n');
        }
        out
    }

    pub(crate) fn str(&self, key: &str) -> Result<Option<&str>, &'static str> {
        match self.0.get(key) {
            None => Ok(None),
            Some(Value::Str(s)) => Ok(Some(s)),
            Some(_) => Err("a value that should be a string"),
        }
    }

    pub(crate) fn int(&self, key: &str) -> Result<Option<u64>, &'static str> {
        match self.0.get(key) {
            None => Ok(None),
            Some(Value::Int(n)) => Ok(Some(*n)),
            Some(_) => Err("a value that should be a number"),
        }
    }

    pub(crate) fn list(&self, key: &str) -> Result<&[String], &'static str> {
        match self.0.get(key) {
            None => Ok(&[]),
            Some(Value::List(items)) => Ok(items),
            Some(_) => Err("a value that should be a list"),
        }
    }

    pub(crate) fn set_str(&mut self, key: &str, value: Option<&str>) {
        match value {
            Some(v) => self.0.insert(key.to_owned(), Value::Str(v.to_owned())),
            None => self.0.remove(key),
        };
    }

    pub(crate) fn set_int(&mut self, key: &str, value: u64) {
        self.0.insert(key.to_owned(), Value::Int(value));
    }

    pub(crate) fn set_list(&mut self, key: &str, items: Vec<String>) {
        if items.is_empty() {
            self.0.remove(key);
        } else {
            self.0.insert(key.to_owned(), Value::List(items));
        }
    }
}

fn parse_value(text: &str) -> Result<Value, &'static str> {
    if let Some(rest) = text.strip_prefix('[') {
        let mut items = Vec::new();
        let mut rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix(']') {
            return end(after).map(|()| Value::List(items));
        }
        loop {
            let (item, after) = parse_str(rest)?;
            items.push(item);
            let after = after.trim_start();
            if let Some(after) = after.strip_prefix(']') {
                return end(after).map(|()| Value::List(items));
            }
            rest = after
                .strip_prefix(',')
                .ok_or("a list without `,` or `]`")?
                .trim_start();
        }
    }
    if text.starts_with('"') {
        let (s, after) = parse_str(text)?;
        return end(after).map(|()| Value::Str(s));
    }
    let digits = text.split('#').next().unwrap_or(text).trim_end();
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("a value that is no string, number or list");
    }
    digits
        .parse()
        .map(Value::Int)
        .map_err(|_| "a number too large")
}

/// Only a comment may follow a value.
fn end(after: &str) -> Result<(), &'static str> {
    let after = after.trim_start();
    if after.is_empty() || after.starts_with('#') {
        Ok(())
    } else {
        Err("text after the value")
    }
}

/// A basic TOML string at the start of `text`, and what follows it.
fn parse_str(text: &str) -> Result<(String, &str), &'static str> {
    let body = text
        .strip_prefix('"')
        .ok_or("a list item that is no string")?;
    let mut out = String::new();
    let mut chars = body.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Ok((out, &body[at + 1..])),
            '\\' => {
                let (_, e) = chars.next().ok_or("a string ending in `\\`")?;
                match e {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'u' => {
                        let mut code = 0u32;
                        for _ in 0..4 {
                            let (_, h) = chars.next().ok_or("a short `\\u` escape")?;
                            code = code * 16
                                + h.to_digit(16).ok_or("a `\\u` escape with no hex digit")?;
                        }
                        out.push(char::from_u32(code).ok_or("a `\\u` escape of no character")?);
                    }
                    _ => return Err("an unknown escape"),
                }
            }
            c if c.is_control() => return Err("a control character in a string"),
            c => out.push(c),
        }
    }
    Err("a string without its closing quote")
}

fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_round_trips() {
        let mut flat = Flat::default();
        flat.set_int("schema", 1);
        flat.set_str("current", Some("0.28.0-ef34aa1"));
        flat.set_str("reason", Some("quote \" slash \\ line\nend\u{7}"));
        flat.set_list("failed", vec!["a".to_owned(), "b \"c\"".to_owned()]);
        let text = flat.render("written by a test\ntwo lines");
        assert!(
            text.starts_with("# written by a test\n# two lines\n"),
            "{text}"
        );
        assert_eq!(Flat::parse(&text), Ok(flat));
    }

    #[test]
    fn comments_spaces_and_empty_lists_parse() {
        let flat = Flat::parse(
            "  # c\n\nschema=1 # one\nname = \"x\"  # c\nlist = [ ]\nmore = [\"a\" ,\"b\"]\n",
        )
        .expect("parses");
        assert_eq!(flat.int("schema"), Ok(Some(1)));
        assert_eq!(flat.str("name"), Ok(Some("x")));
        assert_eq!(flat.list("list"), Ok(&[][..]));
        assert_eq!(flat.list("more").map(<[String]>::len), Ok(2));
        assert_eq!(flat.str("missing"), Ok(None));
        assert!(flat.str("schema").is_err(), "a number is no string");
    }

    #[test]
    fn malformed_lines_are_refused_with_their_line() {
        for (text, line) in [
            ("a = 1\nb\n", 2),
            ("a = 1\na = 2\n", 2),
            ("a = \"open\n", 1),
            ("a = -1\n", 1),
            ("a = 99999999999999999999\n", 1),
            ("a = \"x\" y\n", 1),
            ("a = [\"x\" \"y\"]\n", 1),
            ("a = \"\\q\"\n", 1),
            ("a.b = 1\n", 1),
            ("a = [1]\n", 1),
            ("a = \"tab\there\"\n", 1),
        ] {
            assert_eq!(Flat::parse(text).map_err(|e| e.line), Err(line), "{text:?}");
        }
        let big = "a = 1\n".repeat(FLAT_BYTES_MAX / 6 + 1);
        assert_eq!(Flat::parse(&big).map_err(|e| e.line), Err(0));
    }
}
