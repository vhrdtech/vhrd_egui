//! A saved file is whole or not there.

use std::fs;

use tempfile::TempDir;
use ve_report::limits::ZIPPED_BYTES_MAX;
use ve_report::{ReadError, pack, read_file};

use crate::zips::{all_parts, report};

fn names(folder: &TempDir) -> Vec<String> {
    fs::read_dir(folder.path())
        .expect("the folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .into_string()
                .expect("a name")
        })
        .collect()
}

#[test]
fn a_saved_report_opens_and_replaces_an_old_one() {
    let folder = TempDir::new().expect("a folder");
    let report = report(all_parts());
    let packed = pack(&report).expect("it packs");
    let path = folder.path().join(packed.file_name());
    fs::write(&path, "old").expect("an old file");
    packed.save(&path).expect("it saves");
    assert_eq!(read_file(&path).expect("it opens"), report);
    assert_eq!(names(&folder), [packed.file_name()]);
}

#[test]
fn a_failed_save_leaves_nothing() {
    let folder = TempDir::new().expect("a folder");
    let packed = pack(&report(all_parts())).expect("it packs");
    let taken = folder.path().join("taken");
    fs::create_dir(&taken).expect("a folder in the way");
    fs::write(taken.join("file"), "kept").expect("a file in it");
    packed.save(&taken).expect_err("a folder is in the way");
    assert_eq!(names(&folder), ["taken"]);
    packed
        .save(&folder.path().join("missing").join("report.zip"))
        .expect_err("no folder to save in");
    assert_eq!(names(&folder), ["taken"]);
}

#[test]
fn a_large_or_missing_file_is_an_error() {
    let folder = TempDir::new().expect("a folder");
    let path = folder.path().join("large.zip");
    assert!(matches!(read_file(&path), Err(ReadError::File(_))));
    let file = fs::File::create(&path).expect("a file");
    let len = u64::try_from(ZIPPED_BYTES_MAX).expect("a length") * 1000;
    file.set_len(len).expect("a sparse file");
    assert!(matches!(read_file(&path), Err(ReadError::Zipped)));
}
