//! The buttons of a setting that is one of a few texts.

use egui::Ui;
use serde_json::Value;
use vc_settings::Key;
use ve_theme::segments::{Segment, SegmentSize, Segments};

/// References followed in a row before a schema is given up: one could lead back to itself.
const REFS_MAX: usize = 8;

/// One of the texts a setting can be.
#[derive(Debug)]
pub(crate) struct Choice {
    /// As a file holds it: `nightly`.
    pub(crate) text: String,
    /// What it means, from the type's doc comment; empty without one.
    about: String,
}

/// The choices of `key`, each with what `schema`, that of all settings, says about it; none where it takes any value.
pub(crate) fn of(schema: &Value, key: &Key) -> Vec<Choice> {
    let place = key
        .key
        .split('.')
        .try_fold(schema, |at, name| step(schema, at, name));
    let options = place
        .and_then(|at| followed(schema, at))
        .and_then(|at| at.get("oneOf")?.as_array());
    let about = |text: &str| {
        let is_it = |option: &&Value| option.get("const").and_then(Value::as_str) == Some(text);
        let option = options?.iter().find(is_it)?;
        Some(option.get("description")?.as_str()?.replace('\n', " "))
    };
    let choice = |text: &String| Choice {
        about: about(text).unwrap_or_default(),
        text: text.clone(),
    };
    key.choices.iter().map(choice).collect()
}

/// The schema of `name` in the table at `at`.
fn step<'a>(schema: &'a Value, at: &'a Value, name: &str) -> Option<&'a Value> {
    followed(schema, at)?.get("properties")?.get(name)
}

/// `at`, or what its reference into `schema` leads to.
fn followed<'a>(schema: &'a Value, mut at: &'a Value) -> Option<&'a Value> {
    for _ in 0..REFS_MAX {
        let Some(to) = at.get("$ref").and_then(Value::as_str) else {
            return Some(at);
        };
        at = schema.pointer(to.strip_prefix('#')?)?;
    }
    None
}

/// The buttons of the setting `key`, `now` pressed; a menu where they have no room. Off with `why` on hover while `why`
/// is `Some`. Answers the text of the one clicked.
pub(crate) fn buttons(
    ui: &mut Ui,
    (key, now): (&str, &str),
    choices: &[Choice],
    why: Option<&str>,
) -> Option<String> {
    let segment = |choice: &Choice| {
        let words = worded(&choice.text);
        let tip = if choice.about.is_empty() {
            format!("Sets {key} to {}", choice.text)
        } else {
            choice.about.clone()
        };
        let segment = Segment::text(&words, tip)
            .named(format!("{key}: {words}"))
            .off_because(why);
        (choice.text.clone(), segment)
    };
    Segments::new(("ve_settings", key))
        .choice(&now.to_owned(), choices.iter().map(segment))
        .size(SegmentSize::Large)
        .room(ui.available_width())
        .show(ui)
        .picked
        .filter(|picked| picked != now)
}

/// `at_once` as a person reads it: `At once`.
fn worded(text: &str) -> String {
    let words = text.replace(['_', '-'], " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
