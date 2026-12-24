//! What a report is made of.

use std::borrow::Cow;

use crate::UtcSeconds;

/// A bug report: who made it, when, and its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The app. In a report from outside this is a claim of its sender.
    pub app: App,
    /// When it was made, by the clock of its maker.
    pub time: UtcSeconds,
    /// Its parts, in the order they are shown.
    pub parts: Vec<Part>,
}

/// The app that made a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// Its id, which starts the file's name: `a-z`, `0-9`, `-`, `_` and `.`, the first a letter or digit.
    pub id: String,
    /// Its version.
    pub version: String,
    /// The git commit it was built from, or `unknown`.
    pub commit: String,
}

/// One part of a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its name for code, one per report; the same letters as in [`App::id`].
    pub id: String,
    /// Its name for people, one line.
    pub title: String,
    /// What it holds.
    pub kind: Kind,
    /// Whether it goes into the file. A part that is off leaves no trace there; a part that was read is on.
    pub on: bool,
    /// Its content.
    pub body: Body,
}

/// What a part holds, which decides whether it starts switched on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Facts about the app and the system.
    Plain,
    /// Data the app recorded: signals, files, a picture with them in it.
    Recorded,
    /// Text of a terminal, which can hold anything typed or printed there. Also for content nobody described.
    Terminal,
}

/// The content of a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// Text.
    Text(String),
    /// Lines, as of a log.
    Lines(Vec<String>),
    /// Named values.
    Fields(Vec<Field>),
    /// A PNG file. [`png::rgba`](crate::png::rgba) gives its pixels.
    Png(Vec<u8>),
    /// A type of the app's own, with the text that shows all of it to those who do not know the type.
    Own {
        /// The type's bytes. From a report of a stranger they are as hostile as the rest.
        bytes: Vec<u8>,
        /// What the bytes say, as text.
        text: String,
    },
}

/// A named value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// Its value.
    pub value: String,
}

impl Part {
    /// A part, switched on unless it holds [`Kind::Terminal`].
    pub fn new(id: impl Into<String>, title: impl Into<String>, kind: Kind, body: Body) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            kind,
            on: kind != Kind::Terminal,
            body,
        }
    }
}

impl Report {
    /// `APP-report-DATE-TIME.zip`, the time in UTC.
    pub fn file_name(&self) -> String {
        format!("{}-report-{}.zip", self.app.id, self.time.stamp())
    }
}

impl Body {
    /// The whole body as text; `None` for a picture.
    ///
    /// A line or a field is one line of it: a line break inside one becomes `␊`, as
    /// [`visible_line`](crate::visible_line) shows it, so that it cannot pass for another. A text keeps its line breaks.
    pub fn text(&self) -> Option<Cow<'_, str>> {
        match self {
            Self::Text(text) | Self::Own { text, .. } => Some(Cow::Borrowed(text)),
            Self::Lines(lines) => {
                let mut text = String::with_capacity(self.text_bytes());
                for line in lines {
                    push_row(&mut text, line);
                    text.push('\n');
                }
                Some(Cow::Owned(text))
            }
            Self::Fields(fields) => {
                let mut text = String::with_capacity(self.text_bytes());
                for Field { name, value } in fields {
                    push_row(&mut text, name);
                    text.push_str(": ");
                    push_row(&mut text, value);
                    text.push('\n');
                }
                Some(Cow::Owned(text))
            }
            Self::Png(_) => None,
        }
    }

    /// The length of [`Self::text`], without making it.
    pub(crate) fn text_bytes(&self) -> usize {
        match self {
            Self::Text(text) | Self::Own { text, .. } => text.len(),
            Self::Lines(lines) => lines.iter().map(|line| row_bytes(line) + 1).sum(),
            Self::Fields(fields) => fields
                .iter()
                .map(|field| row_bytes(&field.name) + row_bytes(&field.value) + 3)
                .sum(),
            Self::Png(_) => 0,
        }
    }
}

/// What a line break inside a row is shown as.
const ROW_BREAK: char = '\u{240a}';

/// Appends `row` to `text` with its line breaks marked.
fn push_row(text: &mut String, row: &str) {
    text.extend(row.chars().map(|c| if c == '\n' { ROW_BREAK } else { c }));
}

/// The bytes [`push_row`] appends for `row`.
fn row_bytes(row: &str) -> usize {
    row.len() + row.matches('\n').count() * (ROW_BREAK.len_utf8() - 1)
}
