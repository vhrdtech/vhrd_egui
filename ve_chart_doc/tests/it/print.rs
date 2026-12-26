//! PNG and PDF, with a font of this repository.

use ve_chart_doc::Kind;
use ve_chart_doc::print::{Fonts, PrintError};

use crate::make;

fn fonts() -> Fonts {
    let sans = include_bytes!("../../../ve_theme/fonts/IBMPlexSans-Regular.ttf");
    Fonts::new([sans.to_vec()]).unwrap()
}

#[test]
fn a_picture_is_as_large_as_it_says_and_has_its_texts() {
    let made = make(Kind::named("fit").unwrap().example).unwrap();
    let drawing = made.draw().unwrap();
    let png = drawing.png(150.0, &fonts()).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    // 120 mm and 95 mm at 150 dots to the inch
    assert_eq!([side(16), side(20)], [709, 561]);
    assert!(drawing.png(1e6, &fonts()).is_err());
    assert!(drawing.png(f32::NAN, &fonts()).is_err());
    let pdf = drawing.pdf(&fonts()).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("IBMPlexSans"), "the font is in it");
    // 120 mm are 340.16 pt
    assert!(
        text.contains("[0 0 340."),
        "the page is as large as the picture"
    );
}

#[test]
fn without_a_font_nothing_is_printed() {
    assert!(matches!(
        Fonts::new([vec![1, 2, 3]]),
        Err(PrintError::NoFont)
    ));
}
