//! The signing key: a stock minisign secret key, encrypted, from a file, a pipe or a KeePassXC database, and the keys
//! an app trusts. Neither a password nor the key is ever printed, logged, written, passed as an argument or put into
//! the environment.

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use minisign::{PublicKey, SecretKey};
use vc_prompt::Zeroizing;
use vc_release_key::{Attachment, KeyError, KeyText};
use ve_release::manifest::{self, Keys, Signer};

use super::args::KeyArgs;

/// The longest passphrase accepted, as minisign's own limit.
const PASSPHRASE_MAX: usize = 1024;

/// The release key's public key file in the keys folder.
const RELEASE_PUB: &str = "release.pub";

/// The backup key's public key file in the keys folder.
const BACKUP_PUB: &str = "backup.pub";

/// The `--secret-key` path that reads the secret key from stdin.
const STDIN: &str = "-";

/// The two public keys an app embeds, read from the keys folder, as the app reads them and as minisign keys.
pub(crate) struct TrustedKeys {
    pub(crate) keys: Keys,
    release: PublicKey,
    backup: PublicKey,
}

/// A secret key that opened and is one the app trusts.
pub(crate) struct Opened {
    pub(crate) secret: SecretKey,
    pub(crate) signer: Signer,
}

/// The signing key before the slow steps: open already, or as far as it goes without a person.
pub(crate) enum Key {
    /// Opened with the passphrase from stdin.
    Opened(Box<Opened>),
    /// Read, still encrypted: a person types its password.
    Sealed {
        text: KeyText,
        /// Where it was read from.
        from: String,
    },
    /// In a KeePassXC database: a person types the database's password, then the key's.
    Attached {
        attachment: Attachment,
        entry: String,
    },
}

/// Why the keys or the passphrase could not be had.
#[derive(Debug)]
pub(crate) enum SecretError {
    /// A key could not be read or opened, or no right password came.
    Key(KeyError),
    /// A public key file holds no minisign public key.
    Public {
        path: PathBuf,
        source: minisign::PError,
    },
    /// The two public keys are refused as an app would refuse them.
    Keys(manifest::KeyError),
    /// The passphrase could not be read.
    Passphrase(io::Error),
    /// The passphrase is empty, longer than [`PASSPHRASE_MAX`] or not text.
    BadPassphrase(&'static str),
    /// The passphrase from stdin does not open the secret key.
    WrongPassphrase,
    /// The opened secret key gives no public key.
    NoPublic(minisign::PError),
    /// The secret key and the passphrase were both to come from stdin.
    BothStdin,
    /// The variable that should hold the database's path is not set, or empty.
    NoVariable { variable: String, entry: String },
    /// The secret key is neither the release key nor the backup key the app trusts.
    NotTrusted,
}

impl TrustedKeys {
    /// Reads [`RELEASE_PUB`] and [`BACKUP_PUB`] from `dir`.
    pub(crate) fn read(dir: &Path) -> Result<Self, SecretError> {
        let release_path = dir.join(RELEASE_PUB);
        let backup_path = dir.join(BACKUP_PUB);
        let release_text = KeyText::from_file(&release_path).map_err(SecretError::Key)?;
        let backup_text = KeyText::from_file(&backup_path).map_err(SecretError::Key)?;
        let keys =
            Keys::new(release_text.as_str(), backup_text.as_str()).map_err(SecretError::Keys)?;
        Ok(Self {
            keys,
            release: public_key(&release_path, release_text.as_str())?,
            backup: public_key(&backup_path, backup_text.as_str())?,
        })
    }

    /// `secret` with which of the two keys it is; any other key is refused.
    pub(crate) fn trust(&self, secret: SecretKey) -> Result<Opened, SecretError> {
        let public = PublicKey::from_secret_key(&secret).map_err(SecretError::NoPublic)?;
        let signer = if public == self.release {
            Signer::Release
        } else if public == self.backup {
            Signer::Backup
        } else {
            return Err(SecretError::NotTrusted);
        };
        Ok(Opened { secret, signer })
    }
}

impl Key {
    /// The key of `args`, as far as it goes without a person: whatever is missing is named here, before the slow
    /// steps. With the passphrase on stdin the key opens at once.
    pub(crate) fn find(args: &KeyArgs, keys: &TrustedKeys) -> Result<Self, SecretError> {
        let Some(path) = &args.secret_key else {
            return Self::attached(args);
        };
        let from_stdin = path.as_os_str() == STDIN;
        if from_stdin && args.passphrase_stdin {
            return Err(SecretError::BothStdin);
        }
        let from = if from_stdin {
            "stdin".to_owned()
        } else {
            path.display().to_string()
        };
        let text = if from_stdin {
            KeyText::from_reader(io::stdin().lock(), from.as_str())
        } else {
            KeyText::from_file(path)
        }
        .map_err(SecretError::Key)?;
        if !args.passphrase_stdin {
            return Ok(Self::Sealed { text, from });
        }
        let passphrase = passphrase_from(io::stdin().lock())?;
        let step = vc_steps::Step::start("Opening the key, slow on purpose");
        let opened = text.open(passphrase).map_err(SecretError::Key)?;
        let opened = keys.trust(opened.ok_or(SecretError::WrongPassphrase)?)?;
        step.done(&format!("Opened {}", opened.signer));
        Ok(Self::Opened(Box::new(opened)))
    }

    fn attached(args: &KeyArgs) -> Result<Self, SecretError> {
        let entry = args.key_entry.clone().unwrap_or_default();
        let name = args.key_attachment.clone().unwrap_or_default();
        let database = match (&args.key_database, &args.key_database_env) {
            (Some(database), _) => database.clone(),
            (None, variable) => {
                let variable = variable.clone().unwrap_or_default();
                database_in(env::var_os(&variable), variable, &entry)?
            }
        };
        let attachment =
            Attachment::new(database, entry.as_str(), name).with_program(&args.keepassxc_cli);
        attachment.check().map_err(SecretError::Key)?;
        Ok(Self::Attached { attachment, entry })
    }
}

/// The database's path in `value`, what the environment has for `variable`.
fn database_in(
    value: Option<OsString>,
    variable: String,
    entry: &str,
) -> Result<PathBuf, SecretError> {
    match value.filter(|v| !v.is_empty()) {
        Some(path) => Ok(path.into()),
        None => Err(SecretError::NoVariable {
            variable,
            entry: entry.to_owned(),
        }),
    }
}

/// The first line of `reader`, without its line end, as a passphrase.
fn passphrase_from(reader: impl Read) -> Result<Zeroizing<String>, SecretError> {
    // two bytes more than the limit hold a passphrase of the limit and its line end; the buffer never grows, which
    // would leave a copy in freed memory
    let mut bytes = Zeroizing::new(Vec::with_capacity(2 * PASSPHRASE_MAX));
    reader
        .take(u64::try_from(PASSPHRASE_MAX + 2).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)
        .map_err(SecretError::Passphrase)?;
    let line_len = bytes
        .iter()
        .position(|&b| b == b'\n')
        .unwrap_or(bytes.len());
    let line = &bytes[..line_len];
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let bad = |why| Err(SecretError::BadPassphrase(why));
    match std::str::from_utf8(line) {
        Err(_) => bad("the passphrase is not text"),
        Ok("") => bad("the passphrase is empty"),
        Ok(text) if text.len() > PASSPHRASE_MAX => bad("the passphrase is too long"),
        Ok(text) => Ok(Zeroizing::new(text.to_owned())),
    }
}

/// The public key of a `minisign.pub` file: its last line, as `ve_release`'s `Keys` reads it.
fn public_key(path: &Path, text: &str) -> Result<PublicKey, SecretError> {
    let line = text.trim().lines().last().unwrap_or_default();
    PublicKey::from_base64(line.trim()).map_err(|source| SecretError::Public {
        path: path.to_owned(),
        source,
    })
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(e) => e.fmt(f),
            Self::Public { path, .. } => {
                write!(f, "{} holds no minisign public key", path.display())
            }
            Self::Keys(e) => write!(f, "the trusted keys: {e}"),
            Self::Passphrase(_) => f.write_str("the passphrase could not be read"),
            Self::BadPassphrase(why) => f.write_str(why),
            Self::WrongPassphrase => {
                f.write_str("the secret key does not open: the passphrase from stdin is wrong")
            }
            Self::NoPublic(_) => f.write_str("the secret key has no public key"),
            Self::BothStdin => f.write_str(
                "the secret key and the passphrase cannot both come from stdin: type the passphrase",
            ),
            Self::NoVariable { variable, entry } => write!(
                f,
                "{variable} is not set: it holds the path of the KeePassXC database with the entry \"{entry}\""
            ),
            Self::NotTrusted => f.write_str(
                "the secret key is neither the release key nor the backup key of the keys folder",
            ),
        }
    }
}

impl std::error::Error for SecretError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Key(e) => e.source(),
            Self::Passphrase(source) => Some(source),
            Self::Public { source, .. } | Self::NoPublic(source) => Some(source),
            Self::Keys(e) => Some(e),
            Self::BadPassphrase(_)
            | Self::WrongPassphrase
            | Self::BothStdin
            | Self::NoVariable { .. }
            | Self::NotTrusted => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(input: &[u8]) -> Result<String, SecretError> {
        passphrase_from(input).map(|p| String::clone(&p))
    }

    #[test]
    fn the_first_line_is_the_passphrase() {
        assert_eq!(
            read(b"correct horse\n").expect("a passphrase"),
            "correct horse"
        );
        assert_eq!(
            read(b"crlf line\r\nsecond").expect("a passphrase"),
            "crlf line"
        );
        assert_eq!(read(b"no line end").expect("a passphrase"), "no line end");
    }

    #[test]
    fn an_empty_long_or_binary_passphrase_is_refused() {
        assert!(matches!(read(b"\n"), Err(SecretError::BadPassphrase(_))));
        assert!(matches!(read(b""), Err(SecretError::BadPassphrase(_))));
        let long = vec![b'a'; PASSPHRASE_MAX + 1];
        assert!(matches!(read(&long), Err(SecretError::BadPassphrase(_))));
        let limit = vec![b'a'; PASSPHRASE_MAX];
        assert_eq!(
            read(&limit).expect("the limit passes").len(),
            PASSPHRASE_MAX
        );
        assert!(matches!(
            read(b"\xff\xfe\n"),
            Err(SecretError::BadPassphrase(_))
        ));
    }

    #[test]
    fn a_variable_that_is_unset_or_empty_is_named() {
        for value in [None, Some(OsString::new())] {
            let e = database_in(value, "KEYS_KDBX".to_owned(), "App key").expect_err("no path");
            let text = e.to_string();
            assert!(text.contains("KEYS_KDBX is not set"), "{text}");
            assert!(text.contains("\"App key\""), "{text}");
        }
        let path = database_in(Some("keys.kdbx".into()), "KEYS_KDBX".to_owned(), "App key");
        assert_eq!(path.expect("a path"), Path::new("keys.kdbx"));
    }
}
