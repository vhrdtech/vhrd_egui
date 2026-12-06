//! The command palette in the shell (CHR-22): Ctrl K and a click on the top bar's field open it over the shell's
//! and the app's actions and the app's own group; typing filters, Enter runs, Escape closes and the field gets
//! the focus back.

use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::topbar::FIELD_LABEL;

use crate::review::{BROADCASTS_GROUP, FOLLOW, PLAY};
use crate::{App, click, harness};

fn ctrl_k(h: &mut Harness<'_, App>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    h.run();
}

fn type_text(h: &mut Harness<'_, App>, text: &str) {
    h.event(Event::Text(text.to_owned()));
    h.run();
}

fn press(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    h.run();
}

fn is_open(h: &Harness<'_, App>) -> bool {
    h.state().review().shell.palette_open()
}

/// Whether a node labelled `label` has the keyboard focus. The palette's input carries the field's label, so
/// with the palette closed this is the field.
fn focused(h: &Harness<'_, App>, label: &str) -> bool {
    h.query_all_by_label(label)
        .any(|n| n.accesskit_node().is_focused())
}

/// The task's check: Ctrl K opens, typing filters, Enter runs the app's action, which comes back in `fired`.
#[test]
fn ctrl_k_opens_typing_filters_and_enter_runs_an_action() {
    let mut h = harness();
    assert!(!is_open(&h));
    ctrl_k(&mut h);
    assert!(is_open(&h), "Ctrl K opens the palette");
    assert!(focused(&h, FIELD_LABEL), "the input takes the keys");
    for listed in ["Center on screen", "Follow playhead"] {
        assert!(
            h.query_by_label(listed).is_some(),
            "{listed} is listed before typing"
        );
    }
    assert_eq!(
        h.query_all_by_label("stream-01dec2026").count(),
        2,
        "the app's group is listed beside the left panel's row"
    );

    type_text(&mut h, "follow");
    assert!(h.query_by_label("Follow playhead").is_some());
    assert!(
        h.query_by_label("Center on screen").is_none(),
        "typing filters the rest out"
    );
    assert!(h.state().review().follow);
    press(&mut h, Key::Enter);
    let review = h.state().review();
    assert!(!review.follow, "Enter runs Follow playhead");
    assert_eq!(review.log.last().map(String::as_str), Some(FOLLOW));
    assert!(!is_open(&h), "it closes after the run");
    assert!(focused(&h, FIELD_LABEL), "the field has the focus back");
}

/// A click on the field opens it; an entry of the app's group comes back as `palette_picked`.
#[test]
fn the_field_opens_it_and_an_app_entry_comes_back() {
    let mut h = harness();
    click(&mut h, FIELD_LABEL);
    assert!(is_open(&h), "a click on the field opens the palette");
    type_text(&mut h, "@ stream");
    assert!(h.query_by_label("Follow playhead").is_none(), "@ narrows");
    press(&mut h, Key::Enter);
    let review = h.state().review();
    assert_eq!(review.open, Some(1), "the broadcast picked is open");
    assert_eq!(
        review.log.last().map(String::as_str),
        Some(format!("palette {BROADCASTS_GROUP} stream-01dec2026").as_str())
    );
    assert!(!is_open(&h));
}

/// A disabled action stays listed; Enter on it is refused and the palette stays open.
#[test]
fn a_disabled_action_is_refused() {
    let mut h = harness();
    ctrl_k(&mut h);
    type_text(&mut h, "> play");
    press(&mut h, Key::Enter);
    assert!(is_open(&h), "a refused run keeps the palette open");
    assert!(
        h.query_by_label("Cannot run: Nothing to play: open a broadcast first")
            .is_some(),
        "the footer says why"
    );
    assert!(!h.state().review().log.iter().any(|l| l == PLAY));
}

/// Escape closes it and gives the field the focus; Ctrl K toggles it.
#[test]
fn escape_closes_with_the_focus_back_and_ctrl_k_toggles() {
    let mut h = harness();
    ctrl_k(&mut h);
    type_text(&mut h, "zzz");
    press(&mut h, Key::Escape);
    assert!(!is_open(&h), "Escape closes it");
    assert!(focused(&h, FIELD_LABEL), "the field has the focus back");
    assert!(h.query_by_label("Follow playhead").is_none());

    ctrl_k(&mut h);
    assert!(is_open(&h));
    ctrl_k(&mut h);
    assert!(!is_open(&h), "Ctrl K closes it again");
}
