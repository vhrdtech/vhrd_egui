//! The example of each kind: its picture and what was read from it, against the files beside; faults at other sizes.
//!
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_chart_doc --test it examples` writes them anew, to be looked at.
#![expect(
    clippy::disallowed_methods,
    reason = "a test on the desk reads and writes its pictures; it never runs in a browser"
)]

use std::path::Path;

use ve_chart::{PlainFont, check};
use ve_chart_doc::{Document, Kind, Theme, kinds};

use crate::make;

/// What an example gives, as text.
fn answer(kind: &Kind) -> String {
    let made = make(kind.example).unwrap_or_else(|e| panic!("{}: {e}", kind.name));
    let json = serde_json::to_string_pretty(&made.read).unwrap();
    format!(
        "{}\n\n{}\nAssumed:\n{}\n\n{}\n{json}\n",
        made.caption,
        made.read.text(),
        made.assumed.join("\n"),
        made.draw().unwrap().description,
    )
}

#[test]
fn every_example_is_its_picture_and_its_answer() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures");
    let is_update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut changed = Vec::new();
    for kind in kinds() {
        let made = make(kind.example).unwrap_or_else(|e| panic!("{}: {e}", kind.name));
        let files = [
            (format!("{}.svg", kind.name), made.draw().unwrap().svg()),
            (format!("{}.txt", kind.name), answer(kind)),
        ];
        for (name, text) in files {
            let file = folder.join(name);
            if is_update {
                std::fs::write(&file, &text).unwrap();
            } else if std::fs::read_to_string(&file).ok().as_ref() != Some(&text) {
                changed.push(file);
            }
        }
    }
    assert!(changed.is_empty(), "other than the file: {changed:#?}");
}

#[test]
fn no_example_has_a_fault_in_any_look() {
    for kind in kinds() {
        let made = make(kind.example).unwrap();
        for (theme, scale, font) in [
            (Theme::Paper, 1.0, 8.0),
            (Theme::Paper, 1.4, 9.0),
            (Theme::Light, 1.0, 8.0),
            (Theme::Dark, 2.0, 10.0),
        ] {
            let mut look = made.look.clone();
            (look.theme, look.font_pt) = (theme, font);
            look.size_mm = look.size_mm.map(|s| s * scale);
            let drawing = made.draw_as(&look, &PlainFont).unwrap();
            assert_eq!(
                check(&made.chart, &drawing.scene),
                [],
                "{} {theme:?} {scale}",
                kind.name
            );
        }
    }
}

#[test]
fn a_document_is_written_back_as_it_was() {
    for kind in kinds() {
        let document = Document::read(kind.example).unwrap();
        let written = serde_json::to_string(&document).unwrap();
        let of = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        // whole numbers may lose their `.0`, nothing else may change
        assert_eq!(Document::read(&written).unwrap(), document, "{}", kind.name);
        assert_eq!(
            of(&written).as_object().unwrap().len(),
            of(kind.example).as_object().unwrap().len()
        );
    }
}

#[test]
fn curves_on_paper_differ_without_their_colours() {
    let kind = Kind::named("s_parameters").unwrap();
    let mut look = make(kind.example).unwrap().look;
    look.has_colour = false;
    let made = make(kind.example).unwrap();
    let svg = made.draw_as(&look, &PlainFont).unwrap().svg();
    assert!(
        svg.contains("stroke-dasharray"),
        "a dash for the second curve"
    );
    let greys = svg.split('#').skip(1).filter_map(|s| s.get(..6));
    for grey in greys.filter(|g| g.bytes().all(|b| b.is_ascii_hexdigit())) {
        let part = |i: usize| i32::from_str_radix(&grey[i..i + 2], 16).unwrap();
        assert!((part(0) - part(4)).abs() < 8, "a colour: #{grey}");
    }
}

#[test]
fn the_schema_names_every_field_that_an_example_uses() {
    let schema = serde_json::to_value(ve_chart_doc::Schema).unwrap();
    let names = |list: &serde_json::Value| -> Vec<String> {
        let fields = list.as_array().unwrap().iter();
        fields
            .map(|f| f["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let known = schema["kinds"].as_array().unwrap();
    assert_eq!(known.len(), kinds().len());
    for kind in known {
        assert!(kind["text"].as_str().unwrap().len() > 20);
        let fields = names(&kind["input"]);
        let used = kind["example"]["input"].as_object().unwrap().keys();
        used.for_each(|name| assert!(fields.contains(name), "{name}"));
        for field in kind["input"].as_array().unwrap() {
            let text = field["text"].as_str().unwrap();
            assert!(text.ends_with('.') && !text.contains('\n'), "{field}");
        }
    }
    assert_eq!(
        names(&schema["document"]),
        [
            "chart", "kind", "title", "source", "data", "input", "axes", "look"
        ]
    );
}
