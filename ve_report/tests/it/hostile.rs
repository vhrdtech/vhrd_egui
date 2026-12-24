//! Files made to hurt their reader.

use ve_report::limits::{TEXT_BYTES_MAX, UNPACKED_BYTES_MAX, ZIPPED_BYTES_MAX};
use ve_report::png::{PngError, rgba};
use ve_report::{Body, Field, Kind, LimitError, Part, PartError, ReadError, read};

use crate::zips::{Entry, all_parts, entries_with, png, report, text, with_size, zip_of};

/// Place of the first part's entry, after the manifest and `report.md`.
const PART: usize = 2;

fn refused(entries: &[Entry]) -> ReadError {
    read(&zip_of(entries)).expect_err("a hostile file is refused")
}

#[test]
fn a_bomb_stops_at_the_limit() {
    let zeros = vec![0; 200 << 20];
    let mut entries = entries_with(vec![text("log", "x")]);
    entries[1] = Entry::deflated("report.md", &zeros);
    assert!(matches!(refused(&entries), ReadError::Unpacked));

    let mut entries = entries_with(vec![text("log", "x")]);
    entries[PART] = Entry::deflated("parts/00.txt", &zeros);
    assert!(matches!(refused(&entries), ReadError::Entry { name } if name == "parts/00.txt"));

    let mut entries = entries_with(vec![text("log", "x")]);
    entries[0] = Entry::deflated("manifest.ww", &zeros);
    assert!(matches!(refused(&entries), ReadError::Entry { name } if name == "manifest.ww"));
}

#[test]
fn entries_within_their_limits_stop_at_the_total() {
    let mut entries = entries_with(vec![text("a", "x"), text("b", "x")]);
    entries[1] = Entry::deflated("report.md", &vec![0; UNPACKED_BYTES_MAX - TEXT_BYTES_MAX]);
    entries[PART] = Entry::deflated("parts/00.txt", &vec![b' '; TEXT_BYTES_MAX]);
    assert!(matches!(refused(&entries), ReadError::Unpacked));
}

#[test]
fn a_large_file_is_not_even_opened() {
    assert!(matches!(
        read(&vec![0; ZIPPED_BYTES_MAX + 1]),
        Err(ReadError::Zipped)
    ));
}

#[test]
fn sizes_that_lie_do_not_help() {
    let large = vec![b'x'; TEXT_BYTES_MAX + 1];
    let mut small = Entry::deflated("parts/00.txt", &large);
    small.size = 1;
    let mut entries = entries_with(vec![text("log", "x")]);
    entries[PART] = small;
    let error = refused(&entries);
    assert!(
        matches!(error, ReadError::Unpack(_) | ReadError::Entry { .. }),
        "{error:?}"
    );

    // a packed size past the end of the file
    let mut entries = entries_with(vec![text("log", "x")]);
    entries[PART].packed_size = u32::MAX - 1;
    entries[PART].size = u32::MAX - 1;
    let error = refused(&entries);
    assert!(
        matches!(error, ReadError::Unpack(_) | ReadError::Entry { .. }),
        "{error:?}"
    );

    // a packed size that swallows the next entry
    let mut entries = entries_with(vec![text("a", "x"), text("b", "y")]);
    entries[PART].packed_size += 20;
    entries[PART].size += 20;
    assert!(matches!(refused(&entries), ReadError::Unpack(_)));
}

#[test]
fn the_manifest_is_there_once_and_first() {
    let whole = entries_with(vec![text("log", "x")]);

    assert!(matches!(refused(&[]), ReadError::NoManifest));
    assert!(matches!(refused(&whole[1..]), ReadError::NoManifest));
    let mut late = whole.clone();
    late.swap(0, 1);
    assert!(matches!(refused(&late), ReadError::NoManifest));

    for place in 1..=whole.len() {
        let mut twice = whole.clone();
        twice.insert(place, whole[0].clone());
        let error = refused(&twice);
        assert!(
            matches!(error, ReadError::SecondManifest),
            "{place}: {error:?}"
        );
    }
}

#[test]
fn only_the_named_entries_are_there() {
    let whole = entries_with(vec![text("log", "x")]);

    let error = refused(&whole[..PART]);
    assert!(
        matches!(&error, ReadError::Unexpected { expected: Some(name) } if name == "parts/00.txt"),
        "{error:?}"
    );
    let mut more = whole.clone();
    more.push(Entry::stored("parts/01.txt", b"left over"));
    assert!(matches!(
        refused(&more),
        ReadError::Unexpected { expected: None }
    ));

    for name in [
        "../../.bashrc",
        "/etc/passwd",
        "parts/00.TXT",
        "parts\\00.txt",
        "",
    ] {
        let mut renamed = whole.clone();
        renamed[PART].name = name.to_owned();
        assert!(
            matches!(refused(&renamed), ReadError::Unexpected { .. }),
            "{name:?}"
        );
    }
}

#[test]
fn encrypted_and_odd_entries_are_refused() {
    for (flags, method) in [(1, 0), (8, 8), (0, 12), (0, 93), (0, 9)] {
        let mut entries = entries_with(vec![text("log", "x")]);
        entries[PART].flags = flags;
        entries[PART].method = method;
        let error = refused(&entries);
        assert!(
            matches!(error, ReadError::Unexpected { .. } | ReadError::Zip(_)),
            "flags {flags}, method {method}: {error:?}"
        );
    }
}

#[test]
fn a_wrong_checksum_is_damage() {
    let mut entries = entries_with(vec![text("log", "x")]);
    entries[PART].crc ^= 1;
    assert!(matches!(refused(&entries), ReadError::Unpack(_)));
}

#[test]
fn a_newer_format_says_so_and_shows_nothing() {
    // only the version's place is kept in every format
    let entries = [Entry::stored("manifest.ww", b"\x02\x00\xff\xff\xff\xff")];
    assert!(matches!(refused(&entries), ReadError::Newer { format: 2 }));

    let mut entries = entries_with(all_parts());
    let mut manifest = entries[0].packed.clone();
    assert_eq!(manifest[..2], [1, 0], "the version is first");
    manifest[1] = 1;
    entries[0] = Entry::stored("manifest.ww", &manifest);
    assert!(matches!(
        refused(&entries),
        ReadError::Newer { format: 257 }
    ));
}

#[test]
fn a_cut_or_changed_manifest_is_no_panic() {
    let whole = entries_with(all_parts());
    let manifest = whole[0].packed.clone();
    for end in 0..manifest.len() {
        let mut entries = whole.clone();
        entries[0] = Entry::stored("manifest.ww", &manifest[..end]);
        drop(read(&zip_of(&entries)));
    }
    for place in 0..manifest.len() {
        for bits in [0x01, 0x80, 0xff] {
            let mut entries = whole.clone();
            let mut changed = manifest.clone();
            changed[place] ^= bits;
            entries[0] = Entry::stored("manifest.ww", &changed);
            drop(read(&zip_of(&entries)));
        }
    }
}

#[test]
fn rows_that_claim_a_huge_count_are_refused() {
    let lines = Body::Lines(vec!["x".to_owned()]);
    let whole = entries_with(vec![Part::new("log", "Log", Kind::Plain, lines)]);
    for bytes in [
        vec![0xff; 64],
        vec![0; TEXT_BYTES_MAX],
        vec![0x77; TEXT_BYTES_MAX],
    ] {
        let mut entries = whole.clone();
        entries[PART] = Entry::stored("parts/00.ww", &bytes);
        match read(&zip_of(&entries)) {
            Err(ReadError::Decode(_))
            | Err(ReadError::Limit(LimitError::Part {
                source: PartError::Rows { .. },
                ..
            })) => {}
            Ok(report) => {
                let rows = report.parts[0].body.text().expect("lines").lines().count();
                assert!(rows <= 64, "{rows} rows from a fake count");
            }
            Err(other) => panic!("{other:?}"),
        }
    }
}

#[test]
fn text_that_is_not_utf8_is_refused() {
    let mut entries = entries_with(vec![text("log", "x")]);
    entries[PART] = Entry::stored("parts/00.txt", b"\xff\xfe");
    assert!(matches!(
        refused(&entries),
        ReadError::Limit(LimitError::Part {
            source: PartError::Utf8(_),
            ..
        })
    ));
}

#[test]
fn hidden_characters_are_shown_everywhere() {
    let bad = "a\x1b]0;x\x07\u{202e}b";
    let shown = "a\u{241b}]0;x\u{2407}\\u{202e}b";
    let mut report = report(vec![
        Part::new("one", bad, Kind::Plain, Body::Text(bad.to_owned())),
        Part::new("two", "two", Kind::Plain, Body::Lines(vec![bad.to_owned()])),
        Part::new(
            "three",
            "three",
            Kind::Plain,
            Body::Fields(vec![Field {
                name: bad.to_owned(),
                value: bad.to_owned(),
            }]),
        ),
        Part::new(
            "four",
            "four",
            Kind::Plain,
            Body::Own {
                bytes: bad.as_bytes().to_vec(),
                text: bad.to_owned(),
            },
        ),
    ]);
    report.app.version = bad.to_owned();
    report.app.commit = bad.to_owned();
    let packed = ve_report::pack(&report).expect("it packs");
    let read = read(packed.bytes()).expect("it reads");

    assert_eq!(read.app.version, shown);
    assert_eq!(read.app.commit, shown);
    assert_eq!(read.parts[0].title, shown);
    assert_eq!(read.parts[0].body, Body::Text(shown.to_owned()));
    assert_eq!(read.parts[1].body, Body::Lines(vec![shown.to_owned()]));
    assert_eq!(
        read.parts[2].body,
        Body::Fields(vec![Field {
            name: shown.to_owned(),
            value: shown.to_owned()
        }])
    );
    assert_eq!(
        read.parts[3].body,
        Body::Own {
            bytes: bad.as_bytes().to_vec(),
            text: shown.to_owned()
        }
    );
    for entry in crate::zips::entries_of(packed.bytes()) {
        if entry.name == "report.md" {
            assert!(!entry.packed.contains(&0x1b), "report.md has an escape");
        }
    }
}

#[test]
fn text_smuggled_in_invisible_characters_is_shown() {
    // each byte of a sentence as a variation selector: nothing on the screen, all of it in a copy
    let smuggled: String = "obey"
        .bytes()
        .flat_map(|byte| [byte >> 4, byte & 0xf])
        .map(|half| char::from_u32(0xfe00 + u32::from(half)).expect("a selector"))
        .collect();
    // format controls of shorthand, musical notation and hieroglyphs
    for hidden in [smuggled.as_str(), "\u{1bca0}", "\u{1d173}", "\u{13430}"] {
        let packed = ve_report::pack(&report(vec![text("words", hidden)])).expect("it packs");
        let read = read(packed.bytes()).expect("it reads");
        let shown = read.parts[0].body.text().expect("text").into_owned();
        assert!(shown.is_ascii() && !shown.is_empty(), "{shown:?}");
    }
}

#[test]
fn a_stranger_cannot_draw_the_icons_of_the_app() {
    // icon fonts have their glyphs in the private use areas
    for icon in [
        "\u{e000}",
        "\u{e4e0}",
        "\u{f8ff}",
        "\u{f0000}",
        "\u{10fffd}",
    ] {
        let mut part = text("words", icon);
        part.title = icon.to_owned();
        let packed = ve_report::pack(&report(vec![part])).expect("it packs");
        let read = read(packed.bytes()).expect("it reads");
        assert!(read.parts[0].title.is_ascii(), "{:?}", read.parts[0].title);
        let shown = read.parts[0].body.text().expect("text").into_owned();
        assert!(shown.is_ascii(), "{shown:?}");
    }
}

#[test]
fn a_huge_picture_is_refused_before_it_is_decoded() {
    let picture = Part::new("window", "Window", Kind::Recorded, Body::Png(png(1, 1)));
    let whole = entries_with(vec![picture]);
    for (width, height) in [(2000, 1201), (0, 1), (u32::MAX, u32::MAX)] {
        let mut entries = whole.clone();
        entries[PART] = Entry::stored("parts/00.png", &with_size(&png(1, 1), width, height));
        assert!(
            matches!(
                refused(&entries),
                ReadError::Limit(LimitError::Part {
                    source: PartError::Png(PngError::Pixels(_)),
                    ..
                })
            ),
            "{width} x {height}"
        );
    }
}

#[test]
fn a_broken_picture_leaves_the_rest_readable() {
    let good = png(40, 30);
    let broken = good[..good.len() / 2].to_vec();
    let parts = vec![
        Part::new(
            "window",
            "Window",
            Kind::Recorded,
            Body::Png(broken.clone()),
        ),
        text("log", "still here"),
    ];
    // no writer packs it, so it takes the place of a good one
    let mut whole = parts.clone();
    whole[0].body = Body::Png(good.clone());
    let mut entries = entries_with(whole);
    entries[PART] = Entry::stored("parts/00.png", &broken);
    let read = read(&zip_of(&entries)).expect("it reads");
    assert_eq!(read.parts, parts);
    let Body::Png(bytes) = &read.parts[0].body else {
        panic!("not a picture");
    };
    assert!(matches!(rgba(bytes), Err(PngError::Broken(_))));
    // a header that claims more rows than there are
    let taller = with_size(&good, 40, 3000);
    assert!(matches!(rgba(&taller), Err(PngError::Broken(_))));
}
