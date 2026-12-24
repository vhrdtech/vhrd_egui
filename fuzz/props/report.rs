//! The property of the `report` target, also replayed over its seeds by ve_report's tests.

use ve_report::limits::{
    OWN_BYTES_MAX, PARTS_MAX, PNG_BYTES_MAX, PNG_PIXELS_MAX, ROWS_MAX, TEXT_BYTES_MAX,
};
use ve_report::{Body, Report, pack, png, read, visible_line, visible_text};

/// How much longer a text can get when its hidden characters are written out: 2 bytes become 7.
const VISIBLE_GROWTH_MAX: usize = 4;

/// Bytes of an entry's local header before its name.
const HEADER_BYTES: usize = 30;

/// `data` is refused, or is a report within every limit that shows no hidden character and packs to itself again.
///
/// Checked a second time with the checksums of its stored entries put right, else hardly a change gets past them.
pub fn report(data: &[u8]) {
    check(data);
    let mut repaired = data.to_vec();
    repair(&mut repaired);
    if repaired != data {
        check(&repaired);
    }
}

/// Writes the right checksum into the header of each stored entry, from the front as the reader goes.
fn repair(zip: &mut [u8]) {
    let mut rest = zip;
    while let Some((header, after)) = rest.split_at_mut_checked(HEADER_BYTES) {
        if !header.starts_with(b"PK\x03\x04") {
            return;
        }
        let short = |at: usize| usize::from(u16::from_le_bytes([header[at], header[at + 1]]));
        let packed_size = short(18) | short(20) << 16;
        let (method, names) = (short(8), short(26) + short(28));
        let Some((entry, next)) = names
            .checked_add(packed_size)
            .and_then(|len| after.split_at_mut_checked(len))
        else {
            return;
        };
        if method == 0 {
            let mut crc = flate2::Crc::new();
            crc.update(&entry[names..]);
            header[14..18].copy_from_slice(&crc.sum().to_le_bytes());
        }
        rest = next;
    }
}

fn check(data: &[u8]) {
    let Ok(report) = read(data) else {
        return;
    };
    assert!(report.parts.len() <= PARTS_MAX, "too many parts");
    shown(&report.app.id);
    shown(&report.app.version);
    shown(&report.app.commit);
    for part in &report.parts {
        assert!(part.on, "a part that was read is on");
        shown(&part.id);
        shown(&part.title);
        body(&part.body);
    }
    // writing hidden characters out can take a text over its limit
    if let Ok(packed) = pack(&report) {
        let again: Report = read(packed.bytes()).expect("a packed report reads");
        assert_eq!(again, report, "it changed on the way");
    }
}

fn body(body: &Body) {
    if let Some(text) = body.text() {
        assert!(
            text.len() <= VISIBLE_GROWTH_MAX * TEXT_BYTES_MAX,
            "too much text"
        );
        assert_eq!(visible_text(&text), text, "a hidden character");
    }
    match body {
        Body::Text(_) => {}
        Body::Lines(lines) => assert!(lines.len() <= ROWS_MAX, "too many lines"),
        Body::Fields(fields) => assert!(fields.len() <= ROWS_MAX, "too many fields"),
        Body::Own { bytes, .. } => assert!(bytes.len() <= OWN_BYTES_MAX, "too many bytes"),
        Body::Png(bytes) => {
            assert!(bytes.len() <= PNG_BYTES_MAX, "a picture of too many bytes");
            let size = png::size(bytes).expect("a picture that was read has a size");
            let pixels = u64::from(size.width) * u64::from(size.height);
            assert!(pixels <= PNG_PIXELS_MAX, "too many pixels");
            if let Ok(picture) = png::rgba(bytes) {
                assert_eq!(picture.size, size, "two sizes");
                let bytes = u64::try_from(picture.pixels.len()).expect("a length");
                assert_eq!(bytes, 4 * pixels, "pixels of another size");
            }
        }
    }
}

fn shown(line: &str) {
    assert_eq!(visible_line(line), line, "a hidden character");
}
