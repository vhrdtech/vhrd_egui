//! Byte counts, SHA-256 digests and the check of a downloaded payload against its manifest entry.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::Digest as _;

use super::Target;

/// A count of bytes: a size or a limit.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Bytes(pub u64);

/// A SHA-256 digest, written as 64 lowercase hex digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sha256Digest(pub [u8; 32]);

/// Why a text is no SHA-256 digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DigestParseError;

/// Holds a download to its manifest entry: at most `size` bytes, and at the end exactly `size` bytes with the
/// entry's SHA-256.
///
/// Feed every chunk to [`PayloadCheck::update`] as it arrives and stop at its first error, then call
/// [`PayloadCheck::finish`]. Nothing of the payload counts as verified before `finish` returns `Ok`.
#[derive(Clone, Debug)]
pub struct PayloadCheck {
    size: Bytes,
    expected: Sha256Digest,
    read: Bytes,
    hasher: sha2::Sha256,
    too_long: bool,
}

/// Why a download does not match its manifest entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayloadError {
    /// More bytes arrived than the entry's size.
    TooLong {
        /// The entry's size.
        size: Bytes,
    },
    /// The download ended before the entry's size.
    Short {
        /// What arrived.
        read: Bytes,
        /// The entry's size.
        size: Bytes,
    },
    /// The download's SHA-256 is not the entry's.
    Digest {
        /// The entry's digest.
        expected: Sha256Digest,
        /// The download's digest.
        found: Sha256Digest,
    },
}

impl PayloadCheck {
    /// A check for the payload of `target`.
    #[must_use]
    pub fn new(target: &Target) -> Self {
        Self {
            size: target.size,
            expected: target.sha256,
            read: Bytes(0),
            hasher: sha2::Sha256::new(),
            too_long: false,
        }
    }

    /// Takes the next chunk of the download.
    ///
    /// # Errors
    ///
    /// [`PayloadError::TooLong`] once the chunks pass the entry's size, and on every call after; [`finish`] then
    /// refuses too.
    ///
    /// [`finish`]: PayloadCheck::finish
    pub fn update(&mut self, chunk: &[u8]) -> Result<(), PayloadError> {
        if self.too_long {
            return Err(PayloadError::TooLong { size: self.size });
        }
        let read = u64::try_from(chunk.len())
            .ok()
            .and_then(|n| self.read.0.checked_add(n));
        match read {
            Some(read) if read <= self.size.0 => {
                self.read = Bytes(read);
                self.hasher.update(chunk);
                Ok(())
            }
            _ => {
                self.too_long = true;
                Err(PayloadError::TooLong { size: self.size })
            }
        }
    }

    /// Ends the download.
    ///
    /// # Errors
    ///
    /// [`PayloadError::TooLong`] after more bytes than the size, [`PayloadError::Short`] before the size,
    /// [`PayloadError::Digest`] on another SHA-256.
    pub fn finish(self) -> Result<(), PayloadError> {
        if self.too_long {
            return Err(PayloadError::TooLong { size: self.size });
        }
        if self.read != self.size {
            return Err(PayloadError::Short {
                read: self.read,
                size: self.size,
            });
        }
        let found = Sha256Digest(self.hasher.finalize().into());
        if found != self.expected {
            return Err(PayloadError::Digest {
                expected: self.expected,
                found,
            });
        }
        Ok(())
    }
}

impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} bytes", self.0)
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl fmt::Debug for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256Digest({self})")
    }
}

impl FromStr for Sha256Digest {
    type Err = DigestParseError;

    /// 64 hex digits, either case.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let digits = s.as_bytes();
        if digits.len() != 64 {
            return Err(DigestParseError);
        }
        let mut out = [0u8; 32];
        let (pairs, _) = digits.as_chunks::<2>();
        for (byte, &[hi, lo]) in out.iter_mut().zip(pairs) {
            let (Some(hi), Some(lo)) = (hex_value(hi), hex_value(lo)) else {
                return Err(DigestParseError);
            };
            *byte = hi << 4 | lo;
        }
        Ok(Self(out))
    }
}

fn hex_value(digit: u8) -> Option<u8> {
    char::from(digit)
        .to_digit(16)
        .and_then(|v| u8::try_from(v).ok())
}

impl Serialize for Sha256Digest {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Sha256Digest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for DigestParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a SHA-256 digest is 64 hex digits")
    }
}

impl std::error::Error for DigestParseError {}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { size } => {
                write!(f, "the download is longer than the manifest's {size}")
            }
            Self::Short { read, size } => write!(f, "the download ended at {read} of {size}"),
            Self::Digest { .. } => f.write_str("the download's SHA-256 is not the manifest's"),
        }
    }
}

impl std::error::Error for PayloadError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digest_reads_back_as_written() {
        let text = "00ff10a9b8c7d6e5f4a3b2c1d0e9f8a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1";
        let digest: Sha256Digest = text.parse().expect("a digest");
        assert_eq!(digest.to_string(), text);
        assert_eq!(text.to_uppercase().parse::<Sha256Digest>(), Ok(digest));
    }

    #[test]
    fn a_digest_refuses_other_text() {
        for text in [
            "",
            "00",
            &"0".repeat(63),
            &"0".repeat(65),
            &format!("{}g", "0".repeat(63)),
            &"é".repeat(32),
        ] {
            assert_eq!(
                text.parse::<Sha256Digest>(),
                Err(DigestParseError),
                "{text:?}"
            );
        }
    }
}
