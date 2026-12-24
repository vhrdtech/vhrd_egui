//! What is written comes back, and what is over a limit is refused with its part's name.

use ve_report::limits::{
    OWN_BYTES_MAX, PARTS_MAX, PNG_BYTES_MAX, ROWS_MAX, TEXT_BYTES_MAX, TITLE_BYTES_MAX,
};
use ve_report::png::{PngError, Size, rgba};
use ve_report::{Body, Field, Kind, LimitError, Part, PartError, Report, WriteError, pack, read};

use crate::zips::{
    Entry, all_parts, entries_of, entries_with, png, report, text, with_chunk, with_size, zip_of,
};

fn round_trip(report: &Report) -> Report {
    read(pack(report).expect("it packs").bytes()).expect("it reads")
}

/// The part and the reason `report` is refused for.
fn refusal(report: &Report) -> (String, PartError) {
    match pack(report) {
        Err(WriteError::Limit(LimitError::Part { id, source })) => (id, source),
        other => panic!("not refused for a part: {other:?}"),
    }
}

/// Bytes that do not get smaller in a zip.
fn noise(len: usize) -> Vec<u8> {
    let mut state = 1_u64;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[3]
        })
        .collect()
}

fn own(id: &str, bytes: Vec<u8>) -> Part {
    let text = String::new();
    Part::new(id, id, Kind::Recorded, Body::Own { bytes, text })
}

#[test]
fn every_body_comes_back() {
    let report = report(all_parts());
    assert_eq!(round_trip(&report), report);
}

#[test]
fn a_report_without_parts_comes_back() {
    let report = report(Vec::new());
    assert_eq!(round_trip(&report), report);
}

#[test]
fn the_manifest_is_first_and_names_come_from_places() {
    let packed = pack(&report(all_parts())).expect("it packs");
    assert_eq!(
        packed.file_name(),
        "example-app-report-2026-12-24-182005.zip"
    );
    let names: Vec<String> = entries_of(packed.bytes())
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(
        names,
        [
            "manifest.ww",
            "report.md",
            "parts/00.txt",
            "parts/01.ww",
            "parts/02.ww",
            "parts/03.png",
            "parts/04.bin",
            "parts/04.txt",
            "parts/05.txt",
        ]
    );
}

#[test]
fn a_part_that_is_off_leaves_no_trace() {
    let secret = "off-the-record";
    let mut parts = all_parts();
    parts.push(Part::new(
        "secret-part",
        "Hidden title",
        Kind::Terminal,
        Body::Text(secret.to_owned()),
    ));
    let packed = pack(&report(parts)).expect("it packs");
    for entry in entries_of(packed.bytes()) {
        let content = String::from_utf8_lossy(&entry.packed).into_owned();
        for trace in [secret, "secret-part", "Hidden title"] {
            assert!(!content.contains(trace), "{} has {trace}", entry.name);
        }
    }
    assert_eq!(read(packed.bytes()).expect("it reads").parts, all_parts());
}

#[test]
fn a_line_break_in_a_row_makes_no_second_row() {
    let field = Field {
        name: "os\nver".to_owned(),
        value: "Linux\napp: 9.9".to_owned(),
    };
    let parts = vec![
        text("words", "one\ntwo"),
        Part::new(
            "log",
            "Log",
            Kind::Plain,
            Body::Lines(vec!["a\nERROR forged".to_owned(), "b\tc".to_owned()]),
        ),
        Part::new("system", "System", Kind::Plain, Body::Fields(vec![field])),
    ];
    let shown = [
        "one\ntwo",
        "a\u{240a}ERROR forged\nb\tc\n",
        "os\u{240a}ver: Linux\u{240a}app: 9.9\n",
    ];
    for (part, shown) in parts.iter().zip(shown) {
        assert_eq!(part.body.text().as_deref(), Some(shown));
    }

    let packed = pack(&report(parts.clone())).expect("it packs");
    let entries = entries_of(packed.bytes());
    let readable = str::from_utf8(&entries[1].packed).expect("text");
    for shown in shown {
        assert!(readable.contains(shown), "{readable}");
    }
    let read = read(packed.bytes()).expect("it reads");
    for (part, shown) in read.parts.iter().zip(shown) {
        assert_eq!(part.body.text().as_deref(), Some(shown));
    }
}

#[test]
fn the_limit_of_a_text_counts_its_marked_line_breaks() {
    // a break takes 1 byte in the row and 3 as its mark
    let breaks = |count: usize| {
        let lines = Body::Lines(vec!["\n".repeat(count)]);
        report(vec![Part::new("log", "Log", Kind::Plain, lines)])
    };
    let most = (TEXT_BYTES_MAX - 1) / 3;
    assert_eq!(round_trip(&breaks(most)), breaks(most));
    let (_, source) = refusal(&breaks(most + 1));
    assert!(matches!(source, PartError::Text { bytes } if bytes == 3 * (most + 1) + 1));
}

#[test]
fn the_limits_themselves_are_allowed() {
    let mut parts: Vec<Part> = (0..PARTS_MAX - 3)
        .map(|index| text(&format!("p{index}"), ""))
        .collect();
    parts.push(text("text", &"x".repeat(TEXT_BYTES_MAX)));
    parts.push(own("own", vec![0; OWN_BYTES_MAX]));
    parts.push(Part::new(
        "lines",
        "t".repeat(TITLE_BYTES_MAX),
        Kind::Plain,
        Body::Lines(vec!["y".repeat(TEXT_BYTES_MAX / ROWS_MAX - 1); ROWS_MAX]),
    ));
    let report = report(parts);
    assert_eq!(round_trip(&report), report);
}

#[test]
fn what_is_over_a_limit_is_named() {
    let over_text = TEXT_BYTES_MAX + 1;
    let fields = vec![
        Field {
            name: String::new(),
            value: String::new()
        };
        ROWS_MAX + 1
    ];
    let with = |body| {
        report(vec![
            text("fine", ""),
            Part::new("bad", "Bad", Kind::Plain, body),
        ])
    };

    let (id, source) = refusal(&with(Body::Text("x".repeat(over_text))));
    assert_eq!(id, "bad");
    assert!(matches!(source, PartError::Text { bytes } if bytes == over_text));
    let (_, source) = refusal(&with(Body::Fields(fields)));
    assert!(matches!(source, PartError::Rows { count } if count == ROWS_MAX + 1));
    let (_, source) = refusal(&with(Body::Own {
        bytes: vec![0; OWN_BYTES_MAX + 1],
        text: String::new(),
    }));
    assert!(matches!(source, PartError::Own { .. }));
    let (_, source) = refusal(&with(Body::Png(vec![0; PNG_BYTES_MAX + 1])));
    assert!(matches!(source, PartError::Png(PngError::Bytes { .. })));
    let (_, source) = refusal(&with(Body::Png(with_size(&png(1, 1), 2000, 1201))));
    assert!(matches!(source, PartError::Png(PngError::Pixels(_))));
    let (_, source) = refusal(&report(vec![text("same", ""), text("same", "")]));
    assert!(matches!(source, PartError::SameId));
    let (id, source) = refusal(&report(vec![text("../up\x1b", "")]));
    assert_eq!(id, "../up\u{241b}");
    assert!(matches!(source, PartError::Id));

    let many: Vec<Part> = (0..=PARTS_MAX)
        .map(|index| text(&format!("p{index}"), ""))
        .collect();
    assert!(matches!(
        pack(&report(many)),
        Err(WriteError::Limit(LimitError::Parts { count })) if count == PARTS_MAX + 1
    ));
    let mut app = report(Vec::new());
    app.app.id = "../app".to_owned();
    assert!(matches!(
        pack(&app),
        Err(WriteError::Limit(LimitError::AppId))
    ));
}

#[test]
fn the_part_that_makes_the_report_too_large_is_named() {
    let parts = (0..17)
        .map(|index| own(&format!("p{index}"), vec![0; OWN_BYTES_MAX]))
        .collect();
    let refused = pack(&report(parts));
    assert!(
        matches!(&refused, Err(WriteError::Unpacked { part }) if part == "p15"),
        "{refused:?}"
    );

    let mut parts: Vec<Part> = (0..5)
        .map(|index| own(&format!("p{index}"), noise(900 << 10)))
        .collect();
    parts.insert(2, own("heavy", noise(OWN_BYTES_MAX)));
    let refused = pack(&report(parts));
    assert!(
        matches!(&refused, Err(WriteError::Zipped { part, .. }) if part == "heavy"),
        "{refused:?}"
    );
}

#[test]
fn a_picture_with_more_than_its_pixels_is_refused_by_the_writer_only() {
    let good = png(3, 2);
    let with = |bytes: &[u8]| {
        report(vec![
            text("fine", ""),
            Part::new(
                "window",
                "Window",
                Kind::Recorded,
                Body::Png(bytes.to_vec()),
            ),
        ])
    };
    let is_read = |bytes: &[u8]| {
        let mut entries = entries_with(with(&good).parts);
        let last = entries.len() - 1;
        entries[last] = Entry::stored("parts/01.png", bytes);
        read(&zip_of(&entries)).expect("the reader shows the rest") == with(bytes)
    };

    for name in [b"tEXt", b"zTXt", b"iTXt", b"eXIf", b"tIME", b"prVt"] {
        let more = with_chunk(&good, name, b"/home/somebody");
        let (id, source) = refusal(&with(&more));
        assert_eq!(id, "window");
        assert!(
            matches!(source, PartError::Png(PngError::Chunk { name: found }) if found == *name),
            "{source:?}"
        );
        assert!(is_read(&more));
    }

    let after = [good.as_slice(), b"more"].concat();
    let (id, source) = refusal(&with(&after));
    assert_eq!(id, "window");
    assert!(matches!(
        source,
        PartError::Png(PngError::AfterEnd { bytes: 4 })
    ));
    assert!(is_read(&after));

    // the chunks of a palette's picture are fine, and one that is cut off is not
    for name in [b"PLTE", b"tRNS", b"IDAT"] {
        pack(&with(&with_chunk(&good, name, &[0; 3]))).expect("it packs");
    }
    let cut = &good[..good.len() - 1];
    let (_, source) = refusal(&with(cut));
    assert!(matches!(source, PartError::Png(PngError::Broken(_))));
    assert!(is_read(cut));
}

#[test]
fn a_picture_gives_its_pixels() {
    let picture = rgba(&png(3, 2)).expect("a picture");
    assert_eq!(
        picture.size,
        Size {
            width: 3,
            height: 2
        }
    );
    assert_eq!(picture.pixels, [0x80, 0x80, 0x80, 0xff].repeat(6));
}
