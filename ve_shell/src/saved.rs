//! Reading saved state part by part (CHR-72): what does not read falls back alone, and a build never throws away what it
//! does not know.
//!
//! [`read`] takes the saved value of a type and a fresh one. Where the whole does not read, it goes down to the single
//! field, map entry and list element, and gives each that fails the fresh one's. What is left out is in the result
//! twice:
//! - [`Reading::unread`]: what fell back, for [`crate::Shell::keep_unread`], which keeps the old values under a key of
//!   their own and tells the person in one line;
//! - [`Reading::carried`]: saved beside the state, for a build that reads it. It holds the fields this build does not
//!   know, and the values that fell back, which come back while nobody changed the field since.

use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::storage::Load;

/// The key of what could not be read ([`Kept`]).
const KEPT_KEY: &str = "ve_shell_unread";
/// How many values that did not read are kept; the oldest go first.
pub const KEPT_MAX: usize = 32;
/// How long the kept values are together at most, as JSON.
pub const KEPT_BYTES_MAX: usize = 512 * 1024;
/// How many pieces one state carries for another build.
pub const CARRIED_MAX: usize = 256;
/// How long the carried pieces of one state are together at most, as JSON.
pub const CARRIED_BYTES_MAX: usize = 256 * 1024;
/// A longer list that does not read falls back as a whole: each element costs a try.
const LIST_MAX: usize = 256;
/// How many names the line for the person holds.
const NAMES_MAX: usize = 6;

/// The value at a place of a saved state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Piece {
    /// The keys down to it.
    at: Vec<String>,
    value: Value,
    /// What this build saved in its place; `None` where it saved nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    instead: Option<Value>,
}

/// Pieces of a saved state that this build could not read or does not know, saved beside it for one that does.
///
/// Saves as one string, so it goes into every format: a field of the state with
/// `#[serde(default, skip_serializing_if = "Carried::is_empty")]`, or [`Self::to_text`] under a key of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carried(Vec<Piece>);

impl Serialize for Carried {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = serde_json::to_string(&self.0).map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&text)
    }
}

impl<'de> Deserialize<'de> for Carried {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::from_text(&String::deserialize(deserializer)?))
    }
}

impl Carried {
    /// Nothing is carried.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// From [`Self::to_text`]; a piece that does not read is left out.
    pub fn from_text(text: &str) -> Self {
        let pieces: Vec<Value> = serde_json::from_str(text).unwrap_or_else(|e| {
            log::warn!("ve_shell: what another build saved is unreadable: {e}");
            Vec::new()
        });
        let pieces = pieces.into_iter().take(CARRIED_MAX);
        Self(
            pieces
                .filter_map(|piece| serde_json::from_value(piece).ok())
                .collect(),
        )
    }

    /// The pieces as one string.
    ///
    /// # Errors
    ///
    /// Never for pieces that came from a save: they are JSON already.
    pub fn to_text(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self.0)
    }

    /// Puts the pieces back where they were in `saved`, each unless its field was changed since, or what held it is
    /// gone.
    pub fn put_back(&self, saved: &mut Value) {
        for piece in &self.0 {
            let Some((last, above)) = piece.at.split_last() else {
                continue;
            };
            let Some(holder) = at_mut(saved, above).and_then(Value::as_object_mut) else {
                continue;
            };
            let now = holder.get(last).unwrap_or(&Value::Null);
            if is_same(now, piece.instead.as_ref().unwrap_or(&Value::Null)) {
                holder.insert(last.clone(), piece.value.clone());
            }
        }
    }

    /// The entries of `saved` with keys not in `known`: what a newer build added to a type read by hand.
    pub fn unknown(saved: &Value, known: &[&str]) -> Self {
        let entries = saved.as_object().into_iter().flatten();
        let unknown = entries.filter(|(key, _)| !known.contains(&key.as_str()));
        let pieces = unknown.map(|(key, value)| Piece {
            at: vec![key.clone()],
            value: value.clone(),
            instead: None,
        });
        Self::within_limits(pieces.collect())
    }

    fn holds(&self, at: &[String], value: &Value) -> bool {
        self.0.iter().any(|p| p.at == at && p.value == *value)
    }

    fn within_limits(mut pieces: Vec<Piece>) -> Self {
        let mut bytes = 0;
        let mut count = 0;
        let before = pieces.len();
        pieces.retain(|piece| {
            let size = serde_json::to_string(piece).map_or(usize::MAX, |text| text.len());
            let is_in = count < CARRIED_MAX && size <= CARRIED_BYTES_MAX - bytes;
            if is_in {
                bytes += size;
                count += 1;
            }
            is_in
        });
        if pieces.len() < before {
            let lost = before - pieces.len();
            log::warn!("ve_shell: {lost} values of another build are too large to carry");
        }
        Self(pieces)
    }
}

/// A saved value that did not read.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    /// What it was, for the person: "density", "Note: text".
    pub name: String,
    /// The keys down to it, from the top of the state.
    pub at: Vec<String>,
    /// The value as saved.
    pub value: Value,
    /// Why it did not read.
    pub why: String,
    /// It did not read at an earlier start either, which kept it and told the person.
    pub is_known: bool,
}

impl Unread {
    /// The value at `at` that did not read for `why`, named after the first key.
    pub fn new(at: Vec<String>, value: Value, why: impl ToString) -> Self {
        Self {
            name: at.first().map_or_else(String::new, |key| spoken(key)),
            at,
            value,
            why: why.to_string(),
            is_known: false,
        }
    }

    /// Named `name` for the person.
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Below `above` in a larger state.
    pub fn under(mut self, above: &[String]) -> Self {
        self.at.splice(0..0, above.iter().cloned());
        self
    }
}

/// A key as a person reads it.
fn spoken(key: &str) -> String {
    key.replace('_', " ")
}

/// What [`read`] made of a saved value.
#[derive(Clone, Debug)]
pub struct Reading<T> {
    /// The value, whole: what did not read is the fresh one's.
    pub value: T,
    /// What to save beside it.
    pub carried: Carried,
    /// What did not read.
    pub unread: Vec<Unread>,
}

/// Reads `saved` as a `T`, down to the single field: a part that does not read, or is not there, is that of `fresh`,
/// the saved form of a `T`. `carried` is what the build that saved it carried.
///
/// Every field, map entry and list element is tried by itself, so a `T` that reads some parts only together loses them
/// together.
///
/// # Errors
///
/// When `fresh` itself is no `T`.
pub fn read<T: Serialize + DeserializeOwned>(
    mut saved: Value,
    carried: &Carried,
    fresh: &Value,
) -> Result<Reading<T>, serde_json::Error> {
    carried.put_back(&mut saved);
    let mut unread = Vec::new();
    let value: T = match T::deserialize(&saved) {
        Ok(value) => value,
        Err(why) => {
            let mut merge = Merge {
                base: fresh.clone(),
                reads: |value: &Value| T::deserialize(value).map(drop),
                unread: &mut unread,
            };
            merge.take(&mut Vec::new(), &saved, why);
            let base = merge.base;
            T::deserialize(&base)?
        }
    };
    let now = serde_json::to_value(&value)?;
    let mut pieces = Vec::new();
    // an element of a list has no place that stays: its list goes as one
    let mut lists = BTreeSet::new();
    for lost in &mut unread {
        lost.is_known = carried.holds(&lost.at, &lost.value);
        let mut place = lost.at.clone();
        while at(&saved, &place).is_none() && place.pop().is_some() {}
        if place.is_empty() || !lists.insert(place.clone()) {
            continue;
        }
        let Some(value) = at(&saved, &place).cloned() else {
            continue;
        };
        lost.is_known |= carried.holds(&place, &value);
        pieces.push(Piece {
            instead: at(&now, &place).cloned(),
            at: place,
            value,
        });
    }
    unknown(&saved, &now, &mut Vec::new(), &lists, &mut |at, value| {
        // One the build knows by another name, such as a serde alias, reads twice then and fails.
        let mut with = now.clone();
        let piece = Piece {
            at: at.to_vec(),
            value: value.clone(),
            instead: None,
        };
        let alone = Carried(vec![piece]);
        alone.put_back(&mut with);
        if T::deserialize(&with).is_ok() {
            pieces.extend(alone.0);
        }
    });
    Ok(Reading {
        value,
        carried: Carried::within_limits(pieces),
        unread,
    })
}

/// Puts a saved value into a fresh one, as much of it as reads.
struct Merge<'a, F> {
    base: Value,
    reads: F,
    unread: &'a mut Vec<Unread>,
}

impl<F: Fn(&Value) -> Result<(), serde_json::Error>> Merge<'_, F> {
    /// Puts `saved` to `place`; the parts of it that read where the whole does not, for `why` as far as known.
    fn take(&mut self, place: &mut Vec<String>, saved: &Value, why: serde_json::Error) {
        match (saved, at(&self.base, place)) {
            (Value::Object(entries), Some(Value::Object(_))) => {
                for (key, value) in entries {
                    place.push(key.clone());
                    self.try_whole(place, value);
                    place.pop();
                }
            }
            (Value::Array(items), Some(Value::Array(_))) if items.len() <= LIST_MAX => {
                let fresh = self.put(place, Some(Value::Array(Vec::new())));
                if (self.reads)(&self.base).is_err() {
                    self.put(place, fresh);
                    self.lose(place, saved, &why);
                    return;
                }
                for (n, item) in items.iter().enumerate() {
                    self.add_item(place, n, item);
                }
            }
            _ => self.lose(place, saved, &why),
        }
    }

    fn try_whole(&mut self, place: &mut Vec<String>, saved: &Value) {
        let fresh = self.put(place, Some(saved.clone()));
        if let Err(why) = (self.reads)(&self.base) {
            self.put(place, fresh);
            self.take(place, saved, why);
        }
    }

    fn add_item(&mut self, place: &mut Vec<String>, n: usize, item: &Value) {
        let Some(Value::Array(list)) = at_mut(&mut self.base, place) else {
            return;
        };
        list.push(item.clone());
        if let Err(why) = (self.reads)(&self.base) {
            if let Some(Value::Array(list)) = at_mut(&mut self.base, place) {
                list.pop();
            }
            place.push(n.to_string());
            self.lose(place, item, &why);
            place.pop();
        }
    }

    fn lose(&mut self, place: &[String], saved: &Value, why: &serde_json::Error) {
        let lost = Unread::new(place.to_vec(), saved.clone(), why);
        self.unread.push(lost);
    }

    /// Puts `value` to `place`, or takes away what is there; what was there.
    fn put(&mut self, place: &[String], value: Option<Value>) -> Option<Value> {
        let Some((last, above)) = place.split_last() else {
            return value.map(|value| std::mem::replace(&mut self.base, value));
        };
        let holder = at_mut(&mut self.base, above)?.as_object_mut()?;
        match value {
            Some(value) => holder.insert(last.clone(), value),
            None => holder.remove(last),
        }
    }
}

/// Whether two saved values are the same whatever the types of their numbers: one build saves `0`, another `0.0`.
fn is_same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a == b || a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            let has = |(key, a): (&String, &Value)| b.get(key).is_some_and(|b| is_same(a, b));
            a.len() == b.len() && a.iter().all(has)
        }
        _ => a == b,
    }
}

/// The value `place` leads to, through objects only.
fn at<'v>(value: &'v Value, place: &[String]) -> Option<&'v Value> {
    place
        .iter()
        .try_fold(value, |value, key| value.as_object()?.get(key))
}

fn at_mut<'v>(value: &'v mut Value, place: &[String]) -> Option<&'v mut Value> {
    place
        .iter()
        .try_fold(value, |value, key| value.as_object_mut()?.get_mut(key))
}

/// Calls `found` with every entry of `saved` that `now`, the same value as this build saves it, lacks; not inside the
/// places in `lost`.
fn unknown(
    saved: &Value,
    now: &Value,
    place: &mut Vec<String>,
    lost: &BTreeSet<Vec<String>>,
    found: &mut dyn FnMut(&[String], &Value),
) {
    let (Value::Object(saved), Value::Object(now)) = (saved, now) else {
        return;
    };
    for (key, value) in saved {
        place.push(key.clone());
        if !lost.contains(place) {
            match now.get(key) {
                _ if value.is_null() => {}
                // null: a field that takes a form it does not know for none
                None | Some(Value::Null) => found(place, value),
                Some(now) => unknown(value, now, place, lost, found),
            }
        }
        place.pop();
    }
}

/// A saved value that did not read, as it is kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Entry {
    /// The key of the state it is of.
    of: String,
    at: Vec<String>,
    value: Value,
    why: String,
}

/// The values that did not read, kept under a key of their own, and what the person is still to be told.
#[derive(Default)]
pub(crate) struct Kept {
    /// The oldest first.
    entries: Vec<Entry>,
    names: Vec<String>,
    /// As saved; `None` while there is nothing.
    text: Option<String>,
}

impl Kept {
    pub(crate) fn key(scope: Option<&str>) -> String {
        crate::scoped_key(KEPT_KEY, scope)
    }

    pub(crate) fn load(storage: Option<&dyn Load>, scope: Option<&str>) -> Self {
        let text = storage.and_then(|s| s.get_string(&Self::key(scope)));
        let entries: Vec<Value> = text
            .as_deref()
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        Self {
            entries: entries
                .into_iter()
                .filter_map(|entry| serde_json::from_value(entry).ok())
                .collect(),
            names: Vec::new(),
            text,
        }
    }

    /// Keeps `unread` of the state saved under `key`; what an earlier start kept is not told again.
    pub(crate) fn add(&mut self, key: &str, unread: Vec<Unread>) {
        let before = self.entries.len();
        for lost in unread {
            log::warn!(
                "saved state {key}: {} did not read: {}",
                lost.at.join("/"),
                lost.why
            );
            let entry = Entry {
                of: key.to_owned(),
                at: lost.at,
                value: lost.value,
                why: lost.why,
            };
            if lost.is_known || self.entries.contains(&entry) {
                continue;
            }
            self.entries.push(entry);
            if !self.names.contains(&lost.name) {
                self.names.push(lost.name);
            }
        }
        if self.entries.len() != before {
            self.cut();
        }
    }

    /// Drops the oldest over the limits, and writes the text anew.
    fn cut(&mut self) {
        let sizes = self.entries.iter().rev().map(|entry| {
            // with the comma after it
            serde_json::to_string(entry).map_or(usize::MAX, |text| text.len().saturating_add(1))
        });
        let mut bytes: usize = 2; // the brackets
        let mut left = 0;
        for size in sizes.take(KEPT_MAX) {
            bytes = bytes.saturating_add(size);
            if bytes > KEPT_BYTES_MAX {
                break;
            }
            left += 1;
        }
        let over = self.entries.len() - left;
        if over > 0 {
            log::warn!("ve_shell: {over} old values that did not read are dropped, over the limit");
            self.entries.drain(..over);
        }
        match serde_json::to_string(&self.entries) {
            Ok(text) => self.text = Some(text),
            Err(e) => log::warn!("ve_shell: what did not read is not kept: {e}"),
        }
    }

    pub(crate) fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// What was reset since the last call, in one line; `None` when nothing was.
    pub(crate) fn take_line(&mut self) -> Option<String> {
        let mut names = std::mem::take(&mut self.names);
        if names.is_empty() {
            return None;
        }
        let more = names.len().saturating_sub(NAMES_MAX);
        names.truncate(NAMES_MAX);
        let what = names.join(", ");
        Some(match more {
            0 => ve_i18n::t!("saved-reset", what = what),
            _ => ve_i18n::t!("saved-reset-more", what = what, n = more),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::*;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    enum Look {
        Dark,
        Light,
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Bar {
        height: u32,
        look: Look,
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct App {
        #[serde(alias = "title")]
        name: String,
        bar: Bar,
        #[serde(default)]
        splits: BTreeMap<String, f32>,
        #[serde(default)]
        recent: Vec<u32>,
    }

    fn fresh() -> Value {
        json!({"name": "new", "bar": {"height": 20, "look": "Dark"}, "splits": {}, "recent": []})
    }

    fn reading(saved: Value, carried: &Carried) -> Reading<App> {
        read(saved, carried, &fresh()).expect("fresh reads")
    }

    /// The places that fell back, as a set: `serde_json` keeps the order of a map only in builds that ask it to.
    fn places(reading: &Reading<App>) -> BTreeSet<String> {
        reading.unread.iter().map(|u| u.at.join("/")).collect()
    }

    #[test]
    fn only_the_field_the_entry_and_the_element_that_fail_fall_back() {
        let saved = json!({
            "name": "mine",
            "bar": {"height": 33, "look": "Sepia"},
            "splits": {"a": 0.25, "b": "half"},
            "recent": [1, -2, 3],
        });
        let got = reading(saved, &Carried::default());
        let fell_back = ["bar/look", "recent/1", "splits/b"].map(str::to_owned);
        assert_eq!(places(&got), BTreeSet::from(fell_back));
        assert_eq!(
            got.value,
            App {
                name: "mine".into(),
                bar: Bar {
                    height: 33,
                    look: Look::Dark
                },
                splits: [("a".to_owned(), 0.25)].into(),
                recent: vec![1, 3],
            }
        );
    }

    #[test]
    fn a_field_that_is_not_there_is_the_fresh_one_and_nothing_is_lost() {
        let got = reading(json!({"bar": {"height": 33}}), &Carried::default());
        assert_eq!((got.value.name.as_str(), got.value.bar.height), ("new", 33));
        assert_eq!(got.unread, []);
        let got = reading(json!(7), &Carried::default());
        assert_eq!(
            places(&got),
            BTreeSet::from([String::new()]),
            "not even an object"
        );
    }

    /// As an older build runs between two starts of a newer one, which knows `Sepia` and `glow`.
    #[test]
    fn what_a_newer_build_wrote_comes_back_through_an_older_ones_save() {
        let newer = json!({
            "name": "mine",
            "bar": {"height": 33, "look": "Sepia", "glow": 3},
            "splits": {},
            "recent": [],
        });
        let older = reading(newer.clone(), &Carried::default());
        let text = older.carried.to_text().expect("JSON");
        let carried = Carried::from_text(&text);

        let mut saved = serde_json::to_value(&older.value).expect("serializes");
        carried.put_back(&mut saved);
        assert_eq!(saved, newer);

        // the older build's next start knows it, and still carries it
        let again = serde_json::to_value(&older.value).expect("serializes");
        let again = reading(again, &carried);
        assert!(again.unread.iter().all(|u| u.is_known), "{again:?}");
        assert_eq!(again.unread.len(), 1);
        assert_eq!(again.carried, carried);

        // what the person changed meanwhile stays theirs
        let mut changed = older.value;
        changed.bar.look = Look::Light;
        let mut saved = serde_json::to_value(&changed).expect("serializes");
        carried.put_back(&mut saved);
        assert_eq!(
            saved["bar"],
            json!({"height": 33, "look": "Light", "glow": 3})
        );
    }

    #[test]
    fn a_field_read_by_its_old_name_is_not_carried_beside_the_new_one() {
        let saved = json!({"title": "mine", "bar": {"height": 1, "look": "Dark"}});
        let got = reading(saved, &Carried::default());
        assert_eq!(got.value.name, "mine");
        assert_eq!(got.carried, Carried::default());
    }

    #[test]
    fn an_entry_taken_away_does_not_come_back() {
        let mut saved = fresh();
        saved["splits"] = json!({"a": 0.5});
        let got = reading(saved, &Carried::default());
        assert_eq!(got.carried, Carried::default(), "nothing to carry");
    }

    #[test]
    fn the_kept_values_stay_within_their_limits_and_the_newest_stay() {
        let lost = |n: usize, value: Value| Unread::new(vec![format!("f{n}")], value, "why");
        let mut kept = Kept::default();
        kept.add(
            "app",
            (0..KEPT_MAX + 3).map(|n| lost(n, json!(n))).collect(),
        );
        assert_eq!(kept.entries.len(), KEPT_MAX);
        assert_eq!(kept.entries[0].at, ["f3"]);

        let long = json!("x".repeat(KEPT_BYTES_MAX / 2));
        kept.add("app", vec![lost(100, long.clone()), lost(101, long)]);
        assert_eq!(kept.entries.len(), 1);
        assert_eq!(kept.entries[0].at, ["f101"]);
        assert!(kept.text().is_some_and(|t| t.len() <= KEPT_BYTES_MAX));
    }

    #[test]
    fn a_value_kept_by_an_earlier_start_is_not_told_again() {
        let lost = || vec![Unread::new(vec!["top_bar".into()], json!(1), "why")];
        let mut kept = Kept::default();
        kept.add("app", lost());
        let line = kept.take_line().expect("told");
        assert!(line.contains("top bar"), "{line}");
        assert_eq!(kept.take_line(), None, "once");

        let mut store = crate::MemoryStorage::new();
        crate::Save::set_string(&mut store, &Kept::key(None), kept.text().unwrap().into());
        let mut next = Kept::load(Some(&store), None);
        next.add("app", lost());
        assert_eq!(next.take_line(), None);
        assert_eq!(next.entries.len(), 1);
    }
}
