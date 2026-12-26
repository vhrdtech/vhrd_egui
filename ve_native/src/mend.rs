//! The app's file of saved state cut short, such as by a crash while eframe wrote it or a power cut (PLT-28).
//!
//! eframe starts with nothing when the file does not parse, and the next save writes over it. So before the file is
//! opened, [`mend`] puts it in order: the entries that are whole stay, those lost come from the copy made at the last
//! start that found a good file, and the file as it was found stays beside it.

use std::collections::BTreeMap;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// A larger file is left to eframe as it is.
const FILE_BYTES_MAX: u64 = 64 * 1024 * 1024;

pub(crate) type Values = BTreeMap<String, String>;

/// Where eframe keeps the state of the app `app_id`, `path` when the app's options name a file.
pub(crate) fn file(app_id: &str, path: Option<&Path>) -> Option<PathBuf> {
    match path {
        Some(path) => Some(path.to_owned()),
        None => Some(eframe::storage_dir(app_id)?.join("app.ron")),
    }
}

/// Makes the file at `path` one that parses; what it holds, `None` when there is no file. Failing that the app starts as
/// eframe has it.
pub(crate) fn mend(path: &Path) -> Option<Values> {
    let bytes = match read(path) {
        Ok(bytes) => bytes?,
        Err(error) => {
            log::warn!("{}: {error}", path.display());
            return None;
        }
    };
    let before = beside(path, "before");
    let (values, copied) = match std::str::from_utf8(&bytes).map(ron::from_str::<Values>) {
        Ok(Ok(values)) => {
            let copied = match read(&before) {
                Ok(Some(old)) if old == bytes => Ok(()),
                _ => write(&before, &bytes),
            };
            (values, copied)
        }
        _ => {
            log::warn!("{}: cut short, mended", path.display());
            let copied = write(&beside(path, "unread"), &bytes);
            let values = mended(&bytes, last_start(&before));
            (values.clone(), copied.and_then(|()| save(path, &values)))
        }
    };
    if let Err(error) = copied {
        log::warn!("{}: {error}", path.display());
    }
    Some(values)
}

/// The whole entries of `cut`, the others from `before`, marked as mended.
fn mended(cut: &[u8], before: Values) -> Values {
    let mut values = before;
    values.extend(whole_entries(cut));
    values.insert(crate::MENDED_KEY.to_owned(), "yes".to_owned());
    values
}

fn last_start(before: &Path) -> Values {
    let bytes = read(before).ok().flatten().unwrap_or_default();
    let text = std::str::from_utf8(&bytes).unwrap_or_default();
    ron::from_str(text).unwrap_or_default()
}

/// The entries of a map of strings in RON up to where `cut` ends or stops making sense.
fn whole_entries(cut: &[u8]) -> Values {
    let text = match std::str::from_utf8(cut) {
        Ok(text) => text,
        Err(e) => std::str::from_utf8(&cut[..e.valid_up_to()]).unwrap_or_default(),
    };
    let mut values = Values::new();
    let Some(mut rest) = text.trim_start().strip_prefix('{') else {
        return values;
    };
    while let Some((key, after)) = string(rest) {
        let Some((value, after)) = after.trim_start().strip_prefix(':').and_then(string) else {
            break;
        };
        values.insert(key, value);
        let Some(after) = after.trim_start().strip_prefix(',') else {
            break;
        };
        rest = after;
    }
    values
}

/// The string literal `text` starts with, and what comes after it.
fn string(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let inner = text.strip_prefix('"')?;
    let mut is_escaped = false;
    let end = inner.find(|c| match c {
        _ if is_escaped => {
            is_escaped = false;
            false
        }
        '\\' => {
            is_escaped = true;
            false
        }
        c => c == '"',
    })?;
    // with both quotes
    let (literal, after) = text.split_at(end + 2);
    Some((ron::from_str(literal).ok()?, after))
}

/// The file at `path`; `None` when there is none.
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
        Ok(file) if file.len() > FILE_BYTES_MAX => {
            return Err(io::Error::other(format!(
                "{} bytes, more than {FILE_BYTES_MAX}",
                file.len()
            )));
        }
        Ok(_) => {}
    }
    std::fs::read(path).map(Some)
}

/// `path` with `.name` after it.
fn beside(path: &Path, name: &str) -> PathBuf {
    let mut file = path.as_os_str().to_owned();
    file.push(".");
    file.push(name);
    file.into()
}

/// Saves `values` to `path` as eframe does.
pub(crate) fn save(path: &Path, values: &Values) -> io::Result<()> {
    let text = ron::ser::to_string_pretty(values, ron::ser::PrettyConfig::default())
        .map_err(io::Error::other)?;
    write(path, text.as_bytes())
}

/// Writes next to the file first, down to the disk: a crash or a power cut leaves the old one or the new one whole.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let next = beside(path, "next");
    let mut file = std::fs::File::create(&next)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&next, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("ve_native-mend-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }

        fn state(&self) -> PathBuf {
            self.0.join("app.ron")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn values(pairs: &[(&str, &str)]) -> Values {
        let own = |(k, v): &(&str, &str)| ((*k).to_owned(), (*v).to_owned());
        pairs.iter().map(own).collect()
    }

    #[test]
    fn a_file_cut_anywhere_keeps_its_whole_entries_and_the_rest_from_the_last_start() {
        let folder = Folder::new("cut");
        let path = folder.state();
        let old = values(&[("a", "old a"), ("b", "old \"b\"\\"), ("c", "old c")]);
        save(&path, &old).expect("saved");
        assert_eq!(mend(&path).as_ref(), Some(&old), "a good file stays");

        let new = values(&[("a", "new a"), ("b", "new: \"b\",\n\\"), ("c", "ünd c")]);
        save(&path, &new).expect("saved");
        let whole = std::fs::read(&path).expect("there");
        let mut kept = Vec::new();
        for end in 0..whole.len() - 1 {
            std::fs::write(&path, &whole[..end]).expect("written");
            let mut got = mend(&path).expect("a file");
            assert!(got.remove(crate::MENDED_KEY).is_some(), "cut at {end}");
            let is_new = |key: &str| got[key] == new[key];
            assert!(got.iter().all(|(k, v)| *v == new[k] || *v == old[k]));
            assert_eq!(got.len(), 3, "cut at {end}: every entry is there");
            kept.push(["a", "b", "c"].map(is_new));
            let on_disk: Values =
                ron::from_str(&std::fs::read_to_string(&path).expect("there")).expect("parses");
            assert_eq!(on_disk["a"], got["a"], "eframe reads the mended file");
            assert_eq!(
                std::fs::read(beside(&path, "unread")).expect("kept"),
                &whole[..end]
            );
        }
        assert_eq!(kept.first(), Some(&[false; 3]));
        assert!(kept.contains(&[true, false, false]));
        assert!(kept.contains(&[true, true, false]));
    }

    #[test]
    fn a_file_of_zeros_is_as_at_the_last_start_and_no_file_is_a_first_start() {
        let folder = Folder::new("zeros");
        let path = folder.state();
        assert_eq!(mend(&path), None);
        let old = values(&[("a", "1")]);
        save(&path, &old).expect("saved");
        mend(&path);
        std::fs::write(&path, [0; 40]).expect("written");
        let got = mend(&path).expect("a file");
        assert_eq!(got["a"], "1");

        std::fs::remove_file(&path).expect("removed");
        assert_eq!(mend(&path), None, "a file the person took away stays away");
    }
}
