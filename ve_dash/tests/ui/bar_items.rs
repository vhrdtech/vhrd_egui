//! The bottom bar's controls (CHR-5, zyablik's G4): a button and a toggle that say why they are off, a choice
//! that opens its options, and an item whose popover holds the app's own content; each keeps what it can do
//! when the collapse ladder folds it. After an intended visual change:
//! `UPDATE_SNAPSHOTS=1 cargo test -p ve_dash --test ui bar_items::`.

use egui::accesskit::{Role, Toggled};
use egui::{Color32, Key, Theme, vec2};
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
        .with_context_setup(ve_theme::setup)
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

/// A second click on the item closes its popover, as a toggle does.
#[test]
fn a_popover_item_closes_on_a_second_click() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running");
    h.get_by_label("3 units").click();
    h.run();
    assert!(h.query_by_label("decoder · running").is_none());
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running");
}

/// The colour of the rendered pixel at `p` (points; the harness renders at one pixel per point).
fn pixel(h: &mut Harness<'_, App>, p: egui::Pos2) -> Color32 {
    let image = h.render().expect("the wgpu renderer");
    let px = image.get_pixel(p.x as u32, p.y as u32).0;
    Color32::from_rgba_unmultiplied(px[0], px[1], px[2], px[3])
}

/// A value item reads as a label and gets no hover ground; a control reads as a button and gets one.
#[test]
fn a_value_is_not_a_button() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    let c = Tokens::dark().colors;
    let frame = h.get_by_label("frame 4.2 ms");
    assert_eq!(frame.accesskit_node().role(), Role::Label);
    let corner = |r: egui::Rect| r.left_top() + vec2(2.0, r.height() / 2.0);
    let (frame_at, play_at) = (corner(frame.rect()), corner(h.get_by_label("Play").rect()));
    assert_eq!(h.get_by_label("Play").accesskit_node().role(), Role::Button);
    h.get_by_label("frame 4.2 ms").hover();
    h.run();
    assert_eq!(
        pixel(&mut h, frame_at),
        c.surface,
        "no ground under a value"
    );
    h.get_by_label("Play").hover();
    h.run();
    assert_eq!(
        pixel(&mut h, play_at),
        c.hover,
        "a control shows it can be clicked"
    );
}

/// An item whose popover is open keeps a neutral ground; closed, it is gone.
#[test]
fn an_open_popover_item_keeps_a_ground() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    let open = Tokens::dark().colors.line_strong;
    let units = h.get_by_label("3 units").rect();
    let ground = units.left_center() + vec2(5.0, 0.0);
    h.hover_at(egui::pos2(450.0, 100.0));
    h.run();
    assert_ne!(pixel(&mut h, ground), open, "closed: no ground");
    h.get_by_label("3 units").click();
    h.hover_at(egui::pos2(450.0, 100.0));
    h.run();
    h.get_by_label("decoder · running");
    assert_eq!(pixel(&mut h, ground), open, "open: the ground");
}

/// A toggle that is on is turned round, as every button that is on, and nothing on it is red (THM-58).
#[test]
fn a_toggle_that_is_on_is_turned_round() {
    for theme in [Theme::Dark, Theme::Light] {
        for density in [Density::Comfortable, Density::Compact] {
            let mut h = harness(900.0, theme, density);
            let tokens = Tokens::for_theme(theme);
            let (turned, _) = tokens.turned();
            let follow = h.get_by_label("Follow").rect();
            let ground = follow.left_center() + vec2(5.0, 0.0);
            let foot = follow.center_bottom() - vec2(0.0, 1.0);
            assert_ne!(pixel(&mut h, ground), turned, "{theme:?} {density:?}: off");
            h.get_by_label("Follow").click();
            h.hover_at(egui::pos2(450.0, 100.0));
            h.run();
            assert_eq!(pixel(&mut h, ground), turned, "{theme:?} {density:?}: on");
            assert_ne!(
                pixel(&mut h, foot),
                tokens.colors.primary,
                "{theme:?} {density:?}: no red line"
            );
        }
    }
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

/// A value item, closed toggles (Follow off, the load, the messages) and an open one (the units, its popover
/// above it), in both themes.
#[test]
fn open_toggle_snapshots() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, t) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = harness(900.0, theme, Density::Comfortable);
        h.set_size(vec2(900.0, 160.0));
        h.run();
        h.get_by_label("3 units").click();
        h.hover_at(egui::pos2(600.0, 20.0));
        h.run();
        h.snapshot(format!("bar_open_toggle_{t}"));
        results.extend(h.take_snapshot_results());
    }
}

/// A click outside closes the popover without the focus ring (CHR-5) on the item in any frame; Escape brings the focus
/// back to the item, for the keyboard.
#[test]
fn a_click_away_leaves_no_focus_ring() {
    let mut h = harness(900.0, Theme::Dark, Density::Comfortable);
    h.get_by_label("3 units").click();
    h.run();
    h.get_by_label("decoder · running");
    let away = egui::pos2(450.0, 100.0);
    h.hover_at(away);
    h.step();
    assert!(
        !h.get_by_label("3 units").is_focused(),
        "open: focus inside"
    );
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: away,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
        assert!(
            !h.get_by_label("3 units").is_focused(),
            "no focus ring on the press or the release (pressed: {pressed})"
        );
    }
    // The frame of the release, where the ring used to show.
    h.snapshot("bar_click_away_dark");
    for _ in 0..3 {
        h.step();
        assert!(
            !h.get_by_label("3 units").is_focused(),
            "no focus ring after a click away"
        );
    }
    assert!(h.query_by_label("decoder · running").is_none());

    h.get_by_label("3 units").focus();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    h.get_by_label("decoder · running");
    h.key_press(Key::Escape);
    h.run();
    assert!(
        h.get_by_label("3 units").is_focused(),
        "Escape brings the focus back"
    );
}
