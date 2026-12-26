//! The values of a document as they were written, numbers packed and all of it counted: a document of a few megabytes
//! never takes hundreds.

use std::borrow::Cow;
use std::cell::Cell;
use std::fmt;

use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserializer, Serialize, Serializer};

use crate::error::{DocError, Why};
use crate::limits::{DOCUMENT_BYTES_MAX, NODES_MAX};

/// A value.
#[derive(Clone, Debug)]
pub(crate) enum Tree {
    Null,
    Flag(bool),
    Number(f64),
    /// A list of numbers alone; NaN for `null`. An empty list is one too.
    Numbers(Vec<f64>),
    Text(String),
    List(Vec<Tree>),
    /// Names and values, in their order.
    Object(Vec<(String, Tree)>),
}

/// A missing number is the same as another missing one: a document is always the same as itself.
impl PartialEq for Tree {
    fn eq(&self, other: &Self) -> bool {
        let same = |a: &f64, b: &f64| a == b || (a.is_nan() && b.is_nan());
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Flag(a), Self::Flag(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => same(a, b),
            (Self::Numbers(a), Self::Numbers(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
            }
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::List(a), Self::List(b)) => a == b,
            (Self::Object(a), Self::Object(b)) => a == b,
            _ => false,
        }
    }
}

impl Tree {
    /// Reads JSON.
    pub(crate) fn read(json: &str) -> Result<Self, DocError> {
        let whole = |why| DocError::new("", why);
        if json.len() > DOCUMENT_BYTES_MAX {
            return Err(whole(Why::TooMuch {
                what: "bytes",
                most: DOCUMENT_BYTES_MAX,
            }));
        }
        let left = Cell::new(NODES_MAX);
        let mut json = serde_json::Deserializer::from_str(json);
        let tree = Seed(&left).deserialize(&mut json);
        tree.and_then(|tree| json.end().map(|()| tree))
            .map_err(|e| whole(Why::Json(e)))
    }

    /// What it is, for an error.
    pub(crate) fn what(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Flag(_) => "true or false",
            Self::Number(_) => "a number",
            Self::Text(_) => "a text",
            Self::Numbers(_) | Self::List(_) => "a list",
            Self::Object(_) => "an object",
        }
    }

    /// The value called `name` of an object.
    pub(crate) fn get(&self, name: &str) -> Option<&Self> {
        let Self::Object(fields) = self else {
            return None;
        };
        fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// The entries of a list; `None` for another value.
    pub(crate) fn entries(&self) -> Option<impl ExactSizeIterator<Item = Cow<'_, Self>>> {
        let count = match self {
            Self::Numbers(list) => list.len(),
            Self::List(list) => list.len(),
            _ => return None,
        };
        Some((0..count).map(move |i| match self {
            Self::List(list) => Cow::Borrowed(&list[i]),
            Self::Numbers(list) if !list[i].is_nan() => Cow::Owned(Self::Number(list[i])),
            _ => Cow::Owned(Self::Null),
        }))
    }
}

/// Reads a value and counts it.
#[derive(Clone, Copy)]
struct Seed<'a>(&'a Cell<usize>);

impl Seed<'_> {
    fn count<E: de::Error>(self) -> Result<(), E> {
        let left = self.0.get().checked_sub(1);
        self.0.set(left.ok_or_else(|| {
            E::custom(format_args!(
                "more than {NODES_MAX} names, texts and objects"
            ))
        })?);
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Tree;

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Tree, D::Error> {
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Tree;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a value")
    }

    fn visit_unit<E>(self) -> Result<Tree, E> {
        Ok(Tree::Null)
    }

    fn visit_bool<E>(self, v: bool) -> Result<Tree, E> {
        Ok(Tree::Flag(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Tree, E> {
        Ok(Tree::Number(v as f64))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Tree, E> {
        Ok(Tree::Number(v as f64))
    }

    fn visit_f64<E>(self, v: f64) -> Result<Tree, E> {
        Ok(Tree::Number(v))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Tree, E> {
        self.count()?;
        Ok(Tree::Text(v.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Tree, A::Error> {
        self.count()?;
        let mut numbers = Vec::new();
        let other = loop {
            match from.next_element_seed(self)? {
                None => return Ok(Tree::Numbers(numbers)),
                Some(Tree::Number(v)) => numbers.push(v),
                Some(Tree::Null) => numbers.push(f64::NAN),
                Some(other) => break other,
            }
        };
        // a list of anything: from here on each entry counts
        let mut list = Vec::new();
        for v in numbers {
            self.count()?;
            list.push(if v.is_nan() {
                Tree::Null
            } else {
                Tree::Number(v)
            });
        }
        list.push(other);
        while let Some(entry) = from.next_element_seed(self)? {
            self.count()?;
            list.push(entry);
        }
        Ok(Tree::List(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Tree, A::Error> {
        /// The most fields of an object: each new one is looked for among those before.
        const FIELDS_MAX: usize = 100;
        self.count()?;
        let mut fields: Vec<(String, Tree)> = Vec::new();
        while let Some(name) = from.next_key::<String>()? {
            self.count()?;
            if fields.iter().any(|(n, _)| *n == name) {
                let name = crate::error::shown(&name);
                return Err(de::Error::custom(format_args!("`{name}` is there twice")));
            }
            if fields.len() == FIELDS_MAX {
                return Err(de::Error::custom(format_args!(
                    "an object of more than {FIELDS_MAX} fields"
                )));
            }
            fields.push((name, from.next_value_seed(self)?));
        }
        Ok(Tree::Object(fields))
    }
}

/// Writes a number as short as it is: `3`, not `3.0`.
struct Plain(f64);

impl Serialize for Plain {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        const WHOLE_MAX: f64 = 9_007_199_254_740_992.0;
        if !self.0.is_finite() {
            to.serialize_none()
        } else if self.0 == self.0.trunc() && self.0.abs() <= WHOLE_MAX {
            to.serialize_i64(self.0 as i64)
        } else {
            to.serialize_f64(self.0)
        }
    }
}

impl Serialize for Tree {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => to.serialize_none(),
            Self::Flag(v) => to.serialize_bool(*v),
            Self::Number(v) => Plain(*v).serialize(to),
            Self::Text(v) => to.serialize_str(v),
            Self::Numbers(list) => {
                let mut out = to.serialize_seq(Some(list.len()))?;
                for v in list {
                    out.serialize_element(&Plain(*v))?;
                }
                out.end()
            }
            Self::List(list) => {
                let mut out = to.serialize_seq(Some(list.len()))?;
                for v in list {
                    out.serialize_element(v)?;
                }
                out.end()
            }
            Self::Object(fields) => {
                let mut out = to.serialize_map(Some(fields.len()))?;
                for (name, value) in fields {
                    out.serialize_entry(name, value)?;
                }
                out.end()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_packed_and_written_as_they_came() {
        let json = r#"{"a":[1,2.5,null],"b":[],"c":[1,"x",null],"d":{"e":true}}"#;
        let tree = Tree::read(json).unwrap();
        assert!(matches!(tree.get("a"), Some(Tree::Numbers(v)) if v.len() == 3));
        assert_eq!(tree.get("b"), Some(&Tree::Numbers(Vec::new())));
        assert_eq!(serde_json::to_string(&tree).unwrap(), json);
        assert_eq!(tree, Tree::read(json).unwrap(), "a missing number too");
        // the last digit stays: a saved document gives the same chart
        let hard = "[2.638344616030823e-256,0.30000000000000004,1.7976931348623157e308]";
        let written = serde_json::to_string(&Tree::read(hard).unwrap()).unwrap();
        assert_eq!(Tree::read(&written).unwrap(), Tree::read(hard).unwrap());
    }

    #[test]
    fn a_field_twice_and_a_deep_list_are_refused() {
        let error = Tree::read(r#"{"a":1,"a":2}"#).unwrap_err().to_string();
        assert!(error.contains("`a` is there twice"), "{error}");
        assert!(Tree::read(&"[".repeat(100_000)).is_err());
        assert!(Tree::read("1e999").is_err());
        assert!(Tree::read("1 2").is_err());
    }
}
