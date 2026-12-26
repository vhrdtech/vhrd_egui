//! The property of the `chart_doc` target, also replayed over its seeds by ve_chart_doc's tests.

use ve_chart_doc::limits::{READ_ROWS_MAX, SIDE_MM};
use ve_chart_doc::{Document, NoFiles};

/// `data` is refused, or makes a chart whose picture, answer and document are whole.
pub fn chart_doc(data: &[u8]) {
    let Ok(json) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(document) = Document::read(json) else {
        return;
    };
    let written = serde_json::to_string(&document).expect("it is written");
    let again = Document::read(&written).expect("it is read back");
    assert_eq!(again, document, "another document");
    let Ok(made) = document.make(&NoFiles) else {
        return;
    };
    let answer = serde_json::to_string(&made.read).expect("an answer");
    assert!(!answer.is_empty(), "no answer");
    let _ = made.read.text();
    for table in &made.read.tables {
        assert!(table.rows.len() <= READ_ROWS_MAX, "rows");
        let is_whole = |row: &Vec<_>| row.len() == table.columns.len();
        assert!(table.rows.iter().all(is_whole), "a cell for each column");
    }
    let is_side = |s: &f32| (SIDE_MM[0]..=SIDE_MM[1]).contains(s);
    assert!(made.look.size_mm.iter().all(is_side), "a side");
    if let Ok(drawing) = made.draw() {
        let svg = drawing.svg();
        assert!(
            !svg.contains("NaN") && !svg.contains("inf"),
            "a place that is none"
        );
        assert!(svg.trim_end().ends_with("</svg>"), "cut");
    }
}
