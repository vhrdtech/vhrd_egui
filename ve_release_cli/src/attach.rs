//! `--attach NAME=FILE`: a text that a manifest carries for the app, as `ve-release manifest` and `ve-release attach`
//! take it.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use ve_release::manifest::{ATTACHED_MAX, AttachError, Attached};

/// Why a file cannot be attached.
#[derive(Debug)]
pub(crate) enum AttachFileError {
    /// It could not be read, or is no UTF-8.
    Read { path: PathBuf, source: io::Error },
    /// Its name or its size is refused.
    Refused { name: String, source: AttachError },
}

/// `NAME=FILE` as its two halves.
pub(crate) fn parse_attachment(s: &str) -> Result<(String, PathBuf), String> {
    match s.split_once('=') {
        Some((name, file)) if !name.is_empty() && !file.is_empty() => {
            Ok((name.to_owned(), PathBuf::from(file)))
        }
        _ => Err(format!("{s:?} is not NAME=FILE")),
    }
}

/// Puts the text of each of `files` under its name, in place of one that is there.
pub(crate) fn attach(
    attached: &mut Attached,
    files: &[(String, PathBuf)],
) -> Result<(), AttachFileError> {
    for (name, path) in files {
        let text = read(path).map_err(|source| AttachFileError::Read {
            path: path.clone(),
            source,
        })?;
        attached
            .put(name, &text)
            .map_err(|source| AttachFileError::Refused {
                name: name.clone(),
                source,
            })?;
    }
    Ok(())
}

/// The text of the file at `path`; of a longer one than fits, one byte more than fits.
fn read(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    File::open(path)?
        .take(ATTACHED_MAX.0 + 1)
        .read_to_string(&mut text)?;
    Ok(text)
}

impl fmt::Display for AttachFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, .. } => write!(f, "{}", path.display()),
            Self::Refused { name, .. } => write!(f, "{name:?} cannot be attached"),
        }
    }
}

impl std::error::Error for AttachFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Refused { source, .. } => Some(source),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_attached_as_it_is_and_a_bad_one_is_refused() {
        let dir = tempfile::tempdir().expect("a scratch dir");
        let path = |name: &str, text: &[u8]| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).expect("a file");
            path
        };
        let mut attached = Attached::default();
        let good = path("good", b"one\ntwo\n");
        attach(&mut attached, &[("list".to_owned(), good.clone())]).expect("attached");
        assert_eq!(attached.get("list"), Some("one\ntwo\n"));

        let room = usize::try_from(ATTACHED_MAX.0).expect("a size");
        let large = path("large", &vec![b'a'; room + 1]);
        for (name, file) in [
            ("list", large),
            ("list", path("bytes", &[0xff, 0xfe])),
            ("list", dir.path().join("missing")),
            ("A List", good),
        ] {
            assert!(
                attach(&mut attached, &[(name.to_owned(), file.clone())]).is_err(),
                "{name}={}",
                file.display()
            );
        }
        assert_eq!(attached.get("list"), Some("one\ntwo\n"));
    }

    #[test]
    fn an_attachment_is_a_name_and_a_file() {
        assert_eq!(
            parse_attachment("list=a/b=c"),
            Ok(("list".to_owned(), PathBuf::from("a/b=c")))
        );
        for bad in ["list", "=file", "list=", ""] {
            assert!(parse_attachment(bad).is_err(), "{bad}");
        }
    }
}
