//! The transport (THM-59) driven through egui_kittest as a person would, and every state in both themes.

use egui::accesskit::{Role, Toggled};
use egui::{Modifiers, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_theme::transport::{
    JumpKey, KeyText, Playhead, RecordKey, RecordLight, Transport, TransportAsk, TransportState,
    gallery::TransportGallery,
};

/// The second play key's name.
const THROUGH: &str = "Play to the end of the project";
/// The jump keys' names.
const BACK: &str = "Back to a recording's start or end";
const NEXT: &str = "Forward to a recording's start or end";
const NO_SELECTION: &str = "Needs a selection: drag over the time axis";

fn stopped() -> TransportState {
    TransportState {
        record: Some(RecordKey {
            light: RecordLight::Idle,
            open: false,
            text: KeyText::new("Open the sources"),
        }),
        playing: false,
        play: KeyText::new("Play from here"),
        stop: KeyText::new("Stop"),
        through: false,
        through_key: KeyText::new("Play to the very end"),
        back: JumpKey::new(
            KeyText::new("Go back to a start or end").key("Shift+["),
            KeyText::new("on any track").key("Ctrl+Shift+["),
        )
        .command(KeyText::new("to the very start")),
        next: JumpKey::new(
            KeyText::new("Go on to a start or end"),
            KeyText::new("on any track"),
        ),
        looping: false,
        loop_key: KeyText::new("Loop")
            .key("Ctrl+L")
            .off_because(Some(NO_SELECTION)),
        speed: 1,
        speeds: vec![1, 2, -1],
        speed_key: KeyText::new("How fast it plays"),
        playhead: Some(Playhead {
            at_s: 3.2,
            length_s: 62.25,
            live: false,
            loop_range_s: None,
        }),
        display_tip: "Where the playhead is".to_owned(),
    }
}

struct Bar {
    state: TransportState,
    room: f32,
    asked: Vec<TransportAsk>,
    width: f32,
}

fn bar(state: TransportState, room: f32) -> Harness<'static, Bar> {
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(600.0, 300.0))
        .with_theme(Theme::Dark)
        .build_ui_state(
            |ui, b: &mut Bar| {
                let out = Transport::new("bar", &b.state).room(b.room).show(ui);
                b.asked.extend(out.ask);
                b.width = out.response.rect.width();
            },
            Bar {
                state,
                room,
                asked: Vec::new(),
                width: 0.0,
            },
        );
    h.run_steps(4);
    h
}

/// Each key asks for its own thing.
#[test]
fn each_key_asks_for_its_thing() {
    let mut h = bar(stopped(), f32::INFINITY);
    for (name, ask) in [
        ("Record", TransportAsk::Record),
        ("Play", TransportAsk::Stretch),
        ("Stop", TransportAsk::Stop),
        (THROUGH, TransportAsk::Through),
        (BACK, TransportAsk::Back),
        (NEXT, TransportAsk::Next),
    ] {
        h.get_by_role_and_label(Role::Button, name).click();
        h.run_steps(4);
        assert_eq!(h.state_mut().asked.split_off(0), [ask], "{name}");
    }
}

/// The first play key pauses whatever plays; the second goes on past the end of a recording, and pauses only what plays
/// all the way.
#[test]
fn the_play_keys_pause_and_go_on() {
    let mut h = bar(stopped(), f32::INFINITY);
    h.state_mut().state.playing = true;
    for (through, name, ask) in [
        (false, "Pause", TransportAsk::Pause),
        (false, THROUGH, TransportAsk::Through),
        (true, "Pause", TransportAsk::Pause),
        (true, THROUGH, TransportAsk::Pause),
    ] {
        h.state_mut().state.through = through;
        h.run_steps(4);
        h.get_by_role_and_label(Role::Button, name).click();
        h.run_steps(4);
        assert_eq!(h.state_mut().asked.split_off(0), [ask], "{name}, {through}");
    }
}

/// Shift asks for the fine jumps, Ctrl on the jump back for the very start; Ctrl means nothing on the jump on.
#[test]
fn a_modifier_changes_what_a_jump_asks_for() {
    let mut h = bar(stopped(), f32::INFINITY);
    let ctrl_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    for (name, held, ask) in [
        (BACK, Modifiers::NONE, TransportAsk::Back),
        (BACK, Modifiers::SHIFT, TransportAsk::BackFine),
        (BACK, Modifiers::COMMAND, TransportAsk::Rewind),
        (BACK, ctrl_shift, TransportAsk::Rewind),
        (NEXT, Modifiers::NONE, TransportAsk::Next),
        (NEXT, Modifiers::SHIFT, TransportAsk::NextFine),
        (NEXT, Modifiers::COMMAND, TransportAsk::Next),
    ] {
        h.get_by_role_and_label(Role::Button, name)
            .click_modifiers(held);
        h.run_steps(4);
        assert_eq!(
            h.state_mut().asked.split_off(0),
            [ask],
            "{name} with {held:?}"
        );
    }
}

/// With nothing for a plain click but something with Shift, a jump key stays on: the plain click does nothing, and the
/// hover text says why beside what Shift does.
#[test]
fn a_jump_key_stays_on_for_shift_alone() {
    let mut state = stopped();
    let none = "Nothing ends after the playhead";
    state.next.click = state.next.click.off_because(Some(none));
    let mut h = bar(state, f32::INFINITY);
    let next = h.get_by_role_and_label(Role::Button, NEXT);
    assert!(!next.accesskit_node().is_disabled());
    next.click();
    h.run_steps(4);
    assert_eq!(h.state().asked, []);
    h.get_by_role_and_label(Role::Button, NEXT)
        .click_modifiers(Modifiers::SHIFT);
    h.run_steps(4);
    assert_eq!(h.state().asked, [TransportAsk::NextFine]);
    h.get_by_role_and_label(Role::Button, NEXT).hover();
    h.run_steps(60);
    h.get_by_label(&format!("Click: {none}\nShift+Click: on any track"));
}

/// A jump key is off, with the reason, only when no click on it goes anywhere.
#[test]
fn a_jump_key_is_off_when_no_click_goes_anywhere() {
    let mut state = stopped();
    let none = Some("Nothing ends after the playhead");
    state.next.click = state.next.click.off_because(none);
    state.next.shift = state.next.shift.off_because(none);
    let mut h = bar(state, f32::INFINITY);
    let next = h.get_by_role_and_label(Role::Button, NEXT);
    assert!(next.accesskit_node().is_disabled());
    next.hover();
    h.run_steps(60);
    h.get_by_label("Off: Nothing ends after the playhead");
}

/// The hover text of a jump has a line for each click, with the key of the fine jump.
#[test]
fn a_jump_key_tells_each_click() {
    let mut h = bar(stopped(), f32::INFINITY);
    h.get_by_role_and_label(Role::Button, BACK).hover();
    h.run_steps(60);
    h.get_by_label("Shift+[");
    h.get_by_label(
        "Click: Go back to a start or end\nShift+Click: on any track (Ctrl+Shift+[)\nCtrl+Click: to the very start",
    );
}

/// Loop without a selection is off and says why; with one it is a toggle that shows its state.
#[test]
fn loop_is_a_toggle_that_says_why_it_is_off() {
    let mut h = bar(stopped(), f32::INFINITY);
    let key = h.get_by_role_and_label(Role::CheckBox, "Loop the selection");
    assert!(key.accesskit_node().is_disabled());
    key.hover();
    h.run_steps(60);
    h.get_by_label(&format!("Off: {NO_SELECTION}"));
    h.get_by_label("Ctrl+L");

    let state = &mut h.state_mut().state;
    state.loop_key = KeyText::new("Loop");
    state.looping = true;
    h.run_steps(4);
    let key = h.get_by_role_and_label(Role::CheckBox, "Loop the selection");
    assert_eq!(key.accesskit_node().toggled(), Some(Toggled::True));
    key.click();
    h.run_steps(4);
    assert_eq!(h.state().asked, [TransportAsk::Loop]);
}

/// The speed key lists the speeds, backward too.
#[test]
fn the_speed_list_picks_a_speed() {
    let mut h = bar(stopped(), f32::INFINITY);
    h.get_by_label_contains("play speed").click();
    h.run_steps(8);
    h.get_by_label_contains("\u{2212}1\u{d7}").click();
    h.run_steps(4);
    assert_eq!(h.state().asked, [TransportAsk::Speed(-1)]);
}

/// In little room the display goes, never a key.
#[test]
fn little_room_drops_the_display_and_keeps_the_keys() {
    let wide = bar(stopped(), f32::INFINITY).state().width;
    let h = bar(stopped(), wide - 1.0);
    let mid = h.state().width;
    assert!(mid < wide, "the length stays in {mid} of {wide} points");
    let h = bar(stopped(), mid - 1.0);
    assert!(h.state().width < mid, "the display stays");
    for name in ["Record", "Play", THROUGH, "Stop", BACK, NEXT] {
        h.get_by_role_and_label(Role::Button, name);
    }
}

/// With no run, a display short of room is as wide as its word, then goes.
#[test]
fn an_empty_display_gives_up_its_spare_room() {
    let mut state = stopped();
    state.playhead = None;
    let full = bar(state.clone(), f32::INFINITY).state().width;
    let short = bar(state.clone(), full - 1.0).state().width;
    let gone = bar(state, short - 1.0).state().width;
    assert!(short < full, "{short} of {full}");
    assert!(gone < short - 50.0, "the display went: {gone} of {short}");
}

fn page(theme: Theme, name: &str) {
    let mut gallery = TransportGallery::default();
    let mut h = Harness::builder()
        .with_context_setup(ve_theme::setup)
        .with_size(vec2(520.0, 804.0))
        .with_theme(theme)
        .build_ui(move |ui| {
            let bg = ve_theme::Tokens::of(ui.ctx(), theme).colors.bg;
            ui.painter().rect_filled(ui.ctx().viewport_rect(), 0.0, bg);
            gallery.ui(ui);
        });
    // A fixed number of steps: the recording light breathes, so the page never comes to rest.
    h.run_steps(8);
    h.snapshot(name);
}

#[test]
fn transport_page_dark_snapshot() {
    page(Theme::Dark, "transport_page_dark");
}

#[test]
fn transport_page_light_snapshot() {
    page(Theme::Light, "transport_page_light");
}
