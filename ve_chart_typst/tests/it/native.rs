//! What the plugin's functions answer, called as Rust.

use serde_json::Value;
use ve_chart_doc::kinds;
use ve_chart_typst::{answer, draw, letters, schema};

fn picture(document: &str, letters: &str) -> Value {
    serde_json::from_slice(&draw(document, letters, "{}").unwrap()).unwrap()
}

#[test]
fn every_letter_of_a_chart_is_asked_for() {
    for kind in kinds() {
        let asked = letters(kind.example);
        let picture = picture(kind.example, "{}");
        for label in picture["texts"].as_array().unwrap() {
            let text = label["text"].as_str().unwrap();
            let missing = text.chars().find(|c| !asked.contains(*c));
            assert_eq!(missing, None, "{}: {text}", kind.name);
        }
    }
}

#[test]
fn texts_stand_beside_the_picture_within_it() {
    for kind in kinds() {
        let picture = picture(kind.example, "{}");
        assert!(!picture["svg"].as_str().unwrap().contains("<text"));
        let points = |side: &str| picture[side].as_f64().unwrap() * 72.0 / 25.4;
        let [width, height] = [points("width_mm"), points("height_mm")];
        for label in picture["texts"].as_array().unwrap() {
            let [x, y] = ["x", "y"].map(|k| label[k].as_f64().unwrap());
            let is_in = (0.0..=width).contains(&x) && (0.0..=height).contains(&y);
            assert!(is_in, "{}: {label}", kind.name);
        }
    }
}

#[test]
fn a_wide_font_moves_what_stands_beside_its_texts() {
    let example = kinds()[0].example;
    let asked = letters(example);
    let wide = asked.chars().map(|c| (c.to_string(), Value::from(1.2)));
    let wide = Value::Object(wide.collect()).to_string();
    assert_ne!(
        picture(example, "{}")["svg"],
        picture(example, &wide)["svg"]
    );
}

#[test]
fn files_come_from_the_page() {
    let document = r#"{"chart": 1, "kind": "lines", "data": {"csv": "a.csv"},
        "input": {"x": "t", "curves": [{"name": "v", "y": "v"}]}}"#;
    let error = answer(document, "{}").unwrap_err().to_string();
    assert!(
        error.contains(r#"files: ("a.csv": read("a.csv"))"#),
        "{error}"
    );
    let read = answer(document, r#"{"a.csv": "t,v\n0,1\n1,3\n"}"#).unwrap();
    let read: Value = serde_json::from_slice(&read).unwrap();
    assert_eq!(read["kind"], "lines");
    assert!(
        read["text"].as_str().unwrap().contains("highest 3"),
        "{read}"
    );
}

#[test]
fn errors_name_the_field_or_the_argument() {
    let error = |e: Result<Vec<u8>, ve_chart_typst::PageError>| e.unwrap_err().to_string();
    let pie = error(answer(r#"{"chart": 1, "kind": "pie"}"#, "{}"));
    assert!(pie.starts_with("kind: "), "{pie}");
    let example = kinds()[0].example;
    assert!(error(answer(example, "[]")).starts_with("files: "));
    assert!(error(draw(example, "[]", "{}")).starts_with("the widths of the letters: "));
}

#[test]
fn the_schema_lists_every_kind() {
    let schema: Value = serde_json::from_slice(&schema().unwrap()).unwrap();
    assert_eq!(schema["kinds"].as_array().unwrap().len(), kinds().len());
}
