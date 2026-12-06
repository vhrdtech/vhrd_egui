use super::*;

/// The weather station reading of the WireWeaver book: `station: "roof"`, `temperature: 2150`, `humidity:
/// Some(48)`, `battery_low: false`, the string's length in the last nibble.
fn reading() -> (Layout, Vec<u8>) {
    let fields = vec![
        Field::new("station", Kind::Value, Span::bytes(0, 4))
            .interp(Interp::Bits)
            .text("\"roof\""),
        Field::new("temperature", Kind::Value, Span::bytes(4, 2)).interp(Interp::Signed),
        Field::new("humidity is Some", Kind::Flag, Span::new(48, 1)).interp(Interp::Bool),
        Field::new("padding", Kind::Padding, Span::new(49, 7)),
        Field::new("humidity", Kind::Value, Span::bytes(7, 1)),
        Field::new("battery_low", Kind::Flag, Span::new(64, 1)).interp(Interp::Bool),
        Field::new("padding", Kind::Padding, Span::new(65, 3)),
        Field::new("length of station", Kind::Header, Span::new(68, 4)),
    ];
    let bytes = vec![0x72, 0x6f, 0x6f, 0x66, 0x66, 0x08, 0x80, 0x30, 0x04];
    (Layout::new(BitOrder::MsbFirst, fields).unwrap(), bytes)
}

#[test]
fn the_book_reading_reads_back() {
    let (l, b) = reading();
    assert_eq!(l.len_bytes(), 9);
    assert_eq!(l.value(1, &b).unwrap(), Value::Signed(2150));
    assert_eq!(l.value(2, &b).unwrap(), Value::Bool(true));
    assert_eq!(l.value(4, &b).unwrap(), Value::Unsigned(48));
    assert_eq!(l.value(5, &b).unwrap(), Value::Bool(false));
    assert_eq!(l.value(7, &b).unwrap(), Value::Unsigned(4));
    assert_eq!(l.display(0, &b), "\"roof\"");
    assert_eq!(
        l.kinds(),
        vec![Kind::Header, Kind::Flag, Kind::Value, Kind::Padding]
    );
}

#[test]
fn writing_a_value_touches_only_its_bits() {
    let (l, mut b) = reading();
    l.set_raw(4, &mut b, 50).unwrap();
    assert_eq!(b[7], 50);
    l.set_raw(1, &mut b, 0x1234).unwrap();
    assert_eq!(&b[4..6], &[0x34, 0x12], "low byte first");
    l.set_raw(7, &mut b, 7).unwrap();
    assert_eq!(b[8], 0x07);
    l.set_raw(5, &mut b, 1).unwrap();
    assert_eq!(
        b[8], 0x87,
        "battery_low is bit 7 of the last byte, the nibble stays"
    );
}

#[test]
fn msb_first_big_endian_crosses_bytes() {
    // 12 bits from bit 4: the low nibble of byte 0 and all of byte 1.
    let l = Layout::new(
        BitOrder::MsbFirst,
        vec![Field::new("v", Kind::Value, Span::new(4, 12)).endian(Endian::Big)],
    )
    .unwrap();
    let b = [0xab, 0xcd];
    assert_eq!(l.raw(0, &b).unwrap(), 0xbcd);
    let mut w = [0xa0, 0x00];
    l.set_raw(0, &mut w, 0xbcd).unwrap();
    assert_eq!(w, b);
}

#[test]
fn lsb_first_little_endian_is_can_intel() {
    // A 12-bit Intel signal from bit 4: bits 4..8 of byte 0 are its low nibble, byte 1 its high byte.
    let l = Layout::new(
        BitOrder::LsbFirst,
        vec![Field::new("v", Kind::Value, Span::new(4, 12))],
    )
    .unwrap();
    let b = [0xc0, 0xab];
    assert_eq!(l.raw(0, &b).unwrap(), 0xabc);
    let mut w = [0x0f, 0];
    l.set_raw(0, &mut w, 0xabc).unwrap();
    assert_eq!(w, [0xcf, 0xab]);
}

#[test]
fn split_spans_read_in_span_order() {
    // Little endian: the second span is the high part.
    let l = Layout::new(
        BitOrder::LsbFirst,
        vec![Field::new("v", Kind::Value, Span::new(0, 4)).span(Span::new(12, 4))],
    )
    .unwrap();
    assert_eq!(l.raw(0, &[0x0a, 0xb0]).unwrap(), 0xba);
}

#[test]
fn flip_and_bit_follow_the_order() {
    let msb = Layout::new(BitOrder::MsbFirst, vec![]).unwrap();
    let lsb = Layout::new(BitOrder::LsbFirst, vec![]).unwrap();
    let mut b = [0_u8];
    msb.flip(0, &mut b).unwrap();
    assert_eq!(b, [0x80]);
    lsb.flip(0, &mut b).unwrap();
    assert_eq!(b, [0x81]);
    assert_eq!(lsb.bit(7, &b), Some(true));
    assert_eq!(lsb.bit(8, &b), None);
    assert_eq!(
        msb.flip(9, &mut b),
        Err(ValueError::Missing { byte: 1, len: 1 })
    );
}

#[test]
fn locate_and_bit_at_are_inverse() {
    for order in [BitOrder::MsbFirst, BitOrder::LsbFirst] {
        for bit in 0..32 {
            let (byte, pos) = order.locate(bit);
            assert_eq!(order.bit_at(byte, pos), bit);
        }
    }
}

#[test]
fn a_short_buffer_is_an_error_not_a_panic() {
    let (l, b) = reading();
    assert_eq!(
        l.value(7, &b[..8]),
        Err(ValueError::Missing { byte: 8, len: 8 })
    );
    let mut short = b[..8].to_vec();
    assert!(l.set_raw(7, &mut short, 1).is_err());
    assert_eq!(&short[..], &b[..8], "a refused write changes nothing");
}

#[test]
fn bad_layouts_are_refused() {
    let overlap = Layout::new(
        BitOrder::MsbFirst,
        vec![
            Field::new("a", Kind::Value, Span::new(0, 8)),
            Field::new("b", Kind::Value, Span::new(7, 2)),
        ],
    );
    assert_eq!(
        overlap,
        Err(LayoutError::Overlap {
            bit: 7,
            first: "a".into(),
            second: "b".into()
        })
    );
    let empty = Layout::new(
        BitOrder::MsbFirst,
        vec![Field::new("a", Kind::Value, Span::new(0, 0))],
    );
    assert!(matches!(empty, Err(LayoutError::Empty { .. })));
    let wide = Layout::new(
        BitOrder::MsbFirst,
        vec![Field::new("a", Kind::Value, Span::bytes(0, 9))],
    );
    assert!(matches!(wide, Err(LayoutError::TooWide { width: 72, .. })));
    let long = Layout::new(
        BitOrder::MsbFirst,
        vec![Field::new("a", Kind::Value, Span::bytes(LEN_BYTES_MAX, 1)).interp(Interp::Bits)],
    );
    assert!(matches!(long, Err(LayoutError::TooLong { .. })));
}

#[test]
fn typed_values_parse_with_their_range() {
    let l = Layout::new(
        BitOrder::LsbFirst,
        vec![
            Field::new("u", Kind::Value, Span::new(0, 8)),
            Field::new("s", Kind::Value, Span::new(8, 8)).interp(Interp::Signed),
            Field::new("mode", Kind::Tag, Span::new(16, 2)).names([(0, "Input"), (1, "Output")]),
            Field::new("en", Kind::Flag, Span::new(18, 1)).interp(Interp::Bool),
        ],
    )
    .unwrap();
    assert_eq!(l.parse(0, "0x2a"), Ok(42));
    assert_eq!(l.parse(0, "0b1_0000"), Ok(16));
    assert_eq!(
        l.parse(0, "256"),
        Err(ParseError::OutOfRange {
            input: "256".into(),
            range: "0 to 255".into()
        })
    );
    assert_eq!(l.parse(1, "-3"), Ok(0xfd));
    assert_eq!(l.parse(1, "0xfd"), Ok(0xfd));
    assert!(matches!(
        l.parse(1, "128"),
        Err(ParseError::OutOfRange { .. })
    ));
    assert_eq!(l.parse(2, "output"), Ok(1));
    assert_eq!(l.parse(2, "3"), Ok(3));
    assert!(matches!(
        l.parse(2, "Analog"),
        Err(ParseError::NotUnderstood { .. })
    ));
    assert_eq!(l.parse(3, "true"), Ok(1));
    assert_eq!(l.parse(0, " "), Err(ParseError::Empty));
    let mut b = [0, 0, 0];
    l.set_raw(1, &mut b, 0xfd).unwrap();
    assert_eq!(l.value(1, &b), Ok(Value::Signed(-3)));
    assert_eq!(l.edit_text(2, &b).unwrap(), "Input");
    assert_eq!(l.display(2, &[0, 0, 3]), "3 (not a listed value)");
}

#[test]
fn a_64_bit_field_reads_and_writes_whole() {
    let l = Layout::new(
        BitOrder::MsbFirst,
        vec![Field::new("v", Kind::Value, Span::bytes(0, 8)).interp(Interp::Signed)],
    )
    .unwrap();
    let mut b = [0_u8; 8];
    l.set_raw(0, &mut b, u64::MAX).unwrap();
    assert_eq!(b, [0xff; 8]);
    assert_eq!(l.value(0, &b), Ok(Value::Signed(-1)));
    assert_eq!(l.parse(0, &i64::MIN.to_string()), Ok(1 << 63));
}
