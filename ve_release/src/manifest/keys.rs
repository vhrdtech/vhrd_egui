//! The public keys an app embeds and the signature check against them, by channel.

use std::fmt;

use minisign_verify::{PublicKey, Signature};

use super::Channel;

/// The minisign public keys an app trusts: the release key, the offline backup key and, in an app with a nightly
/// channel, the nightly key.
///
/// The channel asked for picks the key, never the manifest or its signature: the release and the backup key count for
/// stable and beta, the nightly key for nightly, and none for the other. A lost or leaked release key is replaced by a release signed with the
/// backup key that embeds the new release key.
#[derive(Clone, Debug)]
pub struct Keys {
    release: PublicKey,
    backup: PublicKey,
    nightly: Option<PublicKey>,
}

/// Which of the [`Keys`] signed a manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signer {
    /// The release key, which signs every release.
    Release,
    /// The offline backup key, which signs only the release that replaces a lost or leaked release key.
    Backup,
    /// The nightly key, which the build service holds and which signs only nightlies.
    Nightly,
}

/// Why [`Keys::new`] or [`Keys::with_nightly`] refused a key.
#[derive(Debug)]
pub enum KeyError {
    /// The release key is no minisign public key.
    Release(minisign_verify::Error),
    /// The backup key is no minisign public key.
    Backup(minisign_verify::Error),
    /// Both keys are the same, so there is no backup.
    Same,
    /// The nightly key is no minisign public key.
    Nightly(minisign_verify::Error),
    /// The nightly key is the release or the backup key, which the build service must never hold.
    NightlySame,
}

/// Why no embedded key verifies a signature.
#[derive(Debug)]
pub enum SignatureError {
    /// The signature file is not UTF-8 text.
    NotText(std::str::Utf8Error),
    /// The signature file is no minisign signature.
    Decode(minisign_verify::Error),
    /// No key trusted for the channel verifies the signature: the error of the key the signature names, or
    /// `UnexpectedKeyId` when it names none of them.
    Verify(minisign_verify::Error),
    /// The nightly channel was asked for and the app embeds no nightly key.
    NoNightly,
}

impl Keys {
    /// The release and backup keys, each either the base64 line of a `minisign.pub` file or the whole file.
    ///
    /// # Errors
    ///
    /// A key that does not decode, or two equal keys.
    pub fn new(release: &str, backup: &str) -> Result<Self, KeyError> {
        let release = decode_key(release).map_err(KeyError::Release)?;
        let backup = decode_key(backup).map_err(KeyError::Backup)?;
        if release == backup {
            return Err(KeyError::Same);
        }
        Ok(Self {
            release,
            backup,
            nightly: None,
        })
    }

    /// The same keys with the nightly key `nightly`, which gives the app a nightly channel.
    ///
    /// # Errors
    ///
    /// A key that does not decode, or the release or backup key again.
    pub fn with_nightly(self, nightly: &str) -> Result<Self, KeyError> {
        let nightly = decode_key(nightly).map_err(KeyError::Nightly)?;
        if nightly == self.release || nightly == self.backup {
            return Err(KeyError::NightlySame);
        }
        Ok(Self {
            nightly: Some(nightly),
            ..self
        })
    }

    /// Whether the app has `channel`: every app has stable and beta, one with a nightly key has nightly.
    #[must_use]
    pub fn has(&self, channel: Channel) -> bool {
        match channel {
            Channel::Stable | Channel::Beta => true,
            Channel::Nightly => self.nightly.is_some(),
        }
    }

    /// Verifies `signature`, the text of a `.minisig` file, over `data` with a key trusted for `channel`.
    ///
    /// Only pre-hashed signatures count, as `minisign -S` makes them by default; the legacy mode is refused.
    pub(crate) fn verify(
        &self,
        data: &[u8],
        signature: &[u8],
        channel: Channel,
    ) -> Result<Signer, SignatureError> {
        let text = std::str::from_utf8(signature).map_err(SignatureError::NotText)?;
        let signature = Signature::decode(text).map_err(SignatureError::Decode)?;
        match channel {
            Channel::Stable | Channel::Beta => self.verify_release(data, &signature),
            Channel::Nightly => {
                let nightly = self.nightly.as_ref().ok_or(SignatureError::NoNightly)?;
                nightly
                    .verify(data, &signature, false)
                    .map(|()| Signer::Nightly)
                    .map_err(SignatureError::Verify)
            }
        }
    }

    /// Verifies `signature` over `data` with the release or the backup key.
    fn verify_release(&self, data: &[u8], signature: &Signature) -> Result<Signer, SignatureError> {
        let release = match self.release.verify(data, signature, false) {
            Ok(()) => return Ok(Signer::Release),
            Err(e) => e,
        };
        let backup = match self.backup.verify(data, signature, false) {
            Ok(()) => return Ok(Signer::Backup),
            Err(e) => e,
        };
        let named = if matches!(release, minisign_verify::Error::UnexpectedKeyId) {
            backup
        } else {
            release
        };
        Err(SignatureError::Verify(named))
    }
}

/// The key from its base64 line, the last line of a `minisign.pub` file; the untrusted comment above it is dropped,
/// so two copies of a key compare equal whatever their comments.
fn decode_key(text: &str) -> Result<PublicKey, minisign_verify::Error> {
    let line = text.trim().lines().last().unwrap_or_default();
    PublicKey::from_base64(line.trim())
}

impl fmt::Display for Signer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Release => "the release key",
            Self::Backup => "the backup key",
            Self::Nightly => "the nightly key",
        })
    }
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Release(_) => f.write_str("the release key is no minisign public key"),
            Self::Backup(_) => f.write_str("the backup key is no minisign public key"),
            Self::Same => f.write_str("the release and backup keys are the same key"),
            Self::Nightly(_) => f.write_str("the nightly key is no minisign public key"),
            Self::NightlySame => {
                f.write_str("the nightly key is the release or the backup key, not one of its own")
            }
        }
    }
}

impl std::error::Error for KeyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Release(e) | Self::Backup(e) | Self::Nightly(e) => Some(e),
            Self::Same | Self::NightlySame => None,
        }
    }
}

impl fmt::Display for SignatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotText(_) => f.write_str("the signature is not text"),
            Self::Decode(_) => f.write_str("the signature is no minisign signature"),
            Self::Verify(_) => f.write_str("no trusted key made the signature"),
            Self::NoNightly => f.write_str("the app has no nightly key"),
        }
    }
}

impl std::error::Error for SignatureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotText(e) => Some(e),
            Self::Decode(e) | Self::Verify(e) => Some(e),
            Self::NoNightly => None,
        }
    }
}
