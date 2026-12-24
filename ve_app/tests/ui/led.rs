//! The LED and the icon on a tile's tab (WID-14, FRM-29): under the pointer the LED says what it means, with a cursor of
//! its own; the rest of the tab says that too, then how to drag it. A narrow tab cuts its title and keeps both.

use std::sync::{Arc, Mutex};

use egui::{CursorIcon, Rect, Stroke, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::prelude::Owner;
use ve_theme::Tokens;
use ve_widget::ve_frame::{Status, TitleIcon};

use crate::hover;
use crate::views::{Board, Host, harness_with, lowest_menu, options};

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
    let drag = h.get_by_label_contains(DRAG).rect();
    let says = h.get_by_label(WHY).rect();
    assert!(says.bottom() <= drag.top(), "the drag line is the last one");
    assert_eq!(cursor(&h), CursorIcon::Grab);
}

/// Where the icon of a view was drawn last.
type At = Arc<Mutex<Option<Rect>>>;

/// A ring for an icon, in the title's colour, that notes where it is drawn.
fn icon(side: f32) -> (TitleIcon, At) {
    let at = At::default();
    let drawn = Arc::clone(&at);
    let icon = TitleIcon::new(side, move |ui, rect, ink| {
        *drawn.lock().expect("not poisoned") = Some(rect);
        let box_ = rect.shrink(1.0);
        ui.painter()
            .rect_stroke(box_, 2.0, Stroke::new(1.5, ink), egui::StrokeKind::Inside);
    });
    (icon, at)
}

fn drawn(at: &At) -> Rect {
    at.lock().expect("not poisoned").expect("the icon is drawn")
}

/// The three views with an icon each, and one LED of every look that matters here.
fn harness_with_icons() -> (Harness<'static, Host>, [At; 2]) {
    let mut board = Board::default();
    let (alpha, alpha_at) = icon(14.0);
    let (gamma, gamma_at) = icon(14.0);
    board
        .leds
        .insert("alpha", (Status::Off, "offline".to_owned()));
    board
        .leds
        .insert("beta", (Status::Good, "ready".to_owned()));
    board.icons.insert("alpha", alpha);
    board.icons.insert("gamma", gamma);
    let mut h = harness_with(options(), board, None);
    h.run();
    (h, [alpha_at, gamma_at])
}

#[test]
fn the_icon_stands_between_the_led_and_the_title() {
    let (h, [alpha, gamma]) = harness_with_icons();
    let led = h.get_by_label("status: offline").rect();
    let tab = h.get_by_label("Alpha").rect();
    let icon = drawn(&alpha);
    assert_eq!(icon.size(), vec2(14.0, 14.0));
    assert!(led.right() <= icon.left(), "{led:?} {icon:?}");
    assert!(tab.contains_rect(icon), "{tab:?} {icon:?}");
    let without_led = h.get_by_label("Gamma").rect();
    assert!(
        drawn(&gamma).left() - without_led.left() < icon.left() - tab.left(),
        "no room is kept for an LED that is not there"
    );
}

#[test]
fn a_narrow_tab_cuts_its_title_and_keeps_led_and_icon() {
    let (mut h, [alpha, _]) = harness_with_icons();
    let whole = h.get_by_label("Alpha").rect().width();
    h.set_size(vec2(520.0, 600.0));
    h.run();
    let tab = h.get_by_label("Alpha").rect();
    assert!(tab.width() < whole, "{} of {whole}", tab.width());
    let close = |h: &Harness<'_, Host>| h.query_all_by_label("Close").count();
    assert_eq!(close(&h), 2, "the other tabs have room for theirs");
    let led = h.get_by_label("status: offline").rect();
    assert!(tab.contains_rect(led) && tab.contains_rect(drawn(&alpha)));
    hover(&mut h, "Alpha");
    assert!(
        h.query_all_by_label("Alpha").count() > 1,
        "the tooltip has the whole title"
    );
    h.get_by_label("offline");
}

/// The bar compares its room with the width its tabs had a frame ago; the tab was wider then.
#[test]
fn a_tab_cut_by_a_smaller_window_has_the_whole_bar_at_once() {
    let (mut h, _) = harness_with_icons();
    h.set_size(vec2(600.0, 600.0));
    h.step();
    let at_once = h.get_by_label("Alpha").rect();
    h.step();
    h.step();
    assert_eq!(at_once, h.get_by_label("Alpha").rect());
}

#[test]
fn a_floating_frame_shows_the_icon_in_its_header() {
    let (mut h, [_, gamma]) = harness_with_icons();
    let in_tab = drawn(&gamma);
    lowest_menu(&mut h, "Pop out as a window");
    assert_ne!(drawn(&gamma), in_tab);
}

/// Tabs with a hollow LED, a lit one and icons, wide and narrow, in both themes.
#[test]
fn tabs_with_icons_snapshot() {
    let (mut h, _) = harness_with_icons();
    for (theme, name) in [(egui::Theme::Dark, "dark"), (egui::Theme::Light, "light")] {
        h.ctx.set_theme(theme);
        for (width, size) in [("wide", 900.0), ("narrow", 600.0)] {
            h.set_size(vec2(size, 300.0));
            h.run();
            h.snapshot(format!("tab_icons_{width}_{name}"));
        }
    }
}

/// The ring of an LED that is off stands off the header's band.
#[test]
fn a_hollow_led_is_seen_on_the_header() {
    let ctx = egui::Context::default();
    ve_theme::setup(&ctx);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let tokens = Tokens::of(&ctx, theme);
        let look = ve_dash::Theme::from_tokens(&tokens);
        let band = ve_widget::ve_frame::header_fill(&look);
        let contrast = ve_theme::contrast::contrast(look.text_muted, band);
        assert!(contrast >= 3.0, "{theme:?}: {contrast}");
    }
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
