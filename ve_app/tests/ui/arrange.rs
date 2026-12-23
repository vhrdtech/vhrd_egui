//! The arrangement (`Shell::arrangement`, `Shell::arrange`): the widgets and tiles of one shell taken into
//! another in place, whatever their scopes, the chrome and its messages kept; one of another layout version or
//! shape refused, changing nothing. One owner's part of it (`Shell::arrangement_of`, `Shell::arrange_beside`,
//! `Shell::retain`, CHR-66): cut out, closed and added beside the open widgets, which stay as they are.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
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

/// The edit count the Note shows: transient state, back to 0 in a Note made again.
fn note_edits(h: &egui_kittest::Harness<'_, ve_app::Shell>) -> String {
    h.get_by_label_contains("edits since start")
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

/// One project's part of the shell (CHR-66): the Level of another shell added beside the open Note, which stays
/// the same widget with its unsaved state.
#[test]
fn an_open_widget_keeps_its_unsaved_state_beside_an_arrangement() {
    let other = crate::harness(crate::options());
    let level = other
        .state()
        .arrangement_of("", |w, _| w.base_title() == "Level")
        .expect("serializes");

    let mut h = crate::harness(crate::options());
    crate::type_note(&mut h, "hi");
    let edits = note_edits(&h);
    assert_ne!(edits, "0 edits since start", "edited");
    h.state_mut().arrange_beside("", level).expect("taken");
    h.run();
    let titles: Vec<&str> = h.state().widgets().map(|w| w.base_title()).collect();
    assert_eq!(titles, ["Note", "Level", "Level"], "the Level added");
    assert!(
        h.query_by_label_contains("edits since start").is_none(),
        "the added tab is the active one"
    );

    h.get_by_label("Note").click(); // the Note's tab
    h.run();
    assert_eq!(note_edits(&h), edits, "the same Note");
    let field = h.get_by_role(egui::accesskit::Role::TextInput);
    assert_eq!(
        field.accesskit_node().value().as_deref(),
        Some("hi"),
        "its text"
    );
}

/// Views keyed by owner: Alpha and Gamma are p's, Beta is q's.
fn owner(key: &str) -> &'static str {
    match key {
        "beta" => "q",
        _ => "p",
    }
}

/// Keeps the widgets of `who`.
fn of(who: &'static str) -> impl Fn(&dyn ve_widget::Widget, &[&dyn ve_widget::Widget]) -> bool {
    move |w, _| w.app_view().is_some_and(|k| owner(k) == who)
}

/// p's part of a split shared with q, closed and arranged beside q's again, comes back as a tab of its own with its
/// split as it was; q's part stays where it was, in the tab before.
#[test]
fn a_mixed_split_cut_to_one_owner_comes_back_as_a_tab_of_its_own() {
    let mut h = harness_with(options(), Board::default(), None);
    let p = shell(&mut h)
        .arrangement_of("", of("p"))
        .expect("serializes");
    shell(&mut h).retain(of("q"));
    h.run();
    let s = h.state().shell();
    assert!(s.is_view_open("beta") && !s.is_view_open("alpha") && !s.is_view_open("gamma"));
    h.get_by_label("Beta body");

    shell(&mut h).arrange_beside("", p).expect("taken");
    h.run();
    assert!(h.query_by_label("Beta body").is_none(), "q's tab behind");
    let (alpha, gamma) = (
        h.get_by_label("Alpha body").rect().center(),
        h.get_by_label("Gamma count 0").rect().center(),
    );
    assert!(gamma.y > alpha.y, "Gamma under Alpha, as in the split");
    let views: Vec<&str> = h
        .state()
        .shell()
        .widgets()
        .filter_map(|w| w.app_view())
        .collect();
    assert_eq!(views, ["beta", "alpha", "gamma"]);
}

/// Two arrangements made with the same slot and OS window numbers, added beside a shell that uses them too: every
/// widget gets numbers of its own, and a refused arrangement adds nothing.
#[test]
fn two_arrangements_with_the_same_numbers_do_not_collide() {
    let in_window = || {
        let mut h = crate::harness(crate::options());
        crate::pick(&mut h, &["Send to OS window ⏵", "New window"]);
        h
    };
    let a = in_window()
        .state()
        .arrangement_of("", |_, _| true)
        .expect("serializes");
    let b = in_window()
        .state()
        .arrangement_of("", |_, _| true)
        .expect("serializes");
    assert_eq!(a, b, "the same numbers");

    let mut h = in_window();
    h.state_mut().arrange_beside("", a).expect("taken");
    h.state_mut().arrange_beside("", b).expect("taken");
    h.run();
    assert_eq!(
        crate::placements(&h),
        [
            (1, false),
            (0, false),
            (2, false),
            (0, false),
            (3, false),
            (0, false)
        ],
        "each Note in an OS window of its own"
    );
    let all = h.state().arrangement().expect("serializes");
    let slots: std::collections::BTreeSet<u64> = all["desks"][""][""]["widgets"]["slots"]
        .as_array()
        .expect("slots")
        .iter()
        .filter_map(|s| s["id"].as_u64())
        .collect();
    assert_eq!(slots.len(), 6, "six slots of their own");
    assert_eq!(
        h.query_all_by_label_contains("edits since start").count(),
        3,
        "every Note drawn in its window"
    );

    let err = h
        .state_mut()
        .arrange_beside("", serde_json::json!({ "desks": 3 }))
        .expect_err("not an arrangement");
    assert!(matches!(err, ArrangementError::Json(_)), "{err}");
    assert_eq!(h.state().widgets().count(), 6, "nothing added");
}
