//! The arrangement (`Shell::arrangement`, `Shell::arrange`): the widgets and tiles of one shell taken into
//! another in place, whatever their scopes, the chrome and its messages kept; one of another layout version or
//! shape refused, changing nothing.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::ArrangementError;
use ve_dash::Message;
use ve_theme::Tone;

use crate::views::{Board, Host, harness_with, lowest_menu, options};

fn shell<'h>(h: &'h mut Harness<'_, Host>) -> &'h mut ve_app::Shell {
    h.state_mut().shell.as_mut().expect("built")
}

#[test]
fn an_arrangement_round_trips_into_another_shell() {
    let mut from = harness_with(options(), Board::default(), None);
    lowest_menu(&mut from, "Close");
    let arrangement = shell(&mut from).arrangement().expect("serializes");

    let mut to = harness_with(options().scope("doc"), Board::default(), None);
    assert!(to.state().shell().is_view_open("gamma"), "a fresh layout");
    shell(&mut to)
        .messages()
        .push(Message::new(Tone::Good, "kept message"));
    shell(&mut to).arrange(arrangement.clone()).expect("taken");
    to.run();
    let s = to.state().shell();
    assert!(s.is_view_open("alpha") && s.is_view_open("beta"));
    assert!(!s.is_view_open("gamma"), "closed as in the source");
    to.get_by_label("Alpha body");
    assert_eq!(
        to.state().shell().messages().len(),
        1,
        "the chrome's messages stay"
    );

    let mut back = harness_with(options(), Board::default(), None);
    let again = shell(&mut to).arrangement().expect("serializes");
    shell(&mut back).arrange(again).expect("taken");
    back.run();
    assert_eq!(
        shell(&mut back).arrangement().expect("serializes"),
        arrangement,
        "the same arrangement after a round through a scoped shell"
    );
}

#[test]
fn a_foreign_arrangement_changes_nothing() {
    let mut other = harness_with(options().layout_version(7), Board::default(), None);
    lowest_menu(&mut other, "Close");
    let newer = shell(&mut other).arrangement().expect("serializes");

    let mut h = harness_with(options(), Board::default(), None);
    let err = shell(&mut h)
        .arrange(newer)
        .expect_err("another layout version");
    assert!(matches!(err, ArrangementError::Version { .. }), "{err}");
    let err = shell(&mut h)
        .arrange(serde_json::json!({ "desks": 3 }))
        .expect_err("not an arrangement");
    assert!(matches!(err, ArrangementError::Json(_)), "{err}");
    h.run();
    assert!(h.state().shell().is_view_open("gamma"), "unchanged");
}
