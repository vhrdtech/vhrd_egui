//! The signing key: a stock minisign secret key file, encrypted, and its passphrase typed on the terminal or piped
//! in (from KeePassXC). Neither the passphrase nor the key is ever printed, logged or written anywhere.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use minisign::{PublicKey, SecretKey, SecretKeyBox};
use ve_release::manifest::{KeyError, Keys, Signer};
use zeroize::Zeroizing;

/// The longest passphrase accepted, as minisign's own limit.
pub(crate) const PASSPHRASE_MAX: usize = 1024;

/// The largest key file read: a minisign key file is a few hundred bytes, an SLH-DSA secret key about 200 KiB.
const KEY_FILE_MAX: u64 = 256 << 10;

/// The release key's public key file in the keys folder.
pub(crate) const RELEASE_PUB: &str = "release.pub";

/// The backup key's public key file in the keys folder.
pub(crate) const BACKUP_PUB: &str = "backup.pub";

/// Where the passphrase comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PassphraseFrom {
    /// Typed on the terminal, not echoed.
    Terminal,
    /// The first line of stdin, as `keepassxc-cli show -s -a Password` writes it.
    Stdin,
}

/// The two public keys an app embeds, read from the keys folder, as the app reads them and as minisign keys.
pub(crate) struct TrustedKeys {
    pub(crate) keys: Keys,
    release: PublicKey,
    backup: PublicKey,
}

/// Why the keys or the passphrase could not be had.
#[derive(Debug)]
pub(crate) enum SecretError {
    /// A key file could not be read.
    Read { path: PathBuf, source: io::Error },
    /// A key file is larger than any key file.
    TooLarge { path: PathBuf },
    /// A key file is not text.
    NotText { path: PathBuf },
    /// A public key file holds no minisign public key.
    Public {
        path: PathBuf,
        source: minisign::PError,
    },
    /// The two public keys are refused as an app would refuse them.
    Keys(KeyError),
    /// The passphrase could not be read.
    Passphrase(io::Error),
    /// The passphrase is empty, longer than [`PASSPHRASE_MAX`] or not text.
    BadPassphrase(&'static str),
    /// The secret key does not open: a wrong passphrase, an unencrypted or a damaged key.
    Open(minisign::PError),
    /// The secret key and the passphrase were both to come from stdin.
    BothStdin,
    /// The secret key is neither the release key nor the backup key the app trusts.
    NotTrusted,
}

impl TrustedKeys {
    /// Reads [`RELEASE_PUB`] and [`BACKUP_PUB`] from `dir`.
    pub(crate) fn read(dir: &Path) -> Result<Self, SecretError> {
        let release_path = dir.join(RELEASE_PUB);
        let backup_path = dir.join(BACKUP_PUB);
        let release_text = read_key_file(&release_path)?;
        let backup_text = read_key_file(&backup_path)?;
        let keys = Keys::new(&release_text, &backup_text).map_err(SecretError::Keys)?;
        Ok(Self {
            keys,
            release: public_key(&release_path, &release_text)?,
            backup: public_key(&backup_path, &backup_text)?,
        })
    }

    /// Which of the two keys `secret` is.
    pub(crate) fn signer_of(&self, secret: &SecretKey) -> Result<Signer, SecretError> {
        let public = PublicKey::from_secret_key(secret).map_err(SecretError::Open)?;
        if public == self.release {
            Ok(Signer::Release)
        } else if public == self.backup {
            Ok(Signer::Backup)
        } else {
            Err(SecretError::NotTrusted)
        }
    }
}

/// The passphrase from `from`.
pub(crate) fn passphrase(
    from: PassphraseFrom,
    key: &Path,
) -> Result<Zeroizing<String>, SecretError> {
    match from {
        PassphraseFrom::Stdin => passphrase_from(io::stdin().lock()),
        PassphraseFrom::Terminal => {
            let prompt = if key.as_os_str() == STDIN {
                "Passphrase of the secret key from stdin: ".to_owned()
            } else {
                format!("Passphrase of {}: ", key.display())
            };
            let typed = Zeroizing::new(
                rpassword::prompt_password(prompt).map_err(SecretError::Passphrase)?,
            );
            checked(typed)
        }
    }
}

/// The first line of `reader`, without its line end, as a passphrase.
pub(crate) fn passphrase_from(reader: impl Read) -> Result<Zeroizing<String>, SecretError> {
    let mut bytes = Zeroizing::new(Vec::new());
    // two bytes more than the limit hold a passphrase of the limit and its line end
    reader
        .take(u64::try_from(PASSPHRASE_MAX + 2).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)
        .map_err(SecretError::Passphrase)?;
    let line_len = bytes
        .iter()
        .position(|&b| b == b'\n')
        .unwrap_or(bytes.len());
    bytes.truncate(line_len);
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    let text = String::from_utf8(std::mem::take(&mut *bytes)).map_err(|e| {
        drop(Zeroizing::new(e.into_bytes()));
        SecretError::BadPassphrase("the passphrase is not text")
    })?;
    checked(Zeroizing::new(text))
}

fn checked(passphrase: Zeroizing<String>) -> Result<Zeroizing<String>, SecretError> {
    if passphrase.is_empty() {
        return Err(SecretError::BadPassphrase("the passphrase is empty"));
    }
    if passphrase.len() > PASSPHRASE_MAX {
        return Err(SecretError::BadPassphrase("the passphrase is too long"));
    }
    Ok(passphrase)
}

/// The `--secret-key` path that reads the secret key from stdin, such as a pipe from `keepassxc-cli`.
pub(crate) const STDIN: &str = "-";

/// The secret key file's text: from `path`, or from stdin when `path` is [`STDIN`]. Read before the passphrase is
/// asked for, so a program that writes the key into a pipe has asked for its own password first.
pub(crate) fn read_secret_key(path: &Path) -> Result<Zeroizing<String>, SecretError> {
    if path.as_os_str() == STDIN {
        return read_key_from(io::stdin().lock(), Path::new("stdin"));
    }
    read_key_file(path)
}

/// Opens the encrypted minisign secret key `text` with `passphrase`. An unencrypted key is refused.
pub(crate) fn open(
    text: &Zeroizing<String>,
    passphrase: &Zeroizing<String>,
) -> Result<SecretKey, SecretError> {
    let secret_box = SecretKeyBox::from_string(text).map_err(SecretError::Open)?;
    // minisign takes its own copy and wipes it after use
    secret_box
        .into_secret_key(Some(String::clone(passphrase)))
        .map_err(SecretError::Open)
}

/// A key file as text, at most [`KEY_FILE_MAX`] bytes, wiped from memory when dropped.
fn read_key_file(path: &Path) -> Result<Zeroizing<String>, SecretError> {
    let read = |source| SecretError::Read {
        path: path.to_owned(),
        source,
    };
    read_key_from(File::open(path).map_err(read)?, path)
}

/// A key file's text from `reader`, at most [`KEY_FILE_MAX`] bytes, wiped from memory when dropped; `path` names it.
fn read_key_from(reader: impl Read, path: &Path) -> Result<Zeroizing<String>, SecretError> {
    let read = |source| SecretError::Read {
        path: path.to_owned(),
        source,
    };
    let mut bytes = Zeroizing::new(Vec::new());
    reader
        .take(KEY_FILE_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(read)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > KEY_FILE_MAX {
        return Err(SecretError::TooLarge {
            path: path.to_owned(),
        });
    }
    let text = String::from_utf8(std::mem::take(&mut *bytes)).map_err(|e| {
        drop(Zeroizing::new(e.into_bytes()));
        SecretError::NotText {
            path: path.to_owned(),
        }
    })?;
    Ok(Zeroizing::new(text))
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
            Self::Read { path, source } => write!(f, "{}: {source}", path.display()),
            Self::TooLarge { path } => write!(f, "{} is too large for a key file", path.display()),
            Self::NotText { path } => write!(f, "{} is not text", path.display()),
            Self::Public { path, .. } => {
                write!(f, "{} holds no minisign public key", path.display())
            }
            Self::Keys(e) => write!(f, "the trusted keys: {e}"),
            Self::Passphrase(e) => write!(f, "the passphrase could not be read: {e}"),
            Self::BadPassphrase(why) => f.write_str(why),
            Self::Open(e) => write!(f, "the secret key does not open: {e}"),
            Self::BothStdin => f.write_str(
                "the secret key and the passphrase cannot both come from stdin: type the passphrase",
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
            Self::Read { source, .. } | Self::Passphrase(source) => Some(source),
            Self::Public { source, .. } | Self::Open(source) => Some(source),
            Self::Keys(e) => Some(e),
            Self::TooLarge { .. }
            | Self::NotText { .. }
            | Self::BadPassphrase(_)
            | Self::BothStdin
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
    fn a_secret_key_reads_from_a_pipe_and_opens() {
        let pair = minisign::KeyPair::generate_encrypted_keypair(
            minisign::KeyAlgorithm::Ed25519,
            Some("pipe test".to_owned()),
        )
        .expect("a key pair");
        let text = pair.sk.to_box(None).expect("a key box").to_string();
        let read = read_key_from(text.as_bytes(), Path::new("stdin")).expect("the key text");
        let opened = open(&read, &Zeroizing::new("pipe test".to_owned())).expect("the key opens");
        assert_eq!(
            PublicKey::from_secret_key(&opened)
                .expect("its public key")
                .to_base64(),
            pair.pk.to_base64()
        );
    }

    #[test]
    fn a_key_larger_than_a_key_file_is_refused_from_a_pipe() {
        let big = vec![b'a'; usize::try_from(KEY_FILE_MAX + 1).expect("fits")];
        assert!(matches!(
            read_key_from(big.as_slice(), Path::new("stdin")),
            Err(SecretError::TooLarge { .. })
        ));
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
}
