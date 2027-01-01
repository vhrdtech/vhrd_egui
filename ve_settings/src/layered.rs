//! [`Layered`]: the settings from their layers, and their rows on the settings panel.

use egui::Ui;
use serde::Serialize;
use vc_settings::{Edit, Entry, Key, Layer, Loaded, Problem, SaveError, Settings, Shown, Tool};
use ve_theme::settings::{Setting, SettingsUi};

use crate::choices::{self, Choice};
use crate::row::{self, Changed};
use crate::sources::{NO_USER_FILE, Sources, WriteError};

/// The settings of a tool from their layers, and the rows that show and change them.
#[derive(Debug)]
pub struct Layered<T> {
    tool: Tool<T>,
    keys: Vec<Key>,
    /// What each of `keys` can be, where that is one of a few texts.
    choices: Vec<Vec<Choice>>,
    sources: Sources,
    loaded: Loaded<T>,
    /// The settings whose Reset writes the default instead of taking the line out of the file, each with its default.
    written: Vec<(String, Shown)>,
    /// Transient: the changes on the rows that were not saved, for the app to say.
    failed: Vec<WriteError>,
}

impl<T: Settings> Layered<T> {
    /// The settings of `tool` from `sources`; a bad value is left out and named in [`Self::problems`].
    pub fn load(tool: Tool<T>, sources: Sources) -> Self {
        let loaded = sources.layers(&tool).resolve();
        let keys = tool.keys();
        let choices = keys.iter().map(|k| choices::of(tool.schema(), k)).collect();
        Self {
            tool,
            keys,
            choices,
            sources,
            loaded,
            written: Vec::new(),
            failed: Vec::new(),
        }
    }

    /// Has Reset on the row of `key` write the default into the user's file, for a setting where "the file says the
    /// default" is a choice and "no file says anything" is none.
    ///
    /// # Panics
    ///
    /// `key` is no setting with a default.
    #[must_use]
    pub fn reset_writes(mut self, key: &str) -> Self {
        let defaults = Sources::default().layers(&self.tool).resolve().entries;
        let default = defaults.into_iter().find(|e| e.key == key);
        let default = default
            .map(|e| e.value)
            .filter(|v| matches!(v, Shown::Value(_)));
        let default = default.unwrap_or_else(|| panic!("{key} is no setting with a default"));
        self.written.push((key.to_owned(), default));
        self
    }

    /// The defaults of `tool` alone, without files, variables or flags: a test, the web.
    pub fn defaults(tool: Tool<T>) -> Self {
        Self::load(tool, Sources::default())
    }

    /// The settings in use.
    pub fn settings(&self) -> &T {
        &self.loaded.settings
    }

    /// What was skipped or left out on the way: a key this version does not know, a bad value, a bad file.
    pub fn problems(&self) -> &[Problem] {
        &self.loaded.problems
    }

    /// Every setting with its value and the place it came from, in the order of the type.
    pub fn entries(&self) -> &[Entry] {
        &self.loaded.entries
    }

    /// Sets `key` to `value` in the user's file, then loads the layers again.
    ///
    /// # Errors
    ///
    /// [`WriteError::NoUserFile`] without one, [`WriteError::Save`] when the value is wrong or the file cannot be
    /// read or written; the file stays as it was.
    pub fn set(&mut self, key: &str, value: impl Serialize) -> Result<(), WriteError> {
        self.write(|edit| edit.set(key, value).map(drop))
    }

    /// Sets `key` to `text` as a person types it, read as its variable is: `true`, `8080`.
    ///
    /// # Errors
    ///
    /// As [`Self::set`].
    pub fn set_text(&mut self, key: &str, text: &str) -> Result<(), WriteError> {
        self.write(|edit| edit.set_text(key, text).map(drop))
    }

    /// Takes `key` out of the user's file, so the layers below decide it again.
    ///
    /// # Errors
    ///
    /// As [`Self::set`].
    pub fn unset(&mut self, key: &str) -> Result<(), WriteError> {
        self.write(|edit| edit.unset(key).map(drop))
    }

    /// The changes on the rows that were not saved since the last call.
    pub fn take_failed(&mut self) -> Vec<WriteError> {
        std::mem::take(&mut self.failed)
    }

    /// Declares the category `section` on the panel, titled `title` and about `about`, with a row per setting
    /// under `section` (`net` holds `net.port`, `net.tls`).
    pub fn category(&mut self, s: &mut SettingsUi<'_>, section: &str, title: &str, about: &str) {
        self.category_with_below(s, (section, title, about), &mut |_, _| ());
    }

    /// [`Self::category`] of `(section, title, about)`, with `below` drawing under the control of each row, as
    /// [`Self::rows_with_below`] says.
    pub fn category_with_below(
        &mut self,
        s: &mut SettingsUi<'_>,
        (section, title, about): (&str, &str, &str),
        below: &mut dyn FnMut(&mut Ui, &Entry),
    ) {
        s.category(section, title, about, |s| {
            self.rows_with_below(s, section, below);
        });
    }

    /// Declares a row per setting under `section`, in the category or section the caller is in; every setting
    /// for an empty `section`.
    pub fn rows(&mut self, s: &mut SettingsUi<'_>, section: &str) {
        self.rows_with_below(s, section, &mut |_, _| ());
    }

    /// [`Self::rows`], with `below` drawing under the control of each row: a second value of the setting that lies
    /// outside these layers, which of the two holds, and how to change it. It gets the row's entry, with the value
    /// and the origin of these layers. A row that it draws nothing for looks as without it. What it draws stays on
    /// where the row itself is off, and it gives its controls names of their own. What a click there changes is the
    /// app's: this crate neither reads nor keeps the second value.
    pub fn rows_with_below(
        &mut self,
        s: &mut SettingsUi<'_>,
        section: &str,
        below: &mut dyn FnMut(&mut Ui, &Entry),
    ) {
        let inside = |e: &&Entry| {
            section.is_empty()
                || e.key
                    .strip_prefix(section)
                    .is_some_and(|k| k.starts_with('.'))
        };
        let entries: Vec<Entry> = self.loaded.entries.iter().filter(inside).cloned().collect();
        for entry in &entries {
            self.row(s, entry, below);
        }
    }

    fn write(
        &mut self,
        change: impl FnOnce(&mut Edit<'_, T>) -> Result<(), SaveError>,
    ) -> Result<(), WriteError> {
        let path = self.sources.user_file().ok_or(WriteError::NoUserFile)?;
        let mut edit = self
            .tool
            .edit_file(Layer::User, path)
            .map_err(WriteError::Save)?;
        change(&mut edit).map_err(WriteError::Save)?;
        edit.save().map_err(WriteError::Save)?;
        self.loaded = self.sources.layers(&self.tool).resolve();
        Ok(())
    }

    /// The row of `entry`: made from its key's doc line and default, its origin and its problem, with what `below`
    /// draws under its control.
    fn row(
        &mut self,
        s: &mut SettingsUi<'_>,
        entry: &Entry,
        below: &mut dyn FnMut(&mut Ui, &Entry),
    ) {
        let nth = self.keys.iter().position(|k| k.key == entry.key);
        let declared = nth.and_then(|nth| self.keys.get(nth));
        let choices = nth.and_then(|nth| self.choices.get(nth));
        let choices = choices.map_or(&[][..], Vec::as_slice);
        let origin = entry.origin.to_string();
        let problem = self
            .loaded
            .problems
            .iter()
            .find(|p| p.key == entry.key)
            .map(ToString::to_string);
        let why = self.why_fixed(entry);
        let mut setting = Setting::new(&entry.key, &entry.key)
            .description(declared.map(|k| k.doc.as_str()).unwrap_or_default())
            .tooltip(format!("{}: from the {origin}", entry.key))
            .problem(problem)
            .disabled_because(why.clone())
            .modified(entry.origin.layer == Layer::User && !self.is_written_default(entry));
        if let Some(key) = declared {
            setting = setting.keywords(&[key.env.as_str()]);
            if let Some(default) = key.default.as_deref() {
                setting = setting.default_text(default);
            }
        }
        let control = |ui: &mut Ui| row::control(ui, (entry, choices), &origin, why.as_deref());
        let Some((row, ())) = s.row_with_below(setting, control, |ui| below(ui, entry)) else {
            return;
        };
        let done = match &row.inner {
            _ if row.reset_clicked => Some(self.reset(&entry.key)),
            Changed::Switched(on) => Some(self.set(&entry.key, on)),
            Changed::Picked(text) => Some(self.set(&entry.key, text)),
            Changed::Typed(r) => r
                .committed
                .as_deref()
                .map(|text| self.set_text(&entry.key, text)),
            Changed::Nothing => None,
        };
        if let Some(Err(error)) = done {
            if let Changed::Typed(r) = &row.inner {
                r.refuse(&r.response.ctx);
            }
            self.failed.push(error);
        }
    }

    /// Puts the default of `key` back: without its line in the user's file, or with the default in it.
    fn reset(&mut self, key: &str) -> Result<(), WriteError> {
        let written = self.written.iter().find(|(k, _)| k == key);
        match written.map(|(_, default)| default.clone()) {
            Some(Shown::Value(default)) => self.set(key, default),
            _ => self.unset(key),
        }
    }

    /// Whether `entry` holds the default that its Reset writes, so that nothing is left to reset.
    fn is_written_default(&self, entry: &Entry) -> bool {
        self.written
            .iter()
            .any(|(key, default)| *key == entry.key && entry.value == *default)
    }

    /// Why the row of `entry` cannot change it: no user file, or a later layer that wins over it.
    fn why_fixed(&self, entry: &Entry) -> Option<String> {
        if self.sources.user_file().is_none() {
            return Some(NO_USER_FILE.to_owned());
        }
        (entry.origin.layer > Layer::User).then(|| {
            format!(
                "Comes from the {}, which wins over your settings file: change it there",
                entry.origin
            )
        })
    }
}
