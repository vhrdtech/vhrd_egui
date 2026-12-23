//! The size and SHA-256 of a file, read in fixed chunks so a release package is never held whole in memory.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};
use ve_release::manifest::{Bytes, Sha256Digest};

/// A file is read in chunks this large.
const CHUNK_BYTES: usize = 64 << 10;

/// The size and SHA-256 of the file at `path`.
pub(crate) fn hash_file(path: &Path) -> io::Result<(Bytes, Sha256Digest)> {
    hash_reader(BufReader::new(File::open(path)?))
}

/// The size and SHA-256 of what `reader` gives, up to its end.
pub(crate) fn hash_reader(mut reader: impl Read) -> io::Result<(Bytes, Sha256Digest)> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; CHUNK_BYTES];
    let mut size: u64 = 0;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size = size.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
    }
    Ok((Bytes(size), Sha256Digest(hasher.finalize().into())))
}
