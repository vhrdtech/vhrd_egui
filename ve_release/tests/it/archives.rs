//! Archives built by the tests, the bad ones included: names and entry kinds a well-behaved packer refuses to write.

use std::io::{Cursor, Write};

use flate2::Compression;
use flate2::write::GzEncoder;

/// One tar entry.
pub enum Tar<'a> {
    /// A regular file with its mode.
    File(&'a str, &'a [u8], u32),
    /// A folder.
    Dir(&'a str),
    /// A regular file whose header claims `size` bytes but carries `body`.
    Lying(&'a str, u64, &'a [u8]),
    /// Any other kind, with a link target where it has one.
    Other(&'a str, tar::EntryType, &'a str),
}

/// An uncompressed tar of `entries`, names written into the header as they are, unchecked.
pub fn tar(entries: &[Tar<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    for entry in entries {
        let mut header = tar::Header::new_gnu();
        let (name, body, size): (&str, &[u8], u64) = match entry {
            Tar::File(name, body, mode) => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_mode(*mode);
                (name, body, body.len() as u64)
            }
            Tar::Dir(name) => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_mode(0o755);
                (name, &[], 0)
            }
            Tar::Lying(name, size, body) => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_mode(0o644);
                (name, body, *size)
            }
            Tar::Other(name, kind, target) => {
                header.set_entry_type(*kind);
                header.set_mode(0o777);
                let link = &mut header.as_old_mut().linkname;
                link[..target.len()].copy_from_slice(target.as_bytes());
                (name, &[], 0)
            }
        };
        let field = &mut header.as_old_mut().name;
        assert!(
            name.len() <= field.len(),
            "{name}: a test name too long for the header"
        );
        field[..name.len()].copy_from_slice(name.as_bytes());
        header.set_size(size);
        header.set_cksum();
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(body);
        out.resize(out.len().next_multiple_of(512), 0);
    }
    out.resize(out.len() + 1024, 0);
    out
}

/// `data` gzip-compressed.
pub fn gz(data: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(data).expect("gzip into memory");
    enc.finish().expect("gzip into memory")
}

/// One zip entry.
pub enum Zip<'a> {
    /// A deflated file with its unix mode.
    File(&'a str, &'a [u8], u32),
    /// A folder.
    Dir(&'a str),
    /// A symbolic link to a target.
    Symlink(&'a str, &'a str),
}

/// A zip of `entries`.
pub fn zip(entries: &[Zip<'_>]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for entry in entries {
        let options = zip::write::SimpleFileOptions::default();
        match entry {
            Zip::File(name, body, mode) => {
                let options = options
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(*mode);
                w.start_file(*name, options).expect("a zip entry");
                w.write_all(body).expect("a zip body");
            }
            Zip::Dir(name) => w.add_directory(*name, options).expect("a zip folder"),
            Zip::Symlink(name, target) => {
                w.add_symlink(*name, *target, options).expect("a zip link")
            }
        }
    }
    w.finish().expect("a zip").into_inner()
}

/// Positions of the local and central headers in a zip.
fn headers(zip: &[u8]) -> (Vec<usize>, Vec<usize>) {
    let find = |sig: [u8; 4]| {
        zip.windows(4)
            .enumerate()
            .filter(|(_, w)| *w == sig)
            .map(|(at, _)| at)
            .collect()
    };
    (
        find([0x50, 0x4b, 0x03, 0x04]),
        find([0x50, 0x4b, 0x01, 0x02]),
    )
}

/// `zip` with the encrypted flag set on every entry.
pub fn zip_encrypted(mut zip: Vec<u8>) -> Vec<u8> {
    let (local, central) = headers(&zip);
    for at in local {
        zip[at + 6] |= 1;
    }
    for at in central {
        zip[at + 8] |= 1;
    }
    zip
}

/// `zip` with every entry's compression method set to `method` (12: bzip2).
pub fn zip_method(mut zip: Vec<u8>, method: u16) -> Vec<u8> {
    let (local, central) = headers(&zip);
    for at in local {
        zip[at + 8..at + 10].copy_from_slice(&method.to_le_bytes());
    }
    for at in central {
        zip[at + 10..at + 12].copy_from_slice(&method.to_le_bytes());
    }
    zip
}
