//! The bottom bar's controls (CHR-5, zyablik's G4): a button and a toggle that say why they are off, a choice
//! that opens its options, and an item whose popover holds the app's own content; each keeps what it can do
//! when the collapse ladder folds it. After an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_dash --test ui bar_items::`.

use egui::accesskit::Toggled;
use egui::{Key, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_dash::{BarOutput, BarSettings, BottomBar, Item, Jobs, Messages};
use ve_theme::{Chrome, Density, Tokens};

const LOADS: [&str; 10] = [
    "10 %", "20 %", "30 %", "40 %", "50 %", "60 %", "70 %", "80 %", "90 %", "100 %",
];

struct App {
    settings: BarSettings,
    jobs: Jobs,
    messages: Messages,
    connected: bool,
    follow: bool,
    load: usize,
    clicked: Vec<String>,
    shown_units: u32,
    out: Option<BarOutput>,
}

impl App {
    fn new() -> Self {
        Self {
            settings: BarSettings::default(),
            jobs: Jobs::default(),
            messages: Messages::default(),
            connected: true,
            follow: false,
            load: 4,
            clicked: Vec::new(),
            shown_units: 0,
            out: None,
        }
    }

    fn bar(&mut self, ui: &mut egui::Ui) {
        let bar_h = Tokens::of_ui(ui).chrome.bottom_bar;
        ui.add_space(ui.available_height() - bar_h);
        let mut load =
            Item::choice("load", "Load", LOADS, self.load).hover("How hard the service works");
        let mut play = Item::button("play", "Play").hover("Play from the cursor (K)");
        if !self.connected {
            load = load.disabled_because(
                "The service is not connected: start it, then wait for its light",
            );
            play = play.disabled_because("Nothing to play: open a broadcast first");
        }
        let shown = &mut self.shown_units;
        let out = BottomBar::new(&mut self.settings, &self.jobs, &self.messages)
            .left(play)
            .left(Item::toggle("follow", "Follow", self.follow).hover("Keep the playhead in view"))
            .left(Item::popover("units", "3 units"))
            .right(load)
            .right(Item::readout("frame", "frame", "4.2 ms", 7))
            .content("units", move |ui| {
                *shown += 1;
                ui.label("decoder · running");
                ui.label("detector · running");
                ui.label("uploader · idle");
            })
            .show(ui);
        if let Some(id) = &out.clicked {
            if id == "follow" {
                self.follow = !self.follow;
            }
            self.clicked.push(id.clone());
        }
        if let Some((id, i)) = &out.chosen
            && id == "load"
        {
            self.load = *i;
        }
        self.out = Some(out);
    }
}

fn harness(width: f32, theme: Theme, density: Density) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(width, 420.0))
        .with_theme(theme)
        .build_ui_state(
            |ui, app: &mut App| {
                let tokens = Tokens::of_ui(ui);
                ui.painter()
                    .rect_filled(ui.ctx().viewport_rect(), 0.0, tokens.colors.bg);
                app.bar(ui);
            },
            App::new(),
        );
    ve_theme::setup(&h.ctx);
    for t in [Theme::Dark, Theme::Light] {
        let mut tokens = Tokens::for_theme(t);
        tokens.chrome = Chrome::for_density(density);
        tokens.apply(&h.ctx, t);
    }
    ve_dash::reset_steady(&h.ctx);
    h.run();
    h
}

fn folded(h: &Harness<'_, App>) -> usize {
    h.state().out.as_ref().expect("the bar ran").folded
}

/// A button reports its id; disabled, it stays on the bar, says why on hover and reports nothing.
#[test]
fn a_button_reports_its_click_and_says_why_when_off() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    h.get_by_label("Play").click();
    h.run();
    assert_eq!(h.state().clicked, ["play"]);

    h.state_mut().connected = false;
    h.run();
    let play = h.get_by_label("Play");
    assert!(play.accesskit_node().is_disabled(), "the button is off");
    play.hover();
    h.run();
    h.get_by_label_contains("Nothing to play: open a broadcast first");
    h.get_by_label("Play").click();
    h.run();
    assert_eq!(h.state().clicked, ["play"], "an off button reports nothing");
}

/// A toggle shows its state to accessibility and flips through the app.
#[test]
fn a_toggle_shows_its_state() {
    let mut h = harness(900.0, Theme::Light, Density::Compact);
    assert_eq!(
        h.get_by_label("Follow").accesskit_node().toggled(),
        Some(Toggled::False)
    );
    h.get_by_label("Follow").click();
    h.run();
    assert!(h.state().follow);
    assert_eq!(
        h.get_by_label("Follow").accesskit_node().toggled(),
        Some(Toggled::True)
    );
}

/// The choice opens its options, a pick reports its index and the bar shows it; off, it opens nothing.
#[test]
fn a_choice_opens_its_options_and_reports_the_pick() {
    for density in [Density::Comfortable, Density::Compact] {
        let mut h = harness(900.0, Theme::Dark, density);
        let width = h.get_by_label("Load 50 %").rect().width();
        h.get_by_label("Load 50 %").click();
        h.run();
        h.get_by_label("100 %").click();
        h.run();
        assert_eq!(h.state().load, 9);
        let after = h.get_by_label("Load 100 %").rect().width();
        assert_eq!(
            width, after,
            "{density:?}: the choice is as wide as its widest option"
        );
        assert!(
            h.query_by_label("10 %").is_none(),
            "the popover closed after the pick"
        );

        h.state_mut().connected = false;
        h.run();
        h.get_by_label("Load 100 %").click();
        h.run();
        assert!(
            h.query_by_label("10 %").is_none(),
            "{density:?}: an off choice opens nothing"
        );
    }
}

/// The choice by keyboard: Enter opens it with the selected option focused, Enter picks the next one after ↓.
#[test]
fn a_choice_by_keyboard() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    h.get_by_label("Load 50 %").focus();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert!(
        h.get_by_label("50 %").is_focused(),
        "the selected option has the focus"
    );
    h.key_press(Key::Tab);
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().load, 5);
}

/// The popover item draws the app's content only while it is open.
#[test]
fn a_popover_item_holds_the_apps_content() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    assert!(h.query_by_label("decoder · running").is_none());
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running");
    h.get_by_label("uploader · idle");
    assert!(h.state().shown_units > 0);
}

/// A click inside the app's content leaves the popover open; a click outside closes it.
#[test]
fn a_popover_item_stays_open_on_a_click_inside() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running").click();
    h.run();
    h.get_by_label("uploader · idle");
    h.get_by_label("Play").click();
    h.run();
    assert!(
        h.query_by_label("decoder · running").is_none(),
        "a click outside closed it"
    );
}

/// Escape closes a popover with the app's content.
#[test]
fn a_popover_item_closes_on_escape() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running");
    h.key_press(Key::Escape);
    h.run();
    assert!(h.query_by_label("decoder · running").is_none());
}

/// Narrow enough that every control folds: the fold lists them, and each still does what it did on the bar.
#[test]
fn folded_controls_keep_what_they_can_do() {
    for density in [Density::Comfortable, Density::Compact] {
        // Of Play, Follow, the units, the messages, the load and the frame readout only Play stays.
        let mut h = harness(120.0, Theme::Dark, density);
        assert_eq!(folded(&h), 5, "{density:?}: all but the first item fold");
        h.get_by_label_contains("more items").click();
        h.run();
        h.get_by_label("Play").click();
        h.run();
        assert_eq!(h.state().clicked.last().map(String::as_str), Some("play"));

        h.get_by_label_contains("more items").click();
        h.run();
        h.get_by_label("Follow").click();
        h.run();
        assert!(h.state().follow, "{density:?}: the toggle in the fold");

        h.get_by_label_contains("more items").click();
        h.run();
        h.get_by_label("decoder · running");
        h.get_by_label("70 %").click();
        h.run();
        assert_eq!(h.state().load, 6, "{density:?}: the choice in the fold");

        h.state_mut().connected = false;
        h.run();
        h.get_by_label_contains("more items").click();
        h.run();
        h.get_by_label("The service is not connected: start it, then wait for its light");
        assert!(h.get_by_label("Play").accesskit_node().is_disabled());
    }
}

/// The controls at 900 px with the toggle on and the service off, in both themes.
#[test]
fn controls_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = harness(900.0, theme, Density::Comfortable);
        h.set_size(vec2(
            900.0,
            Chrome::for_density(Density::Comfortable).bottom_bar + 24.0,
        ));
        h.state_mut().follow = true;
        h.state_mut().connected = false;
        h.run();
        h.snapshot(format!("bar_controls_{t}"));
        results.extend(h.take_snapshot_results());
    }
}
