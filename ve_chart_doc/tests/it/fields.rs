//! The inputs of a kind one by one, as a form shows them.

use serde_json::json;
use ve_chart_doc::{Field, FieldUnit, Kind, Takes, kinds};

fn field(kind: &str, name: &str) -> Field {
    let kind = Kind::named(kind).expect("a kind");
    kind.fields().find(|f| f.name() == name).expect("its field")
}

#[test]
fn a_field_says_what_a_form_needs() {
    let potential = field("voltammogram", "potential");
    assert!(potential.is_required() && matches!(potential.takes(), Takes::Column));
    assert_eq!(potential.unit(), FieldUnit::Of("V"));
    assert!(potential.takes_unit("mV") && potential.takes_unit(""));
    assert!(!potential.takes_unit("A"));

    let cycle = field("voltammogram", "cycle");
    assert!(!cycle.is_required() && matches!(cycle.takes(), Takes::Whole));
    assert_eq!(cycle.default(), Some(json!(0)));

    let model = field("fit", "model");
    let Takes::Choice(choices) = model.takes() else {
        panic!("{:?}", model.takes())
    };
    assert_eq!(model.default(), Some(json!("line")));
    assert!(choices.iter().any(|c| c.name == "line"));
    assert!(field("fit", "x").takes_unit("furlong"), "it brings its own");

    assert!(field("impedance", "circuit").left_out().is_some());
    assert!(field("diffraction", "counts").takes_unit("counts"));
    assert!(!field("diffraction", "counts").takes_unit("V"));
}

#[test]
fn lists_of_objects_have_fields_of_their_own() {
    let Takes::List(entry) = field("spectrum", "curves").takes() else {
        panic!("a list")
    };
    let Takes::Fields(fields) = *entry else {
        panic!("of objects")
    };
    let names: Vec<_> = fields.iter().map(Field::name).collect();
    assert_eq!(names, ["name", "x", "y"]);
}

#[test]
fn every_kind_has_fields_with_a_text() {
    for kind in kinds() {
        assert!(kind.fields().len() > 0, "{kind:?}");
        for field in kind.fields() {
            assert!(!field.text().is_empty(), "{kind:?} {field:?}");
        }
    }
}
