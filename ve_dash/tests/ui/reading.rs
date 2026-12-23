//! A number that changes in place: nothing in it and nothing beside it moves (DASH-28).

use std::cell::Cell;
use std::rc::Rc;

use egui::accesskit::Role;
use egui::{Shape, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use exact_units::Unit as _;
use exact_units::format::{Decimals, Field};
use exact_units::units::{Ampere, Second};
use ve_dash::{ActionChip, Reading, Readout, StatTile, Theme, reset_steady};

const CURRENT: Field = Field::live(Decimals::significant(4));
const TIME: Field = Field::live(Decimals::DownTo { step: -6, most: 3 });

/// Where the painted texts are that `has` picks: their left and right edges.
fn edges(h: &Harness, has: impl Fn(&str) -> bool) -> (f32, f32) {
    let mut found = h.output().shapes.iter().filter_map(|s| match &s.shape {
        Shape::Text(t) if has(t.galley.text()) => {
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            Some((rect.left(), rect.right()))
        }
        _ => None,
    });
    let first = found.next().expect("the text is painted");
    assert!(found.next().is_none(), "one text only");
    first
}

fn is_number(text: &str) -> bool {
    text == "–" || text.ends_with(|c: char| c.is_ascii_digit())
}

/// Shows `values` one after the other with `draw`; for each the right end of the digits, the left end of the unit and
/// of what stands beside.
fn places(values: &[Option<f64>], draw: fn(&mut Ui, Option<f64>)) -> Vec<[f32; 3]> {
    let value = Rc::new(Cell::new(None));
    let seen = value.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(400.0, 60.0))
        .build_ui(move |ui| {
            ve_theme::install_fonts(ui.ctx());
            ui.horizontal(|ui| {
                draw(ui, seen.get());
                ui.label("|");
            });
        });
    let mut out = Vec::new();
    for x in values {
        value.set(*x);
        h.run();
        out.push([
            edges(&h, is_number).1,
            edges(&h, |t| matches!(t, "A" | "ms" | "µs" | "s")).0,
            edges(&h, |t| t == "|").0,
        ]);
    }
    out
}

/// All are where the first is, to a hundredth of a point.
#[track_caller]
fn assert_still(places: &[[f32; 3]]) {
    let moved = |p: &[f32; 3]| p.iter().zip(&places[0]).any(|(a, b)| (a - b).abs() > 0.01);
    assert!(!places.iter().any(moved), "{places:?}");
}

/// Through zero, to the end of the range and to no value.
const CROSSING: [Option<f64>; 6] = [
    Some(0.012),
    Some(-0.000_2),
    Some(-0.012),
    None,
    Some(-1.284),
    Some(f64::NAN),
];

fn current(x: Option<f64>) -> Reading {
    Reading::new(CURRENT, x, Ampere::EXPR).range(-2.0, 2.0)
}

#[test]
fn nothing_moves_while_a_readout_changes() {
    assert_still(&places(&CROSSING, |ui, x| {
        ui.add(Readout::new("current", current(x)));
    }));
}

#[test]
fn nothing_moves_while_a_tile_changes() {
    assert_still(&places(&CROSSING, |ui, x| {
        ui.add(StatTile::reading("current", current(x)).min_width(0.0));
    }));
}

#[test]
fn nothing_moves_while_a_chip_changes() {
    assert_still(&places(&CROSSING, |ui, x| {
        ActionChip::reading("current", current(x), &Theme::dark()).show(ui);
    }));
}

#[test]
fn a_time_from_us_to_ms_moves_nothing_once_it_was_that_long() {
    let times = [1.1e-3, 0.998e-3, 1.312e-3, 0.7e-3, 1.0].map(Some);
    assert_still(&places(&times, |ui, x| {
        ui.add(Readout::new("held", Reading::new(TIME, x, Second::EXPR)));
    }));
}

#[test]
fn reset_steady_forgets_a_width() {
    let value = Rc::new(Cell::new(123_456.0));
    let seen = value.clone();
    let mut h = Harness::new_ui(move |ui| {
        let plain = Reading::plain(Field::live(Decimals::Places(0)), Some(seen.get()), "");
        ui.add(Readout::new("count", plain));
    });
    h.run();
    let width = |h: &Harness| h.get_by_label("count").rect().width();
    let wide = width(&h);
    value.set(1.0);
    h.run();
    assert_eq!(width(&h), wide);
    reset_steady(&h.ctx);
    h.run();
    assert!(width(&h) < wide);
}

#[test]
fn a_screen_reader_gets_the_name_and_the_value() {
    let mut h = Harness::new_ui(|ui| {
        ui.add(Readout::new("readout", current(Some(-0.012))));
        ui.add(StatTile::reading("tile", current(None)));
        ActionChip::reading("chip", current(Some(1.5)), &Theme::dark()).show(ui);
        ui.add(StatTile::new("nodes", "3/4").unit("PCs"));
    });
    h.run();
    for (name, role, value) in [
        ("readout", Role::Meter, "−0.012 A"),
        ("tile", Role::Meter, "– A"),
        ("chip", Role::Button, "1.500 A"),
        ("nodes", Role::Meter, "3/4 PCs"),
    ] {
        let node = h.get_by_label(name);
        assert_eq!(node.value().as_deref(), Some(value), "{name}");
        assert_eq!(node.accesskit_node().role(), role, "{name}");
    }
}
