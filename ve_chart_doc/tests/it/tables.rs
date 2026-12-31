//! Columns from tables, units and files.

use std::cell::RefCell;
use std::rc::Rc;

use ve_chart::{Edge, Form, Part, Place};
use ve_chart_doc::{Document, FileError, ReadCell, SourceColumn, SourceTable, Sources};

use crate::make;

/// One file, `loop.csv`.
struct Folder(&'static str);

impl Sources for Folder {
    fn text(&self, name: &str) -> Result<String, FileError> {
        match name {
            "loop.csv" => Ok(self.0.to_owned()),
            _ => Err(FileError(format!("no file {name}"))),
        }
    }
}

fn fact(made: &ve_chart_doc::Made, name: &str) -> f64 {
    let fact = made.read.facts.iter().find(|f| f.name == name);
    fact.unwrap_or_else(|| panic!("no {name}: {:?}", made.read))
        .value
        .unwrap()
}

#[test]
fn a_file_gives_every_column_by_its_name_and_unit() {
    // an integrator that passes 0 dB at 10 kHz with 90° left
    let text = "f / kHz;Gain (dB);Phase [°]\n1;20;-90\n10;0;-90\n100;-20;-90\n";
    let json = r#"{"chart": 1, "kind": "bode", "data": {"csv": "loop.csv"},
        "input": {"frequency": "f"}}"#;
    let made = Document::read(json).unwrap().make(&Folder(text)).unwrap();
    assert!((fact(&made, "crossover frequency") - 10e3).abs() < 1e-6);
    assert!((fact(&made, "phase margin") - 90.0).abs() < 1e-9);
    let assumed = made.assumed.join("\n");
    assert!(
        assumed.contains("gain: the column `Gain (dB)` of the data"),
        "{assumed}"
    );
    assert!(assumed.contains("critical: half turn"), "{assumed}");
}

#[test]
fn a_table_without_names_goes_by_its_order() {
    let json = r#"{"chart": 1, "kind": "bode", "data": {"rows": [[1000, 20, -90], [1e4, 0, -90], [1e5, -20, -90]]}}"#;
    let made = make(json).unwrap();
    assert!((fact(&made, "crossover frequency") - 10e3).abs() < 1e-6);
    assert!(
        made.assumed
            .iter()
            .any(|a| a.starts_with("phase: column 3 of the data"))
    );
}

#[test]
fn numbers_take_a_unit_and_a_column_a_factor() {
    let json = r#"{"chart": 1, "kind": "bathtub", "input": {
        "late": {"values": [1, -1, 2, -2], "unit": "ps", "times": 1000}, "bit": "0.1 ns"}}"#;
    // the edges are 1 ns and 2 ns late, tens of bits: whatever the kind says, it is not of the units
    if let Err(e) = make(json) {
        assert!(e.to_string().starts_with("input.late"), "{e}");
    }
    let json = r#"{"chart": 1, "kind": "lines", "data": {"columns": {"t (ms)": [0, 1, 2], "U (mV)": [5, null, 7]}},
        "input": {"x": "t"}}"#;
    let made = make(json).unwrap();
    assert_eq!(made.read.facts[0].name, "U");
    assert_eq!(
        made.read.facts[0].text,
        "lowest 5 mV at 0 s, highest 7 mV at 2 ms"
    );
}

#[test]
fn groups_of_a_table_and_what_was_read_as_data() {
    let json =
        r#"{"chart": 1, "kind": "groups", "data": {"text": "a (mV),b (mV)\n1,5\n2,6\n3,7\n,8"}}"#;
    let made = make(json).unwrap();
    let table = &made.read.tables[0];
    assert_eq!(table.rows.len(), 2);
    assert!(matches!(table.rows[0][3], ReadCell::Number(v) if (v - 2e-3).abs() < 1e-12));
    assert!(
        made.read.text().contains("mean 2 mV"),
        "{}",
        made.read.text()
    );
}

#[test]
fn axes_and_looks_are_changed() {
    let json = r#"{"chart": 1, "kind": "lines", "title": "Rise", "source": {"recording": "run 7", "window": "Hann"},
        "input": {"x": [1, 2, 3], "curves": [{"y": [1, 10, 100], "draw": "both"}]},
        "axes": [{"x": {"title": "Step"}, "y": {"scale": "log", "over": [1, 1000]}}],
        "look": {"theme": "dark", "width": "80 mm", "font": "9 pt", "face": "Libertinus Serif"}}"#;
    let made = make(json).unwrap();
    assert_eq!(made.caption, "Rise. run 7, Hann.");
    let svg = made.draw().unwrap().svg();
    for part in [
        "width=\"80mm\"",
        "Libertinus Serif",
        ">Step<",
        ">100<",
        "<title>Rise</title>",
    ] {
        assert!(svg.contains(part), "{part}");
    }
}

#[test]
fn the_line_across_stands_at_zero_when_told_and_a_long_name_is_whole() {
    let shaft = |line: &str| {
        let json = format!(
            r#"{{"chart": 1, "kind": "lines", "input": {{"x": [1, 2, 3], "curves": [{{"y": [-1, 0, 9]}}]}},
            "axes": [{{"y": {{"title": "Voltage between the two ends of the shunt at the input of the board, averaged over ten runs"{line}}}}}]}}"#
        );
        let drawing = make(&json).unwrap().draw().unwrap();
        let scene = &drawing.scene;
        assert!(scene.axes().iter().all(|a| !a.is_cut));
        assert!(!drawing.svg().contains('…'));
        let Place::Xy { y, .. } = &scene.panes()[0].place else {
            panic!("a plane at a right angle")
        };
        let zero = y.px(0.0).unwrap() as f32;
        let mut across = scene
            .shapes()
            .iter()
            .filter(|s| s.part == Part::Axis(Edge::Below))
            .filter_map(|s| match &s.form {
                Form::Line { points, .. } | Form::Segments { points, .. } => {
                    Some(scene.points(*points)[0][1])
                }
                _ => None,
            });
        across.any(|at| (at - zero).abs() < 1.0)
    };
    assert!(!shaft(""), "0 is near an end");
    assert!(shaft(r#", "line_at_zero": true"#));
    assert!(!shaft(r#", "line_at_zero": false"#));
}

/// An app with one table, `runs/iv`, which notes the columns that are read.
#[derive(Clone, Default)]
struct Kept(Rc<RefCell<Vec<usize>>>);

impl Sources for Kept {
    fn text(&self, name: &str) -> Result<String, FileError> {
        Err(FileError(format!("no file {name}")))
    }

    fn table(&self, name: &str) -> Result<Box<dyn SourceTable>, FileError> {
        match name {
            "runs/iv" => Ok(Box::new(self.clone())),
            _ => Err(FileError(format!("no table {name}"))),
        }
    }
}

impl SourceTable for Kept {
    fn columns(&self) -> Vec<SourceColumn> {
        let column = |name: &str, unit: &str| SourceColumn {
            name: name.to_owned(),
            unit: unit.to_owned(),
        };
        vec![
            column("sense (low)", "mA"),
            column("drop", "V"),
            column("damaged", ""),
        ]
    }

    fn row_count(&self) -> usize {
        4
    }

    fn values(&self, column: usize) -> Result<Vec<f64>, FileError> {
        self.0.borrow_mut().push(column);
        match column {
            0 => Ok(vec![1.0, 2.0, 3.0, f64::INFINITY]),
            1 => Ok(vec![0.5, 1.0, 1.6, 2.0]),
            _ => Err(FileError("the disk gives none".to_owned())),
        }
    }
}

#[test]
fn a_table_of_the_app_is_read_by_the_columns_that_the_chart_takes() {
    let kept = Kept::default();
    let json = |table: &str, y: &str| {
        format!(
            r#"{{"chart": 1, "kind": "fit", "data": {{"table": "{table}"}}, "input": {{"x": "sense (low)", "y": "{y}"}}}}"#
        )
    };
    let made = |json: String| Document::read(&json).unwrap().make(&kept);
    let fit = made(json("runs/iv", "drop")).unwrap();
    // `b` of a + b·x: 0.55 V a milliampere, and the endless value is a missing one
    assert!((fact(&fit, "b") - 550.0).abs() < 1e-6, "{:?}", fit.read);
    assert_eq!(*kept.0.borrow(), [0, 1]);

    let errors = [
        (json("runs/iv", "damaged"), "input.y: the disk gives none"),
        (
            json("runs/iv", "power"),
            "input.y: `power` is not known; there is `sense (low) (mA)`, `drop (V)`, `damaged`",
        ),
        (json("runs/no", "drop"), "data.table: no table runs/no"),
    ];
    for (json, want) in errors {
        assert_eq!(made(json).unwrap_err().to_string(), want);
    }
    let none = make(&json("runs/iv", "drop")).unwrap_err().to_string();
    assert_eq!(
        none,
        "data.table: no tables are kept here, so not `runs/iv`"
    );
}

/// Two runs of one shape, `runs/warm` and `runs/cold`; notes each time that one is opened.
#[derive(Default)]
struct Runs(RefCell<Vec<String>>);

/// The offsets of a run, in the unit it was kept in.
struct Run(&'static str, [f64; 3]);

impl Sources for Runs {
    fn text(&self, name: &str) -> Result<String, FileError> {
        Err(FileError(format!("no file {name}")))
    }

    fn table(&self, name: &str) -> Result<Box<dyn SourceTable>, FileError> {
        self.0.borrow_mut().push(name.to_owned());
        match name {
            "runs/warm" => Ok(Box::new(Run("mV", [1.0, 2.0, 3.0]))),
            "runs/cold" => Ok(Box::new(Run("V", [0.004, 0.005, 0.006]))),
            _ if name.starts_with("runs/more") => Ok(Box::new(Run("V", [0.0, 1.0, 2.0]))),
            _ => Err(FileError(format!("no table {name}"))),
        }
    }
}

impl SourceTable for Run {
    fn columns(&self) -> Vec<SourceColumn> {
        vec![SourceColumn {
            name: "offset".to_owned(),
            unit: self.0.to_owned(),
        }]
    }

    fn row_count(&self) -> usize {
        3
    }

    fn values(&self, _column: usize) -> Result<Vec<f64>, FileError> {
        Ok(self.1.to_vec())
    }
}

fn runs(groups: &str) -> String {
    format!(
        r#"{{"chart": 1, "kind": "groups", "data": {{"table": "runs/warm"}}, "input": {{"groups": [{groups}]}}}}"#
    )
}

#[test]
fn a_column_of_another_table_stands_beside_those_of_the_data() {
    let kept = Runs::default();
    let cold = r#"{"column": "offset", "table": "runs/cold"}"#;
    let json = runs(&format!(
        r#"{{"name": "warm", "values": "offset"}}, {{"name": "cold", "values": {cold}}}, {{"name": "again", "values": {cold}}}"#
    ));
    let made = Document::read(&json).unwrap().make(&kept).unwrap();
    // both in one unit, though one table has volts
    let rows = &made.read.tables[0].rows;
    let told = format!("{rows:?}");
    assert_eq!(rows.len(), 3, "{told}");
    assert!(told.contains("cold"), "{told}");
    let values = |row: usize| format!("{:?}", &rows[row][1..]);
    assert_eq!(values(1), values(2), "{told}");
    assert_ne!(values(0), values(1), "{told}");
    assert_eq!(
        *kept.0.borrow(),
        ["runs/warm", "runs/cold"],
        "each opened once"
    );

    let alone = json.replace(r#""data": {"table": "runs/warm"}, "#, "");
    let alone = alone.replace(r#"{"name": "warm", "values": "offset"}, "#, "");
    let made = Document::read(&alone).unwrap().make(&Runs::default());
    assert_eq!(
        made.unwrap().read.tables[0].rows.len(),
        2,
        "it needs no data"
    );
}

#[test]
fn a_column_of_no_table_or_of_two_places_is_refused() {
    let wrong = |values: &str| {
        let json = runs(&format!(r#"{{"name": "a", "values": {values}}}"#));
        let made = Document::read(&json).unwrap().make(&Runs::default());
        made.unwrap_err().to_string()
    };
    assert_eq!(
        wrong(r#"{"column": "offset", "table": "runs/gone"}"#),
        "input.groups[0].values: no table runs/gone"
    );
    assert_eq!(
        wrong(r#"{"column": "gain", "table": "runs/cold"}"#),
        "input.groups[0].values: `gain` is not known; there is `offset (V)`"
    );
    assert_eq!(
        wrong(r#"{"column": "offset", "table": "runs/cold", "csv": "a.csv"}"#),
        "input.groups[0].values: a column is of one place: `csv` or `table`, not both"
    );
    assert!(
        wrong(r#"{"values": [1, 2], "table": "runs/cold"}"#).contains("one of these belongs here")
    );
    let many = (0..=ve_chart_doc::limits::TABLES_MAX).map(|n| {
        format!(r#"{{"name": "{n}", "values": {{"column": "offset", "table": "runs/more{n}"}}}}"#)
    });
    let json = runs(&many.collect::<Vec<_>>().join(", "));
    let made = Document::read(&json).unwrap().make(&Runs::default());
    let error = made.unwrap_err().to_string();
    assert!(error.contains("tables"), "{error}");
}

/// The same points in volts and in millivolts, each with what stands beside them.
#[test]
fn what_stands_beside_values_is_in_their_unit_or_in_one_of_its_own() {
    let line = |y: &str, more: &str| {
        let json = format!(
            r#"{{"chart": 1, "kind": "fit", "input": {{"x": {{"unit": "s", "values": [1, 2, 3, 4, 5]}}, "y": {y}, {more}}}}}"#
        );
        let made = make(&json).unwrap_or_else(|e| panic!("{more}: {e}"));
        fact(&made, "chi-square")
    };
    let volts = r#"{"unit": "V", "values": [0.001, 0.0021, 0.0029, 0.0041, 0.005]}"#;
    let millivolts = r#"{"unit": "mV", "values": [1, 2.1, 2.9, 4.1, 5]}"#;
    let want = line(volts, r#""error": 0.0001"#);
    let same = [
        (volts, r#""error": "0.1 mV""#),
        (
            volts,
            r#""errors": {"values": [100, 100, 100, 100, 100], "unit": "µV"}"#,
        ),
        (millivolts, r#""error": 0.1"#),
        (millivolts, r#""error": "100 µV""#),
        (millivolts, r#""errors": [0.1, 0.1, 0.1, 0.1, 0.1]"#),
        (millivolts, r#""error": 0.1, "over": ["0 ms", "9000 ms"]"#),
    ];
    for (y, more) in same {
        let got = line(y, more);
        assert!((got / want - 1.0).abs() < 1e-9, "{more}: {got}, not {want}");
    }
    let json = format!(
        r#"{{"chart": 1, "kind": "fit", "input": {{"x": [1, 2, 3], "y": {volts}, "error": "1 A"}}}}"#
    );
    let error = make(&json.replace("[1, 2, 3]", "[1, 2, 3, 4, 5]")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "input.error: `A` cannot be turned into V"
    );
}

#[test]
fn groups_and_spectra_turn_the_units_of_their_columns() {
    let json = r#"{"chart": 1, "kind": "groups", "data": {"columns": {"a (V)": [1, 2, 3], "b (mV)": [1000, 2000, 3000]}}}"#;
    let of = |more: &str| make(&json.replace("}}}", &format!("}}}}{more}}}"))).unwrap();
    let named =
        r#", "input": {"groups": [{"name": "a", "values": "a"}, {"name": "b", "values": "b"}]}"#;
    for more in ["", named] {
        let made = of(more);
        let mean = |row: usize| match made.read.tables[0].rows[row][3] {
            ReadCell::Number(v) => v,
            _ => panic!("a mean"),
        };
        assert!((mean(0) - mean(1)).abs() < 1e-12, "{} {}", mean(0), mean(1));
    }

    let spectrum = |x: &str| {
        let json = format!(
            r#"{{"chart": 1, "kind": "spectrum", "input": {{"technique": "uv-vis", "curves": [{{"name": "dye", "x": {x},
            "y": [0, 0, 0, 0.2, 1, 0.2, 0, 0, 0]}}]}}}}"#
        );
        let made = make(&json).unwrap_or_else(|e| panic!("{x}: {e}"));
        match made.read.tables[0].rows[0][1] {
            ReadCell::Number(v) => v,
            _ => panic!("a place"),
        }
    };
    let nanometres = spectrum(r#"{"from": 400, "step": 10, "count": 9}"#);
    let micrometres = spectrum(r#"{"from": 0.4, "step": 0.01, "count": 9, "unit": "µm"}"#);
    let own = spectrum(r#"{"from": "0.4 µm", "step": "10 nm", "count": 9}"#);
    assert!((nanometres - micrometres).abs() < 1e-6, "{micrometres}");
    assert!((nanometres - own).abs() < 1e-6, "{own}");
}
