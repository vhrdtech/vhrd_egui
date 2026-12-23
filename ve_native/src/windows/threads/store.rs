//! The app's saved state, one file for all windows: eframe's own, in its place and format.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::windows::lock;

struct File {
    path: PathBuf,
    values: BTreeMap<String, String>,
    is_dirty: bool,
    writer: Option<JoinHandle<()>>,
}

/// Shared by the windows. A call holds the lock for one value; the file is written on a thread.
#[derive(Clone)]
pub(super) struct Store(Arc<Mutex<File>>);

impl Store {
    pub(super) fn open(app_id: &str, path: Option<PathBuf>) -> Option<Self> {
        let path = path.or_else(|| Some(eframe::storage_dir(app_id)?.join("app.ron")))?;
        let values = match std::fs::read_to_string(&path) {
            Ok(text) => ron::from_str(&text).unwrap_or_else(|error| {
                log::warn!("{}: {error}: starting afresh", path.display());
                BTreeMap::new()
            }),
            Err(_) => BTreeMap::new(), // the first start
        };
        Some(Self(Arc::new(Mutex::new(File {
            path,
            values,
            is_dirty: false,
            writer: None,
        }))))
    }

    /// Waits until everything saved is in the file.
    pub(super) fn finish(&mut self) {
        eframe::Storage::flush(self);
        let writer = lock(&self.0).writer.take();
        if writer.is_some_and(|w| w.join().is_err()) {
            log::warn!("the app's state was not saved");
        }
    }
}

/// Writes next to the file first: a crash leaves the old one whole.
fn write(path: &Path, values: &BTreeMap<String, String>) -> Result<(), AppFileError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = ron::ser::to_string_pretty(values, ron::ser::PrettyConfig::default())?;
    let next = path.with_extension("ron.next");
    std::fs::write(&next, text)?;
    std::fs::rename(&next, path)?;
    Ok(())
}

type AppFileError = Box<dyn std::error::Error>;

impl eframe::Storage for Store {
    fn get_string(&self, key: &str) -> Option<String> {
        lock(&self.0).values.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        let mut file = lock(&self.0);
        if file.values.get(key) != Some(&value) {
            file.values.insert(key.to_owned(), value);
            file.is_dirty = true;
        }
    }

    fn remove_string(&mut self, key: &str) {
        let mut file = lock(&self.0);
        file.is_dirty |= file.values.remove(key).is_some();
    }

    fn flush(&mut self) {
        let mut file = lock(&self.0);
        if !std::mem::take(&mut file.is_dirty) {
            return;
        }
        let (path, values) = (file.path.clone(), file.values.clone());
        let before = file.writer.take();
        let writer = std::thread::Builder::new()
            .name("save".to_owned())
            .spawn(move || {
                // a panic there was logged as one
                let _ = before.map(JoinHandle::join);
                if let Err(error) = write(&path, &values) {
                    log::warn!("{}: {error}", path.display());
                }
            });
        match writer {
            Ok(writer) => file.writer = Some(writer),
            Err(error) => {
                file.is_dirty = true;
                log::warn!("no thread to save the app's state on: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::Storage as _;

    use super::*;

    #[test]
    fn what_one_window_saves_is_in_the_file_for_the_next_start() {
        let dir = std::env::temp_dir().join(format!("ve_native-store-{}", std::process::id()));
        let path = dir.join("app.ron");
        let open = || Store::open("unused", Some(path.clone())).expect("the path is given");
        let mut main = open();
        let mut other = main.clone();
        main.set_string("main", "1".to_owned());
        other.set_string("other", "a \"quoted\"\nline".to_owned());
        main.flush();
        other.set_string("main", "2".to_owned());
        main.finish();
        let again = open();
        assert_eq!(again.get_string("main").as_deref(), Some("2"));
        assert_eq!(
            again.get_string("other").as_deref(),
            Some("a \"quoted\"\nline")
        );
        std::fs::remove_dir_all(&dir).expect("remove the test's folder");
    }
}
