//! What is wrong with a document is said with the field and the reason, and any bytes are safe.
#![expect(
    clippy::disallowed_methods,
    reason = "a test on the desk reads and writes its seeds; it never runs in a browser"
)]

use std::path::PathBuf;

use ve_chart_doc::kinds;

use crate::make;

#[path = "../../../fuzz/props/chart_doc.rs"]
mod props;

/// The error of a document of `kind` with `more` fields.
fn error(kind: &str, more: &str) -> String {
    let json = format!(r#"{{"chart": 1, "kind": "{kind}", {more}}}"#);
    make(&json).map(|_| ()).unwrap_err().to_string()
}

#[test]
fn an_error_names_the_field_and_the_reason() {
    let cases = [
        ("bode", r#""input": {}"#, "input.frequency: missing"),
        (
            "bodo",
            r#""input": {}"#,
            "kind: `bodo` is not known; there is lines, bode",
        ),
        (
            "bode",
            r#""inputs": {}"#,
            "`inputs` is not known; there is chart, kind, title",
        ),
        (
            "bode",
            r#""input": {"frequency": [1, 2], "gain": [1, 0], "phase": [0, 1], "phas": 1}"#,
            "input: `phas` is not known; there is frequency, gain, phase",
        ),
        (
            "bode",
            r#""input": {"frequency": [1, 2], "gain": [1, "x"], "phase": [0, 1]}"#,
            "input.gain[1]: a number belongs here, not a text",
        ),
        (
            "bode",
            r#""input": {"frequency": [1, 2, 3], "gain": [1, 0], "phase": [0, 1, 2]}"#,
            "input.gain: 2 values where 3 belong",
        ),
        (
            "bode",
            r#""input": {"frequency": [1, 3, 2], "gain": [1, 0, 0], "phase": [0, 1, 2]}"#,
            "input.frequency[2]: ",
        ),
        (
            "bode",
            r#""input": {"frequency": {"values": [1, 2], "unit": "V"}, "gain": [1, 0], "phase": [0, 1]}"#,
            "input.frequency: `V` cannot be turned into Hz",
        ),
        (
            "bode",
            r#""data": {"text": "f,g\n1,2"}, "input": {"frequency": "h"}"#,
            "input.frequency: `h` is not known; there is `f`, `g`",
        ),
        (
            "bode",
            r#""data": {"text": "frequency,gain,phase\n1,2,3\n2,x,3"}"#,
            "input.gain: `x` in line 3 is no number",
        ),
        (
            "bode",
            r#""data": {"csv": "loop.csv"}"#,
            "data.csv: no files can be read here, so not `loop.csv`",
        ),
        (
            "lines",
            r#""input": {"x": [1, 2], "curves": [{"y": [1]}]}"#,
            "input.curves[0].y: 1 values where 2 belong",
        ),
        (
            "fit",
            r#""input": {"x": [1, 2, 3], "y": [1, 2, 3], "error": 1, "counts": true}"#,
            "input.errors: only one of these belongs here",
        ),
        (
            "fit",
            r#""input": {"x": [1, 2, 3], "y": [1, 2, 3], "model": "cubic"}"#,
            "input.model: `cubic` is not known; there is line, polynomial",
        ),
        (
            "lines",
            r#""input": {"x": [1, 2], "curves": [{"y": [1, 2]}]}, "look": {"width": "2 m"}"#,
            "look.width: a side from 20 mm to 1000 mm belongs here",
        ),
        (
            "lines",
            r#""input": {"x": [1, 2], "curves": [{"y": [1, 2]}]}, "axes": [{"right": {"title": "a"}}]"#,
            "axes[0].right: this pane has no such axis",
        ),
    ];
    for (kind, more, want) in cases {
        let got = error(kind, more);
        assert!(got.starts_with(want), "{got}\nis not\n{want}");
    }
}

#[test]
fn a_document_of_another_version_or_none_is_refused() {
    let of = |json: &str| make(json).map(|_| ()).unwrap_err().to_string();
    assert_eq!(
        of(r#"{"chart": 2, "kind": "x", "new": 1}"#),
        "chart: version 2 is not read here, only version 1"
    );
    assert_eq!(of(r#"{"kind": "bode"}"#), "chart: missing");
    assert_eq!(of("[]"), "an object belongs here, not a list");
    assert!(of("{").starts_with("no JSON: "));
}

#[test]
fn a_kind_says_which_row_it_cannot_take() {
    let of = |kind, more| error(kind, more);
    let got = of("edge_timing", r#""input": {"edges": [1, 2, 3, 2.5, 4]}"#);
    assert!(got.starts_with("input.edges[3]: "), "{got}");
    let got = of(
        "chromatogram",
        r#""input": {"time": [1, 3, 2], "signal": [1, 2, 3]}"#,
    );
    assert!(got.starts_with("input.time"), "{got}");
    let got = of(
        "smith",
        r#""input": {"traces": [{"name": "a", "frequency": [1, 2], "real": [1, 2]}]}"#,
    );
    assert!(
        got.starts_with("input.traces[0]: one pair belongs here"),
        "{got}"
    );
    let got = of(
        "mass_spectrum",
        r#""input": {"mz": [10, 11], "intensity": [1, 2], "formula": "Xx2"}"#,
    );
    assert!(got.starts_with("input.formula: "), "{got}");
}

/// `fuzz/seeds/chart_doc`, made here: every example, then ways to be refused.
fn seeds() -> Vec<(String, String)> {
    let examples = kinds()
        .iter()
        .map(|k| (k.name.to_owned(), k.example.to_owned()));
    let bad = [
        ("bad_deep", "[".repeat(500)),
        ("bad_twice", r#"{"chart":1,"chart":1}"#.to_owned()),
        ("bad_huge", r#"{"chart":1,"kind":"lines","input":{"x":{"from":0,"step":1e308,"count":3000},"curves":[{"y":{"from":-1e308,"step":1e305,"count":3000}}]}}"#.to_owned()),
        ("bad_empty", r#"{"chart":1,"kind":"lines","input":{"x":[],"curves":[{"y":[]}]}}"#.to_owned()),
        ("bad_quote", r#"{"chart":1,"kind":"groups","data":{"text":"a,\"b\n1,2"},"look":{"width":"-1 mm","font":"1e9 pt"}}"#.to_owned()),
        ("table", r#"{"chart":1,"kind":"lines","data":{"text":"t (ms);a (mV);b (V)\n0;1;2\n1;;3\n2;4;5"},"input":{"x":"t"},"axes":[{"x":{"over":[0,0.001]},"y":{"title":"U","scale":"linear","line_at_zero":true}}],"look":{"colour":false,"width":"60 mm"}}"#.to_owned()),
    ];
    examples
        .chain(bad.map(|(name, text)| (name.to_owned(), text)))
        .collect()
}

#[test]
fn every_seed_keeps_the_property() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fuzz/seeds/chart_doc");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in seeds() {
            std::fs::write(folder.join(name), text).unwrap();
        }
    }
    let mut count = 0;
    for entry in std::fs::read_dir(&folder).unwrap() {
        props::chart_doc(&std::fs::read(entry.unwrap().path()).unwrap());
        count += 1;
    }
    assert!(count >= seeds().len(), "{count} seeds");
}
