//! Unpacking good and bad archives into scratch folders (CHR-48).

use std::fs;
use std::io::Cursor;
use std::path::Path;

use tar::EntryType;
use ve_release::unpack::{self, Format, Limits, NameProblem, Refusal, UnpackError, Unpacked};

use crate::archives::{self, Tar, Zip};

/// A scratch root with the empty folder `dest` in it, so a test can see whether anything landed beside it.
fn scratch() -> (tempfile::TempDir, std::path::PathBuf) {
    let root = tempfile::tempdir().expect("a scratch folder");
    let dest = root.path().join("dest");
    fs::create_dir(&dest).expect("the unpack folder");
    (root, dest)
}

fn tar_gz(entries: &[Tar<'_>], dest: &Path, limits: &Limits) -> Result<Unpacked, UnpackError> {
    unpack::unpack_tar_gz(&archives::gz(&archives::tar(entries))[..], dest, limits)
}

fn zip(data: Vec<u8>, dest: &Path, limits: &Limits) -> Result<Unpacked, UnpackError> {
    unpack::unpack_zip(Cursor::new(data), dest, limits)
}

#[track_caller]
fn assert_refused(result: Result<Unpacked, UnpackError>, want: Refusal) {
    match result {
        Err(UnpackError::Refused { why, .. }) if why == want => {}
        other => panic!("want refusal {want:?}, got {other:?}"),
    }
}

/// Only `dest` is in the scratch root: nothing escaped.
#[track_caller]
fn assert_contained(root: &tempfile::TempDir) {
    let names: Vec<_> = fs::read_dir(root.path())
        .expect("the scratch root")
        .map(|e| e.expect("an entry").file_name())
        .collect();
    assert_eq!(
        names,
        ["dest"],
        "something was written beside the unpack folder"
    );
}

#[test]
fn a_release_tar_gz_unpacks_with_its_modes() {
    let (root, dest) = scratch();
    let done = tar_gz(
        &[
            Tar::Dir("./"),
            Tar::File("./app", b"\x7fELF binary", 0o4755),
            Tar::File("./app.desktop", b"[Desktop Entry]\n", 0o644),
            Tar::Dir("./share/"),
            Tar::File("./share/icons/app.svg", b"<svg/>", 0o600),
        ],
        &dest,
        &Limits::default(),
    )
    .expect("a good archive unpacks");
    assert_eq!(
        done,
        Unpacked {
            files: 3,
            dirs: 2,
            bytes: 11 + 16 + 6
        }
    );
    assert_eq!(
        fs::read(dest.join("app")).expect("the binary"),
        b"\x7fELF binary"
    );
    assert_eq!(
        fs::read(dest.join("share/icons/app.svg")).expect("the icon"),
        b"<svg/>"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| {
            fs::metadata(dest.join(p))
                .expect("metadata")
                .permissions()
                .mode()
                & 0o7777
        };
        assert_eq!(mode("app"), 0o755, "executable, the set-uid bit dropped");
        assert_eq!(mode("app.desktop"), 0o644);
        assert_eq!(mode("share/icons/app.svg"), 0o644);
    }
    assert_contained(&root);
}

#[test]
fn a_release_zip_unpacks() {
    let (root, dest) = scratch();
    let data = archives::zip(&[
        Zip::Dir("bin/"),
        Zip::File("bin/app.exe", b"MZ binary", 0o755),
        Zip::File("LICENSE", b"MIT", 0o644),
    ]);
    let done = zip(data, &dest, &Limits::default()).expect("a good zip unpacks");
    assert_eq!(
        done,
        Unpacked {
            files: 2,
            dirs: 1,
            bytes: 9 + 3
        }
    );
    assert_eq!(
        fs::read(dest.join("bin/app.exe")).expect("the binary"),
        b"MZ binary"
    );
    assert_contained(&root);
}

#[test]
fn unpack_file_reads_either_format_from_disk() {
    let (root, dest) = scratch();
    let path = root.path().join("app.tar.gz");
    fs::write(
        &path,
        archives::gz(&archives::tar(&[Tar::File("app", b"x", 0o755)])),
    )
    .expect("the archive");
    let format = Format::of_name("app.tar.gz").expect("a known format");
    let done = unpack::unpack_file(&path, format, &dest, &Limits::default()).expect("unpacks");
    assert_eq!(done.files, 1);
    let dest2 = root.path().join("dest2");
    fs::create_dir(&dest2).expect("a second folder");
    let path = root.path().join("app.zip");
    fs::write(&path, archives::zip(&[Zip::File("app.exe", b"x", 0o644)])).expect("the archive");
    let done =
        unpack::unpack_file(&path, Format::Zip, &dest2, &Limits::default()).expect("unpacks");
    assert_eq!(done.files, 1);
}

#[test]
fn escaping_names_are_refused_in_tar() {
    for (name, problem) in [
        ("../evil", NameProblem::Parent),
        ("ok/../../evil", NameProblem::Parent),
        ("/tmp/evil", NameProblem::Absolute),
        ("C:\\evil", NameProblem::Character),
        ("..\\evil", NameProblem::Character),
        ("a//b", NameProblem::EmptyPart),
        ("NUL", NameProblem::Reserved),
    ] {
        let (root, dest) = scratch();
        let result = tar_gz(&[Tar::File(name, b"x", 0o644)], &dest, &Limits::default());
        assert_refused(result, Refusal::Name(problem));
        assert_contained(&root);
    }
}

#[test]
fn escaping_names_are_refused_in_zip() {
    for (name, problem) in [
        ("../evil", NameProblem::Parent),
        ("/evil", NameProblem::Absolute),
    ] {
        let (root, dest) = scratch();
        let result = zip(
            archives::zip(&[Zip::File(name, b"x", 0o644)]),
            &dest,
            &Limits::default(),
        );
        assert_refused(result, Refusal::Name(problem));
        assert_contained(&root);
    }
}

#[test]
fn links_devices_and_fifos_are_refused() {
    for (kind, target) in [
        (EntryType::Symlink, "/etc/passwd"),
        (EntryType::Link, "app"),
        (EntryType::Char, ""),
        (EntryType::Block, ""),
        (EntryType::Fifo, ""),
    ] {
        let (root, dest) = scratch();
        let result = tar_gz(
            &[
                Tar::File("app", b"x", 0o755),
                Tar::Other("link", kind, target),
            ],
            &dest,
            &Limits::default(),
        );
        assert_refused(result, Refusal::Kind);
        assert!(!dest.join("link").exists(), "{kind:?} made");
        assert_contained(&root);
    }
    // A sparse entry: the tar reader fails on its map before the kind is seen; refused either way.
    let (_root, dest) = scratch();
    let sparse = [
        Tar::File("app", b"x", 0o755),
        Tar::Other("sparse", EntryType::GNUSparse, ""),
    ];
    let result = tar_gz(&sparse, &dest, &Limits::default());
    assert!(
        matches!(
            result,
            Err(UnpackError::Read(_))
                | Err(UnpackError::Refused {
                    why: Refusal::Kind,
                    ..
                })
        ),
        "{result:?}"
    );
    assert!(!dest.join("sparse").exists());
    let (_root, dest) = scratch();
    let data = archives::zip(&[Zip::Symlink("link", "/etc/passwd")]);
    assert_refused(zip(data, &dest, &Limits::default()), Refusal::Kind);
}

#[test]
fn a_file_cannot_be_written_through_a_link_made_before() {
    // Even when the link would be accepted, the file behind it is never followed: the folder starts empty and
    // every file is created new.
    let (root, dest) = scratch();
    let result = tar_gz(
        &[
            Tar::Other("dir", EntryType::Symlink, ".."),
            Tar::File("dir/evil", b"x", 0o644),
        ],
        &dest,
        &Limits::default(),
    );
    assert_refused(result, Refusal::Kind);
    assert_contained(&root);
}

#[test]
fn duplicate_and_case_clashing_entries_are_refused() {
    let cases: [&[Tar<'_>]; 4] = [
        &[Tar::File("app", b"1", 0o644), Tar::File("app", b"2", 0o644)],
        &[Tar::File("App", b"1", 0o644), Tar::File("app", b"2", 0o644)],
        &[
            Tar::File("bin", b"1", 0o644),
            Tar::File("bin/app", b"2", 0o644),
        ],
        &[Tar::Dir("Share/"), Tar::File("share/app", b"2", 0o644)],
    ];
    for entries in cases {
        let (_root, dest) = scratch();
        assert_refused(tar_gz(entries, &dest, &Limits::default()), Refusal::Clash);
    }
    let (_root, dest) = scratch();
    let repeated = [
        Tar::Dir("share/"),
        Tar::Dir("share/"),
        Tar::File("share/app", b"x", 0o644),
    ];
    tar_gz(&repeated, &dest, &Limits::default()).expect("a folder named twice is still one folder");
}

#[test]
fn the_entry_cap_counts_folders_made_for_paths() {
    let limits = Limits {
        entries_max: 3,
        ..Limits::default()
    };
    let (_root, dest) = scratch();
    tar_gz(&[Tar::File("a/b/c", b"x", 0o644)], &dest, &limits).expect("two folders and a file fit");
    let (_root, dest) = scratch();
    let result = tar_gz(&[Tar::File("a/b/c/d", b"x", 0o644)], &dest, &limits);
    assert_refused(result, Refusal::TooManyEntries);
    let (_root, dest) = scratch();
    let many: Vec<_> = (0..4).map(|_| Tar::Dir("./")).collect();
    assert_refused(tar_gz(&many, &dest, &limits), Refusal::TooManyEntries);
    let (_root, dest) = scratch();
    let data = archives::zip(&[
        Zip::Dir("a/"),
        Zip::Dir("b/"),
        Zip::Dir("c/"),
        Zip::Dir("d/"),
    ]);
    assert_refused(zip(data, &dest, &limits), Refusal::TooManyEntries);
}

#[test]
fn the_size_cap_holds_against_headers_and_bodies() {
    let limits = Limits {
        bytes_max: 10,
        ..Limits::default()
    };
    let (_root, dest) = scratch();
    tar_gz(
        &[
            Tar::File("a", &[1; 6], 0o644),
            Tar::File("b", &[2; 4], 0o644),
        ],
        &dest,
        &limits,
    )
    .expect("exactly the cap fits");
    let (_root, dest) = scratch();
    let result = tar_gz(
        &[
            Tar::File("a", &[1; 6], 0o644),
            Tar::File("b", &[2; 5], 0o644),
        ],
        &dest,
        &limits,
    );
    assert_refused(result, Refusal::TooLarge);
    let (_root, dest) = scratch();
    let result = tar_gz(&[Tar::Lying("a", 1 << 40, b"")], &dest, &limits);
    assert_refused(result, Refusal::TooLarge);
    // A zip's size field is not trusted: the bytes written decide.
    let (root, dest) = scratch();
    let result = zip(
        archives::zip(&[Zip::File("a", &[0; 4096], 0o644)]),
        &dest,
        &limits,
    );
    assert_refused(result, Refusal::TooLarge);
    let written = fs::metadata(dest.join("a"))
        .expect("the partial file")
        .len();
    assert!(written <= 10, "{written} bytes written past the cap");
    drop(root);
}

#[test]
fn a_tar_stream_past_its_cap_stops_reading() {
    // A gzip of zeros is tiny and unpacks to a huge tar; the stream cap ends it long before memory does.
    let limits = Limits {
        bytes_max: 1 << 10,
        entries_max: 2,
        ..Limits::default()
    };
    let (_root, dest) = scratch();
    let zeros = vec![0u8; 4 << 20];
    let mut bomb = archives::tar(&[Tar::Lying("pad", 0, b"")]);
    bomb.truncate(512);
    bomb.extend_from_slice(&zeros);
    // A GNU long name entry claiming megabytes: the reader would hold it all.
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(EntryType::GNULongName);
    header.set_size(zeros.len() as u64);
    header.as_old_mut().name[..13].copy_from_slice(b"././@LongLink");
    header.set_cksum();
    let mut long = header.as_bytes().to_vec();
    long.extend(std::iter::repeat_n(b'a', zeros.len()));
    let result = unpack::unpack_tar_gz(&archives::gz(&long)[..], &dest, &limits);
    match result {
        Err(UnpackError::Read(e)) => assert!(e.to_string().contains("size cap"), "{e}"),
        other => panic!("want the stream cap, got {other:?}"),
    }
}

#[test]
fn truncated_and_short_entries_fail_to_read() {
    let (_root, dest) = scratch();
    let data = archives::gz(&archives::tar(&[Tar::File("app", &[1; 4096], 0o755)]));
    let result = unpack::unpack_tar_gz(&data[..data.len() / 2], &dest, &Limits::default());
    assert!(matches!(result, Err(UnpackError::Read(_))), "{result:?}");
    let (_root, dest) = scratch();
    let mut short = archives::tar(&[Tar::Lying("app", 600, &[1; 600])]);
    short.truncate(512 + 100);
    let result = unpack::unpack_tar(&short[..], &dest, &Limits::default());
    assert!(matches!(result, Err(UnpackError::Read(_))), "{result:?}");
}

#[test]
fn encrypted_and_foreign_compression_zips_are_refused() {
    let plain = archives::zip(&[Zip::File("app.exe", b"MZ", 0o644)]);
    let (_root, dest) = scratch();
    let result = zip(
        archives::zip_encrypted(plain.clone()),
        &dest,
        &Limits::default(),
    );
    assert!(
        matches!(
            result,
            Err(UnpackError::Refused {
                why: Refusal::Encrypted,
                ..
            }) | Err(UnpackError::Zip(_))
        ),
        "{result:?}"
    );
    assert!(!dest.join("app.exe").exists());
    let (_root, dest) = scratch();
    let result = zip(archives::zip_method(plain, 12), &dest, &Limits::default());
    assert!(
        matches!(
            result,
            Err(UnpackError::Refused {
                why: Refusal::Compression,
                ..
            }) | Err(UnpackError::Zip(_))
        ),
        "{result:?}"
    );
    assert!(!dest.join("app.exe").exists());
}

#[test]
fn the_folder_must_exist_and_be_empty() {
    let (root, dest) = scratch();
    fs::write(dest.join("old"), b"x").expect("a file in the way");
    let tar = archives::tar(&[Tar::File("app", b"x", 0o644)]);
    assert!(matches!(
        unpack::unpack_tar(&tar[..], &dest, &Limits::default()),
        Err(UnpackError::Dest(_))
    ));
    let missing = root.path().join("missing");
    assert!(matches!(
        unpack::unpack_tar(&tar[..], &missing, &Limits::default()),
        Err(UnpackError::Dest(_))
    ));
}
