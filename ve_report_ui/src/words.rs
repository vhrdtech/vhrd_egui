//! The words of a report: the person's own, and what another one filled in for them.

use std::borrow::Cow;

use egui::{TextEdit, Ui};
use ve_i18n::t;
use ve_theme::props::{focus_edge, hint};
use ve_theme::{Tokens, UiExt as _};
use vhrd_report::{code, fenced, visible_line, visible_text};

use crate::rows::{Click, Rows};

/// Most characters of the title.
pub(crate) const TITLE_CHARS_MAX: usize = 256;
/// Most characters of all words below it together, names of the boxes too.
pub(crate) const WORDS_CHARS_MAX: usize = 60_000;
/// Most characters of the name of who filled words in.
const BY_CHARS_MAX: usize = 64;
/// Most characters that say who wrote a text, that name too.
pub(crate) const MARK_CHARS_MAX: usize = BY_CHARS_MAX + 64;
/// Rows of an empty box for the words.
const WORDS_ROWS: usize = 4;
/// Rows of an empty box that was filled in.
const FILLED_ROWS: usize = 2;

/// Words somebody else, such as an agent, writes into a report for the person to read: [`Draft::fill`].
///
/// [`Draft::fill`]: crate::Draft::fill
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    /// Who wrote them, as the person knows them: "Claude".
    pub by: String,
    /// The title.
    pub title: String,
    /// The boxes, in the order they are shown.
    pub boxes: Vec<FilledBox>,
}

/// A named box with words in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilledBox {
    /// Its name for code, one per report.
    pub id: String,
    /// Its name for people, which heads it in the report too: "What was expected".
    pub name: String,
    /// What it says.
    pub text: String,
}

/// A text the person can change.
#[derive(Default)]
struct Entry {
    text: String,
    /// Who filled it in, while the person has not changed it.
    by: Option<String>,
    /// Whether the person changed it. Nobody else does after that.
    is_edited: bool,
    /// Whether some of it may be another one's, also after the person changed it.
    is_foreign: bool,
}

/// A box with its name.
struct Named {
    id: String,
    name: String,
    entry: Entry,
}

/// The title, the filled boxes and the person's own words.
#[derive(Default)]
pub(crate) struct Words {
    title: Entry,
    boxes: Vec<Named>,
    own: Entry,
}

impl Words {
    /// Writes `filled` into every text the person has not changed. Says whether anything changed.
    pub(crate) fn fill(&mut self, filled: Filled) -> bool {
        let Filled { by, title, boxes } = filled;
        let by: String = visible_line(&by).chars().take(BY_CHARS_MAX).collect();
        let mut is_changed = self.title.fill(&by, title, TITLE_CHARS_MAX);
        for FilledBox { id, name, text } in boxes {
            let room = WORDS_CHARS_MAX.saturating_sub(self.chars_beside(&id));
            if let Some(known) = self.boxes.iter_mut().find(|known| known.id == id) {
                is_changed |= known.entry.fill(&by, text, room);
            } else if !text.is_empty() {
                let mut entry = Entry::default();
                is_changed |= entry.fill(
                    &by,
                    text,
                    room.saturating_sub(name.chars().count() + MARK_CHARS_MAX),
                );
                self.boxes.push(Named { id, name, entry });
            }
        }
        is_changed
    }

    /// The characters below the title that do not stand in the box `id`, with the line breaks between the boxes.
    fn chars_beside(&self, id: &str) -> usize {
        let boxes: usize = self
            .boxes
            .iter()
            .map(|named| {
                let text = if named.id == id {
                    0
                } else {
                    named.entry.text.chars().count()
                };
                // the colon, a line break, and a blank line to the next one
                named.name.chars().count() + MARK_CHARS_MAX + text + 4
            })
            .sum();
        boxes + self.own.text.chars().count()
    }

    pub(crate) fn title(&self) -> &str {
        &self.title.text
    }

    /// The title as an issue has it, with the hidden characters of another one's visible.
    pub(crate) fn issue_title(&self) -> Cow<'_, str> {
        if self.title.is_foreign {
            visible_line(&self.title.text)
        } else {
            Cow::Borrowed(&self.title.text)
        }
    }

    /// Everything below the title: who wrote that if not the person, each filled box under its name, then the person's
    /// own words.
    pub(crate) fn text(&self) -> String {
        self.joined(str::to_owned, |entry| entry.text.clone())
    }

    /// [`Self::text`] as Markdown: what another one wrote stays text in it, the person's own words are as they typed them.
    pub(crate) fn issue_text(&self) -> String {
        self.joined(code, |entry| {
            if entry.is_foreign {
                fenced(&entry.text)
            } else {
                entry.text.clone()
            }
        })
    }

    fn joined(&self, name: impl Fn(&str) -> String, text: impl Fn(&Entry) -> String) -> String {
        let title = self.title.by.as_ref().filter(|_| !self.title.is_empty());
        let title = title.map(|by| t!("words-title-by", by = name(by)));
        let boxes = self.boxes.iter().filter(|named| !named.entry.is_empty());
        let boxes = boxes.map(|named| {
            let head = match &named.entry.by {
                Some(by) => t!("words-name-by", name = named.name.as_str(), by = name(by)),
                None => named.name.clone(),
            };
            format!("{head}:\n{}", text(&named.entry))
        });
        let own = (!self.own.is_empty()).then(|| self.own.text.clone());
        let all = title.into_iter().chain(boxes).chain(own);
        all.collect::<Vec<_>>().join("\n\n")
    }

    /// Whether nothing is written.
    pub(crate) fn is_empty(&self) -> bool {
        self.title.is_empty()
            && self.own.is_empty()
            && self.boxes.iter().all(|named| named.entry.is_empty())
    }

    /// Whether the person wrote some of it.
    pub(crate) fn has_own(&self) -> bool {
        let mut all = [&self.title, &self.own]
            .into_iter()
            .chain(self.boxes.iter().map(|named| &named.entry));
        all.any(|entry| entry.is_edited && !entry.is_empty())
    }

    pub(crate) fn show(&mut self, ui: &mut Ui) {
        self.title.show(ui, &t!("words-title"), |text| {
            TextEdit::singleline(text).char_limit(TITLE_CHARS_MAX)
        });
        for at in 0..self.boxes.len() {
            let id = self.boxes.get(at).map(|named| named.id.clone());
            let room = WORDS_CHARS_MAX.saturating_sub(self.chars_beside(&id.unwrap_or_default()));
            if let Some(Named { id, name, entry }) = self.boxes.get_mut(at) {
                ui.push_id(&*id, |ui| {
                    entry.show(ui, name, |text| {
                        TextEdit::multiline(text)
                            .desired_rows(FILLED_ROWS)
                            .char_limit(room)
                    });
                });
            }
        }
        let own = self.own.text.chars().count();
        // no box has an empty id, so this counts them all
        let room = WORDS_CHARS_MAX.saturating_sub(self.chars_beside("") - own);
        self.own.show(ui, &t!("words-text"), |text| {
            TextEdit::multiline(text)
                .hint_text(t!("words-hint"))
                .desired_rows(WORDS_ROWS)
                .char_limit(room)
        });
    }
}

impl Entry {
    fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// Writes the first `chars_max` characters of `text`, unless the person changed it. Says whether that made a
    /// difference.
    fn fill(&mut self, by: &str, text: String, chars_max: usize) -> bool {
        if self.is_edited || self.text == text {
            return false;
        }
        self.text = match text.char_indices().nth(chars_max) {
            Some((end, _)) => text.get(..end).unwrap_or_default().to_owned(),
            None => text,
        };
        self.by = Some(by.to_owned());
        self.is_foreign = true;
        true
    }

    fn show(&mut self, ui: &mut Ui, name: &str, field: impl FnOnce(&mut String) -> TextEdit<'_>) {
        if text_box(ui, name, field(&mut self.text)) {
            self.is_edited = true;
            self.by = None;
            // what is typed into an empty box is the person's alone
            self.is_foreign &= !self.text.is_empty();
        }
        if let Some(by) = &self.by {
            hint(ui, t!("words-by", by = by.as_str()));
        }
        hidden_characters(ui, &self.text);
    }
}

/// `field` as wide as the window under its name. Says whether the person changed it.
pub(crate) fn text_box(ui: &mut Ui, name: &str, field: TextEdit<'_>) -> bool {
    let label = ui.muted_label(name);
    let field = ui
        .add(field.desired_width(f32::INFINITY))
        .labelled_by(label.id);
    let edge = Tokens::of_ui(ui).colors.focus;
    focus_edge(ui, &field, edge);
    field.changed()
}

/// A text box does not show characters without a shape. Where `text` has some, all of it follows with them visible.
pub(crate) fn hidden_characters(ui: &mut Ui, text: &str) {
    if let Cow::Owned(shown) = visible_text(text) {
        hint(ui, t!("hidden-characters"));
        Rows::of_text(&shown).show(ui, Click::Nothing);
    }
}
