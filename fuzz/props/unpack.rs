//! The unpack property (CHR-48), shared by the fuzz target and the seed replay in ve_release's tests.
//!
//! Any bytes, as a tar, a tar.gz or a zip: the unpack refuses them or writes only regular files and folders below
//! the folder it is given, within the caps, and its report matches the tree it left. It never panics and never
//! writes beside that folder.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use ve_release::unpack::{self, Limits, Unpacked};

/// Caps small enough that the fuzzer reaches them.
pub const LIMITS: Limits = Limits {
    entries_max: 64,
    bytes_max: 1 << 20,
    path_bytes_max: 128,
    depth_max: 6,
};

/// The first byte picks the format, the rest is the archive.
pub fn unpack(data: &[u8]) {
    let Some((&format, archive)) = data.split_first() else {
        return;
    };
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let dest = scratch.path().join("dest");
    fs::create_dir(&dest).expect("the unpack folder");
    let done = match format % 3 {
        0 => unpack::unpack_tar(archive, &dest, &LIMITS),
        1 => unpack::unpack_tar_gz(archive, &dest, &LIMITS),
        _ => unpack::unpack_zip(Cursor::new(archive), &dest, &LIMITS),
    };
    let beside: Vec<_> = fs::read_dir(scratch.path())
        .expect("the scratch folder")
        .map(|e| e.expect("an entry").file_name())
        .collect();
    assert_eq!(beside, ["dest"], "the unpack wrote beside its folder");
    check(done.ok(), &dest);
}

fn check(done: Option<Unpacked>, dest: &Path) {
    let mut seen = Unpacked::default();
    walk(dest, 0, &mut seen);
    assert!(
        seen.bytes <= LIMITS.bytes_max,
        "{} bytes written, over the cap",
        seen.bytes
    );
    assert!(
        seen.files + seen.dirs <= LIMITS.entries_max,
        "{seen:?}: more entries than the cap"
    );
    if let Some(done) = done {
        assert_eq!(
            done, seen,
            "an unpack's report differs from the tree it left"
        );
    }
}

fn walk(dir: &Path, depth: usize, seen: &mut Unpacked) {
    assert!(
        depth <= LIMITS.depth_max,
        "{}: deeper than the cap",
        dir.display()
    );
    for entry in fs::read_dir(dir).expect("the unpack folder is readable") {
        let entry = entry.expect("a folder entry");
        let kind = entry.file_type().expect("an entry's type");
        if kind.is_dir() {
            seen.dirs += 1;
            walk(&entry.path(), depth + 1, seen);
        } else {
            assert!(
                kind.is_file(),
                "{}: neither a file nor a folder",
                entry.path().display()
            );
            seen.files += 1;
            seen.bytes += entry.metadata().expect("a file's metadata").len();
        }
    }
}
