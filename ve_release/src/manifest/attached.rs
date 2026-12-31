//! The texts a manifest carries for the app beside its release ([`Attached`]).

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize};

use super::Bytes;

/// The most room the texts of one manifest take together, half of [`MANIFEST_MAX`](super::MANIFEST_MAX).
pub const ATTACHED_MAX: Bytes = Bytes(32 << 10);

/// The most texts of one manifest.
pub const ATTACHMENTS_MAX: usize = 8;

/// The longest name of a text, in bytes.
pub const ATTACHMENT_NAME_MAX: usize = 64;

/// Texts that a manifest carries for the app, each under a name: what the app takes without a request of its own.
///
/// The updater reads none of them. The manifest's key signs them with the rest, and that may be the nightly key: a text
/// that only a person's key may speak for has a signature of its own.
///
/// It never holds more than [`ATTACHMENTS_MAX`] texts and [`ATTACHED_MAX`]; a name is lowercase ASCII letters, digits,
/// `_`, `-` and `.`, at most [`ATTACHMENT_NAME_MAX`] of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Attached(BTreeMap<String, String>);

/// Why a text cannot be attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachError {
    /// The name is empty, too long, or holds another character than it may.
    Name,
    /// There would be more than [`ATTACHMENTS_MAX`] texts.
    TooMany,
    /// The texts would take more than [`ATTACHED_MAX`] together.
    TooLarge,
}

impl Attached {
    /// The text under `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    /// Whether there is no text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Each name with its text, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(n, t)| (n.as_str(), t.as_str()))
    }

    /// Puts `text` under `name`, in place of the one there.
    ///
    /// # Errors
    ///
    /// When the name or the room does not allow it: nothing changes then.
    pub fn put(&mut self, name: &str, text: &str) -> Result<(), AttachError> {
        if !name_ok(name) {
            return Err(AttachError::Name);
        }
        let replaced = self.0.get(name).map(String::len);
        if replaced.is_none() && self.0.len() >= ATTACHMENTS_MAX {
            return Err(AttachError::TooMany);
        }
        let others = self.len() - replaced.unwrap_or_default();
        if !fits(others, text) {
            return Err(AttachError::TooLarge);
        }
        self.0.insert(name.to_owned(), text.to_owned());
        Ok(())
    }

    /// The length of all texts together.
    fn len(&self) -> usize {
        self.0.values().map(String::len).sum()
    }
}

fn name_ok(name: &str) -> bool {
    let plain =
        |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.');
    (1..=ATTACHMENT_NAME_MAX).contains(&name.len()) && name.bytes().all(plain)
}

/// Whether `text` has room beside `others` bytes of other texts.
fn fits(others: usize, text: &str) -> bool {
    others
        .checked_add(text.len())
        .and_then(|len| u64::try_from(len).ok())
        .is_some_and(|len| len <= ATTACHED_MAX.0)
}

impl<'de> Deserialize<'de> for Attached {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Texts)
    }
}

/// Reads the texts, each held to the limits before it is copied.
struct Texts;

impl<'de> Visitor<'de> for Texts {
    type Value = Attached;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("texts by name")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Attached, A::Error> {
        let mut attached = Attached::default();
        while let Some(name) = map.next_key_seed(Text(|name: &str| {
            name_ok(name)
                .then(|| name.to_owned())
                .ok_or(AttachError::Name)
        }))? {
            if attached.0.contains_key(&name) {
                return Err(de::Error::custom(format_args!("{name} is attached twice")));
            }
            map.next_value_seed(Text(|text: &str| attached.put(&name, text)))?;
        }
        Ok(attached)
    }
}

/// One string, handed to a function that may refuse it before anything copies it.
struct Text<F>(F);

impl<'de, T, F: FnOnce(&str) -> Result<T, AttachError>> DeserializeSeed<'de> for Text<F> {
    type Value = T;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<T, D::Error> {
        deserializer.deserialize_str(self)
    }
}

impl<T, F: FnOnce(&str) -> Result<T, AttachError>> Visitor<'_> for Text<F> {
    type Value = T;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a text")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<T, E> {
        (self.0)(text).map_err(E::custom)
    }
}

impl fmt::Display for AttachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => write!(
                f,
                "the name of an attached text is not 1 to {ATTACHMENT_NAME_MAX} lowercase letters, digits, _, - and ."
            ),
            Self::TooMany => write!(f, "more than {ATTACHMENTS_MAX} texts are attached"),
            Self::TooLarge => write!(f, "the attached texts take more than {ATTACHED_MAX}"),
        }
    }
}

impl std::error::Error for AttachError {}
