//! The card picker (THM-34) driven as a person would: a click picks, the arrow keys move the pick and the focus
//! over the cards that are on, a card that is off says why and cannot be picked, narrow widths wrap the cards,
//! a two-line description makes the cards taller;
//! and snapshots in dark and light (`tests/snapshots/card_picker_*.png`).

use egui::accesskit::Role;
use egui::{Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::icons::ph;
use ve_theme::props::{CARD_HEIGHT, CardPicker};

const WHY: &str = "needs the GPU: none was found";

#[derive(Default)]
struct Seen {
    pick: u8,
    changed: usize,
}

fn picker(ui: &mut egui::Ui, s: &mut Seen) {
    let r = CardPicker::new(&mut s.pick)
        .card(0, ph::LIGHTNING, "Fast", "Less detail, answers at once")
        .card(1, ph::SCALES, "Balanced", "The default: a little of both")
        .card_if(2, ph::CROSSHAIR, "Precise", "Full detail", Some(WHY))
        .card(3, ph::FLASK, "Lab", "Everything on, slow")
        .show(ui);
    s.changed += usize::from(r.changed());
}

fn harness(width: f32, pick: u8) -> Harness<'static, Seen> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(width, 300.0))
        .build_ui_state(picker, Seen { pick, changed: 0 });
    h.run();
    h
}

fn settle(h: &mut Harness<'_, Seen>) {
    for _ in 0..4 {
        h.run();
    }
}

fn radios(h: &Harness<'_, Seen>) -> Vec<String> {
    h.query_all_by_role(Role::RadioButton)
        .map(|n| n.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// A click picks its card and reports a change once; clicking the picked card changes nothing
#[test]
fn a_click_picks() {
    let mut h = harness(420.0, 0);
    h.get_by_label("Balanced").click();
    settle(&mut h);
    assert_eq!((h.state().pick, h.state().changed), (1, 1));
    h.get_by_label("Balanced").click();
    settle(&mut h);
    assert_eq!((h.state().pick, h.state().changed), (1, 1));
    assert_eq!(radios(&h).len(), 4);
}

/// Arrows move the pick and the focus, skip a card that is off and wrap round
#[test]
fn arrows_move_the_pick_over_cards_that_are_on() {
    let mut h = harness(420.0, 1);
    h.get_by_label("Balanced").focus();
    settle(&mut h);
    h.key_press(egui::Key::ArrowRight);
    settle(&mut h);
    assert_eq!(h.state().pick, 3, "Precise is off and skipped");
    h.key_press(egui::Key::ArrowRight);
    settle(&mut h);
    assert_eq!(h.state().pick, 0, "wraps round");
    h.key_press(egui::Key::ArrowLeft);
    settle(&mut h);
    assert_eq!(h.state().pick, 3);
    assert!(h.get_by_label("Lab").accesskit_node().is_focused());
    assert_eq!(h.state().changed, 3);
}

/// The picker is one tab stop: Tab from the picked card goes to the next widget, not to another card
#[test]
fn one_tab_stop() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(420.0, 300.0))
        .build_ui_state(
            |ui, s: &mut Seen| {
                picker(ui, s);
                let _ = ui.button("After");
            },
            Seen {
                pick: 1,
                changed: 0,
            },
        );
    h.run();
    h.get_by_label("Balanced").focus();
    settle(&mut h);
    h.key_press(egui::Key::Tab);
    settle(&mut h);
    assert!(h.get_by_label("After").accesskit_node().is_focused());
}

/// A card that is off cannot be picked and says why on hover
#[test]
fn a_card_that_is_off_says_why() {
    let mut h = harness(420.0, 0);
    assert!(h.get_by_label("Precise").accesskit_node().is_disabled());
    h.get_by_label("Precise").click();
    settle(&mut h);
    assert_eq!(h.state().pick, 0);
    h.get_by_label("Precise").hover();
    for _ in 0..8 {
        h.step();
    }
    h.get_by_label(WHY);
}

/// Cards share the width in one row when wide and wrap onto more rows when narrow
#[test]
fn cards_wrap() {
    let h = harness(900.0, 0);
    let (a, b) = (h.get_by_label("Fast").rect(), h.get_by_label("Lab").rect());
    assert_eq!(a.top(), b.top(), "one row");
    let h = harness(380.0, 0);
    let (a, b) = (h.get_by_label("Fast").rect(), h.get_by_label("Lab").rect());
    assert!(b.top() > a.top() + CARD_HEIGHT, "two rows of cards");
    assert!(
        (a.height() - CARD_HEIGHT).abs() < 0.1,
        "one-line descriptions: {a:?}"
    );
}

/// A description that needs two lines makes every card of the picker a caption line taller, never cut to one
#[test]
fn a_long_description_makes_the_cards_taller() {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(380.0, 300.0))
        .build_ui_state(
            |ui, s: &mut Seen| {
                CardPicker::new(&mut s.pick)
                    .card(0, ph::LIGHTNING, "Fast", "Short")
                    .card(
                        1,
                        ph::SCALES,
                        "Balanced",
                        "The default for most work: a little detail and a little speed",
                    )
                    .show(ui);
            },
            Seen::default(),
        );
    h.run();
    let (a, b) = (
        h.get_by_label("Fast").rect(),
        h.get_by_label("Balanced").rect(),
    );
    assert!(a.height() > CARD_HEIGHT + 10.0, "{a:?}");
    assert_eq!(a.height(), b.height(), "cards of a picker are alike");
}

fn snapshot(theme: Theme, name: &str) {
    let mut s = Seen {
        pick: 1,
        changed: 0,
    };
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(400.0, 300.0))
        .with_theme(theme)
        .build_ui(move |ui| {
            let t = ve_theme::Tokens::of(ui.ctx(), theme);
            ui.painter()
                .rect_filled(ui.ctx().viewport_rect(), 0.0, t.colors.bg);
            ui.set_style(ui.ctx().style_of(theme));
            picker(ui, &mut s);
        });
    h.fit_contents();
    h.run();
    h.snapshot(name);
}

#[test]
fn snapshot_dark() {
    snapshot(Theme::Dark, "card_picker_dark");
}

#[test]
fn snapshot_light() {
    snapshot(Theme::Light, "card_picker_light");
}
