//! A sample report, and zips byte by byte: also ones no writer makes.

use std::io::{Cursor, Read, Write};

use flate2::Compression;
use flate2::write::DeflateEncoder;
use ve_report::{App, Body, Field, Kind, Part, Report, UtcSeconds, pack};

/// One entry with its local header, whose numbers can lie.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub flags: u16,
    pub method: u16,
    pub crc: u32,
    pub packed_size: u32,
    pub size: u32,
    /// The bytes as they stand in the zip.
    pub packed: Vec<u8>,
}

impl Entry {
    pub fn stored(name: &str, bytes: &[u8]) -> Self {
        let mut crc = flate2::Crc::new();
        crc.update(bytes);
        let size = u32::try_from(bytes.len()).expect("a small entry");
        Self {
            name: name.to_owned(),
            flags: 0,
            method: 0,
            crc: crc.sum(),
            packed_size: size,
            size,
            packed: bytes.to_vec(),
        }
    }

    pub fn deflated(name: &str, bytes: &[u8]) -> Self {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(bytes).expect("a Vec takes every write");
        let packed = encoder.finish().expect("a Vec takes every write");
        Self {
            method: 8,
            packed_size: u32::try_from(packed.len()).expect("a small entry"),
            packed,
            ..Self::stored(name, bytes)
        }
    }
}

/// The entries one after another, then an empty directory: the reader does not look at it.
pub fn zip_of(entries: &[Entry]) -> Vec<u8> {
    let mut zip = Vec::new();
    for entry in entries {
        zip.extend(b"PK\x03\x04");
        for field in [20, entry.flags, entry.method, 0, 0x21] {
            zip.extend(u16::to_le_bytes(field));
        }
        for field in [entry.crc, entry.packed_size, entry.size] {
            zip.extend(field.to_le_bytes());
        }
        let name = u16::try_from(entry.name.len()).expect("a short name");
        zip.extend(name.to_le_bytes());
        zip.extend([0, 0]);
        zip.extend(entry.name.as_bytes());
        zip.extend(&entry.packed);
    }
    zip.extend(b"PK\x05\x06");
    zip.extend([0; 18]);
    zip
}

/// The entries of `zip`, stored.
pub fn entries_of(zip: &[u8]) -> Vec<Entry> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).expect("a zip");
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).expect("an entry");
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).expect("it unpacks");
            let name = file.name().expect("a name").into_owned();
            Entry::stored(&name, &bytes)
        })
        .collect()
}

/// The entries of a report of `parts`.
pub fn entries_with(parts: Vec<Part>) -> Vec<Entry> {
    entries_of(pack(&report(parts)).expect("a report").bytes())
}

pub fn report(parts: Vec<Part>) -> Report {
    Report {
        app: App {
            id: "example-app".to_owned(),
            version: "1.2.0".to_owned(),
            commit: "a1b2c3d".to_owned(),
        },
        time: UtcSeconds(1_798_136_405),
        parts,
    }
}

pub fn text(id: &str, text: &str) -> Part {
    Part::new(id, id, Kind::Plain, Body::Text(text.to_owned()))
}

/// A part of every kind and body, all on.
pub fn all_parts() -> Vec<Part> {
    let mut terminal = Part::new(
        "terminal",
        "Terminal",
        Kind::Terminal,
        Body::Text("$ ls\n".to_owned()),
    );
    terminal.on = true;
    vec![
        text("words", "It broke.\n\tTwice, Grüße\n"),
        Part::new(
            "log",
            "Log lines",
            Kind::Plain,
            Body::Lines(vec![
                "started".to_owned(),
                String::new(),
                "ended".to_owned(),
            ]),
        ),
        Part::new(
            "system",
            "System",
            Kind::Plain,
            Body::Fields(vec![Field {
                name: "os".to_owned(),
                value: "Linux".to_owned(),
            }]),
        ),
        Part::new("window", "Window", Kind::Recorded, Body::Png(png(3, 2))),
        Part::new(
            "signals",
            "Signals",
            Kind::Recorded,
            Body::Own {
                bytes: vec![0, 1, 0xff],
                text: "3 bytes".to_owned(),
            },
        ),
        terminal,
    ]
}

/// A gray picture.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("a header");
    let pixels = usize::try_from(width * height).expect("a small picture");
    writer
        .write_image_data(&vec![0x80; pixels])
        .expect("the pixels");
    writer.finish().expect("the end");
    bytes
}

/// `png` with another size in its header, its checksum right.
pub fn with_size(png: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut png = png.to_vec();
    png[16..20].copy_from_slice(&width.to_be_bytes());
    png[20..24].copy_from_slice(&height.to_be_bytes());
    let mut crc = flate2::Crc::new();
    crc.update(&png[12..29]);
    png[29..33].copy_from_slice(&crc.sum().to_be_bytes());
    png
}

/// `png` with a chunk of `name` and `data` before its end.
pub fn with_chunk(png: &[u8], name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let (before, end) = png.split_at(png.len() - 12);
    let mut crc = flate2::Crc::new();
    crc.update(name);
    crc.update(data);
    let len = u32::try_from(data.len()).expect("a small chunk");
    [
        before,
        &len.to_be_bytes(),
        name,
        data,
        &crc.sum().to_be_bytes(),
        end,
    ]
    .concat()
}
