//! The app's own settings in eframe's storage, read field by field (CHR-72): [`Saved`] in place of
//! `eframe::get_value` and `eframe::set_value`, in the same format under the same key.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use ve_shell::saved::{self, Carried, Reading, Unread};

/// A value the app keeps in eframe's storage, such as its settings.
///
/// A field that does not read is that of `T::default()`, the others stay; one a newer build wrote goes back into the
/// storage with the next save. Of a `T` that does not read whole, a field holding an enum's variant is reset too: the
/// storage's format does not tell its name to a reader that does not know the type.
///
/// ```ignore
/// let mut settings = Saved::<Settings>::load(cc.storage, eframe::APP_KEY);
/// settings.tell(shell.chrome_mut()); // names what was reset, in one message
/// settings.value.volume = 3;
/// settings.save(storage); // in `save` of the app
/// ```
#[derive(Clone, Debug)]
pub struct Saved<T> {
    /// The value.
    pub value: T,
    key: &'static str,
    carried: Carried,
    unread: Vec<Unread>,
}

impl<T: Default + Serialize + DeserializeOwned> Saved<T> {
    /// The value saved under `key`, `T::default()` without one.
    pub fn load(storage: Option<&dyn eframe::Storage>, key: &'static str) -> Self {
        let mut own = Self {
            value: T::default(),
            key,
            carried: Carried::default(),
            unread: Vec::new(),
        };
        let Some((storage, text)) = storage.and_then(|s| Some((s, s.get_string(key)?))) else {
            return own;
        };
        let Some(mut saved) = eframe::get_value::<Value>(storage, key) else {
            let lost = Unread::new(Vec::new(), Value::String(text), "not the format of a save");
            own.unread.push(lost.named(ve_i18n::t!("reset-settings")));
            return own;
        };
        if let Some(whole) = eframe::get_value::<T>(storage, key)
            && let Ok(Value::Object(whole)) = serde_json::to_value(whole)
            && let Some(saved) = saved.as_object_mut()
        {
            // read by its type, the text says more: an enum's variant has its name
            saved.extend(whole);
        }
        let carried = storage.get_string(&carried_key(key));
        let carried = carried.as_deref().map(Carried::from_text);
        let read = serde_json::to_value(&own.value)
            .and_then(|fresh| saved::read(saved, &carried.unwrap_or_default(), &fresh));
        match read {
            Ok(Reading {
                value,
                carried,
                unread,
            }) => {
                own.value = value;
                own.carried = carried;
                own.unread = unread;
            }
            Err(e) => log::error!("the default of what is saved under {key} does not read: {e}"),
        }
        own
    }

    /// Hands what did not read to `shell`, which keeps the old values and names them in one message.
    pub fn tell(&mut self, shell: &mut ve_shell::Shell) {
        shell.keep_unread(self.key, std::mem::take(&mut self.unread));
    }

    /// Saves the value, and beside it what another build saved.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, self.key, &self.value);
        let key = carried_key(self.key);
        if self.carried.is_empty() {
            if storage.get_string(&key).is_some() {
                storage.remove_string(&key);
            }
            return;
        }
        match self.carried.to_text() {
            Ok(text) => storage.set_string(&key, text),
            Err(e) => log::warn!("what another build saved under {} is lost: {e}", self.key),
        }
    }
}

fn carried_key(key: &str) -> String {
    format!("{key}_carried")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde::Deserialize;

    use super::*;

    #[derive(Default)]
    struct Store(HashMap<String, String>);

    impl eframe::Storage for Store {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    enum Mode {
        #[default]
        Slow,
        Fast,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Settings {
        folder: Option<String>,
        mode: Mode,
        volume: u8,
    }

    /// The next release's, with a field more and a wider volume.
    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Newer {
        folder: Option<String>,
        mode: Mode,
        volume: f32,
        theme: Option<String>,
    }

    #[test]
    fn a_newer_builds_settings_survive_an_older_ones_save() {
        let newer = Newer {
            folder: Some("/a \"b\"".into()),
            mode: Mode::Slow,
            volume: 2.5,
            theme: Some("night".into()),
        };
        let mut store = Store::default();
        eframe::set_value(&mut store, "app", &newer);

        let mut older = Saved::<Settings>::load(Some(&store), "app");
        assert_eq!(older.value.folder, newer.folder, "the others stay");
        assert_eq!(older.value.volume, 0);
        assert!(older.unread.iter().any(|u| u.name == "volume"));
        older.value.folder = Some("/c".into());
        older.save(&mut store);

        let again = Saved::<Newer>::load(Some(&store), "app").value;
        assert_eq!(again.folder.as_deref(), Some("/c"));
        assert_eq!((again.volume, again.theme), (2.5, newer.theme));
    }

    #[test]
    fn what_reads_whole_is_what_eframe_reads() {
        let settings = Settings {
            folder: Some("/a".into()),
            mode: Mode::Fast,
            volume: 7,
        };
        let mut store = Store::default();
        eframe::set_value(&mut store, "app", &settings);
        let saved = Saved::<Settings>::load(Some(&store), "app");
        assert_eq!(saved.value, settings);
        assert_eq!(saved.unread, []);
        let before = store.0.clone();
        saved.save(&mut store);
        assert_eq!(store.0, before, "no key more");
    }

    #[test]
    fn a_text_that_is_no_save_is_reported_whole() {
        let mut store = Store::default();
        eframe::Storage::set_string(&mut store, "app", "(folder:Some(".into());
        let saved = Saved::<Settings>::load(Some(&store), "app");
        assert_eq!(saved.value, Settings::default());
        assert_eq!(saved.unread[0].value, Value::from("(folder:Some("));
    }
}
