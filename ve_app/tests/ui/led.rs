//! The LED on a tile's tab (WID-14): under the pointer it says what it means, with a cursor of its own; the rest of the
//! tab still says how to drag it.

use egui::CursorIcon;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::prelude::Owner;
use ve_widget::ve_frame::Status;

use crate::hover;
use crate::views::{Board, Host, harness_with, options};

/// What Alpha's LED warns about.
const WHY: &str = "no GPU: labels only";
/// The start of a tab's own tooltip.
const DRAG: &str = "Drag to move it";

/// Alpha with a warning LED, Beta with none; each of an owner of its own when `owned`.
fn harness(owned: bool) -> Harness<'static, Host> {
    let mut board = Board::default();
    board.leds.insert("alpha", (Status::Warn, WHY.to_owned()));
    if owned {
        board.owners.insert("alpha", Owner::new("p", "p"));
        board.owners.insert("beta", Owner::new("q", "q"));
    }
    let mut h = harness_with(options(), board, None);
    h.run();
    h
}

/// Points at Alpha's LED.
fn hover_led(h: &mut Harness<'_, Host>) {
    let led = h.get_by_label(&format!("status: {WHY}")).rect().center();
    h.hover_at(led);
    h.run();
}

fn cursor(h: &Harness<'_, Host>) -> CursorIcon {
    h.output().platform_output.cursor_icon
}

#[test]
fn a_tab_led_says_what_it_means_under_the_pointer() {
    for owned in [false, true] {
        let mut h = harness(owned);
        hover_led(&mut h);
        assert!(
            h.query_by_label(WHY).is_some(),
            "its text shows, owned: {owned}"
        );
        assert!(
            h.query_by_label_contains(DRAG).is_none(),
            "the tab's tooltip does not, owned: {owned}"
        );
        assert_eq!(
            cursor(&h),
            CursorIcon::Help,
            "not the tab's grab, owned: {owned}"
        );
    }
}

#[test]
fn the_tab_beside_its_led_still_drags() {
    let mut h = harness(false);
    hover(&mut h, "Alpha");
    h.get_by_label_contains(DRAG);
    assert!(h.query_by_label(WHY).is_none());
    assert_eq!(cursor(&h), CursorIcon::Grab);
}

/// From the title, whose tooltip shows, onto the LED: the tab's tooltip gives way to the LED's with no further move.
#[test]
fn the_led_takes_over_from_the_tab_s_tooltip() {
    let mut h = harness(false);
    hover(&mut h, "Alpha");
    h.get_by_label_contains(DRAG);
    hover_led(&mut h);
    assert!(h.query_by_label(WHY).is_some(), "the LED's text shows");
    assert!(h.query_by_label_contains(DRAG).is_none());
}

#[test]
fn a_tab_s_close_button_shows_its_tooltip_alone() {
    let mut h = harness(false);
    let tab = h.get_by_label("Alpha").rect();
    let close = h
        .query_all_by_label("Close")
        .map(|n| n.rect().center())
        .find(|p| tab.contains(*p))
        .expect("the tab's close button");
    h.hover_at(close);
    h.run();
    assert!(h.query_by_label_contains(DRAG).is_none());
    assert_eq!(cursor(&h), CursorIcon::PointingHand);
}
