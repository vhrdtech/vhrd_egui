//! A widget with a grab, such as a terminal: what it keeps, what the actions get, and who sees the releases (CHR-69).

use super::*;
use egui::{Context, Id, Popup, RawInput, Sense, Ui, ViewportId, vec2};
use std::cell::RefCell;

const COPY_CHORD: Chord = Chord {
    shift: true,
    ..Chord::command(Key::C)
};
const GRAB: KeyGrab = KeyGrab::new(&[COPY_CHORD]);
const GRAB_MAC: KeyGrab = KeyGrab::new(&[Chord::command(Key::C)]);
const GRABBED: Focus = Focus::Grab(GRAB);

fn bound() -> Actions {
    let actions = Actions::from_list([
        Action::new("a.open", "Open").keys(&["Ctrl+O"]),
        Action::new("a.save", "Save").keys(&["Ctrl+S"]),
        Action::new("a.save_as", "Save as").keys(&["Ctrl+Shift+S"]),
        Action::new("a.cut", "Cut").keys(&["Ctrl+X"]),
        Action::new("a.copy", "Copy").keys(&["Ctrl+C"]),
        Action::new("a.paste", "Paste").keys(&["Ctrl+V"]),
        Action::new("a.first", "First tab").keys(&["Ctrl+1"]),
        Action::new("a.second", "Second tab").keys(&["Ctrl+Shift+2"]),
        Action::new("a.help", "Help").keys(&["F1"]),
        Action::new("a.close", "Close").keys(&["Escape"]),
        Action::new("a.next", "Next").keys(&["Tab"]),
        Action::new("a.up", "Up").keys(&["ArrowUp"]),
        Action::new("a.split", "Split").keys(&["Alt+S"]),
        Action::new("a.undo", "Undo").keys(&["Ctrl+Z"]).repeats(),
    ]);
    assert_eq!(actions.problems().count(), 0);
    actions
}

fn key(key: Key, physical: Key, modifiers: Modifiers, pressed: bool, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(physical),
        pressed,
        repeat,
        modifiers,
    }
}

fn release(k: Key, modifiers: Modifiers) -> Event {
    key(k, k, modifiers, false, false)
}

fn cmd() -> Modifiers {
    Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    }
}

#[test]
fn a_grab_keeps_what_a_program_can_be_sent() {
    let mut actions = bound();
    let events = vec![
        press(Key::O, ctrl()),
        press(Key::Num1, ctrl()),
        press(Key::F1, Modifiers::NONE),
        press(Key::Escape, Modifiers::NONE),
        press(Key::Tab, Modifiers::NONE),
        press(Key::ArrowUp, Modifiers::NONE),
        press(Key::S, alt()),
        Event::ModifiersChanged(ctrl()),
        Event::Copy,
        Event::Cut,
        Event::Paste("x".into()),
    ];
    assert_eq!(dispatch(&mut actions, events.clone(), GRABBED), events);
    assert_eq!(actions.take_fired(), []);
}

#[test]
fn the_app_keeps_ctrl_shift_but_for_the_grabs_own() {
    let mut actions = bound();
    let own = press(Key::C, shift(ctrl()));
    let free = press(Key::Q, shift(ctrl()));
    let events = vec![press(Key::S, shift(ctrl())), own.clone(), free.clone()];
    assert_eq!(dispatch(&mut actions, events, GRABBED), [own, free]);
    assert_eq!(fired_ids(&mut actions), ["a.save_as"]);
}

#[test]
fn ctrl_shift_reaches_an_action_bound_without_shift() {
    let mut actions = bound();
    let events = || vec![press(Key::O, shift(ctrl()))];
    assert_eq!(dispatch(&mut actions, events(), GRABBED), []);
    assert_eq!(fired_ids(&mut actions), ["a.open"]);

    assert_eq!(dispatch(&mut actions, events(), Focus::None), events());
    assert_eq!(actions.take_fired(), [], "only from a grab");
}

// On a US keyboard Shift and 1 is `!`, and Shift and 2 is a character without a name in egui.
#[test]
fn a_digit_with_shift_is_found_by_its_place() {
    let mut actions = bound();
    let first = || {
        vec![key(
            Key::Exclamationmark,
            Key::Num1,
            shift(ctrl()),
            true,
            false,
        )]
    };
    let second = || vec![key(Key::Num2, Key::Num2, shift(ctrl()), true, false)];
    assert_eq!(dispatch(&mut actions, first(), GRABBED), []);
    assert_eq!(dispatch(&mut actions, second(), GRABBED), []);
    assert_eq!(fired_ids(&mut actions), ["a.first", "a.second"]);
    assert_eq!(dispatch(&mut actions, first(), Focus::None), first());

    // A letter's place says nothing: `?` is on M in France.
    let question = vec![key(Key::Questionmark, Key::O, shift(ctrl()), true, false)];
    assert_eq!(dispatch(&mut actions, question.clone(), GRABBED), question);
    assert_eq!(actions.take_fired(), []);
}

#[test]
fn ctrl_shift_1_fires_on_a_us_keyboard() {
    let mut actions = Actions::from_list([Action::new("a.first", "First").keys(&["Ctrl+Shift+1"])]);
    let typed = key(Key::Exclamationmark, Key::Num1, shift(ctrl()), true, false);
    assert_eq!(dispatch(&mut actions, vec![typed], Focus::None), []);
    assert_eq!(fired_ids(&mut actions), ["a.first"]);
}

// The window library tells no Shift with Copy, Cut and Paste.
#[test]
fn copy_cut_and_paste_with_shift_go_by_the_modifiers_held() {
    let mut actions = bound();
    let held = Event::ModifiersChanged(shift(ctrl()));
    let events = vec![held.clone(), Event::Copy, Event::Cut];
    assert_eq!(dispatch(&mut actions, events, GRABBED), [held, Event::Copy]);
    assert_eq!(fired_ids(&mut actions), ["a.cut"], "Ctrl+Shift+X");
    // Windows cuts on Shift+Delete, which is no Ctrl+Shift chord.
    let events = vec![Event::ModifiersChanged(shift(Modifiers::NONE)), Event::Cut];
    assert_eq!(dispatch(&mut actions, events.clone(), GRABBED), events);
}

#[test]
fn on_macos_the_app_keeps_command_chords() {
    let mut actions = bound();
    let control = press(
        Key::O,
        Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        },
    );
    let mut events = vec![
        press(Key::O, cmd()),
        control.clone(),
        press(Key::S, alt()),
        press(Key::X, shift(cmd())),
        Event::ModifiersChanged(cmd()),
        Event::Copy,
        Event::Cut,
    ];
    let kept = [1, 2, 3, 4, 5].map(|i: usize| events[i].clone());
    let refused = actions.handle_events(&mut events, Platform::Mac, Focus::Grab(GRAB_MAC));
    assert_eq!(refused, []);
    assert_eq!(events, kept, "Cmd+Shift+X is bound to nothing");
    assert_eq!(fired_ids(&mut actions), ["a.open", "a.cut"]);
}

#[test]
fn a_release_goes_the_way_of_its_press() {
    let mut actions = bound();
    let down = press(Key::O, ctrl());
    let up = release(Key::O, Modifiers::NONE);

    // The app's press; the focus moves to the grab, and Ctrl comes up first.
    assert_eq!(dispatch(&mut actions, vec![down.clone()], Focus::None), []);
    assert_eq!(dispatch(&mut actions, vec![up.clone()], GRABBED), []);
    // The grab's press; the focus leaves it.
    let left = dispatch(&mut actions, vec![down.clone()], GRABBED);
    assert_eq!(left, std::slice::from_ref(&down));
    let up_ctrl = release(Key::O, ctrl());
    let left = dispatch(&mut actions, vec![up_ctrl.clone()], Focus::None);
    assert_eq!(left, [up_ctrl]);
    assert_eq!(fired_ids(&mut actions), ["a.open"]);

    // Copy, Cut and Paste have a release, but no press.
    dispatch(&mut actions, vec![Event::Copy], Focus::None);
    let up_c = release(Key::C, ctrl());
    assert_eq!(dispatch(&mut actions, vec![up_c.clone()], GRABBED), []);
    dispatch(
        &mut actions,
        vec![Event::ModifiersChanged(ctrl()), Event::Copy],
        GRABBED,
    );
    let left = dispatch(&mut actions, vec![up_c.clone()], Focus::None);
    assert_eq!(left, [up_c]);
}

#[test]
fn a_release_after_the_window_lost_the_keyboard_is_nobodys() {
    let mut actions = bound();
    dispatch(&mut actions, vec![press(Key::O, ctrl())], Focus::None);
    let events = vec![Event::WindowFocused(false), release(Key::O, ctrl())];
    assert_eq!(dispatch(&mut actions, events.clone(), GRABBED), events);
}

#[test]
fn repeats_go_the_way_of_their_press() {
    let mut actions = bound();
    let again = |k| vec![key_event(k, ctrl(), true)];
    dispatch(
        &mut actions,
        vec![press(Key::Z, ctrl()), press(Key::O, ctrl())],
        Focus::None,
    );
    assert_eq!(dispatch(&mut actions, again(Key::Z), GRABBED), []);
    assert_eq!(dispatch(&mut actions, again(Key::O), GRABBED), []);
    assert_eq!(fired_ids(&mut actions), ["a.undo", "a.open", "a.undo"]);
    // Ctrl came up: the key types now, for nobody.
    let typing = vec![
        key_event(Key::Z, Modifiers::NONE, true),
        Event::Text("z".into()),
    ];
    assert_eq!(dispatch(&mut actions, typing, GRABBED), []);

    dispatch(&mut actions, vec![press(Key::Z, ctrl())], GRABBED);
    let left = dispatch(&mut actions, again(Key::Z), Focus::None);
    assert_eq!(left, again(Key::Z));
    assert_eq!(actions.take_fired(), []);
}

#[test]
fn a_registry_takes_over_the_keys_that_are_down() {
    let mut last = bound();
    dispatch(&mut last, vec![press(Key::O, ctrl())], Focus::None);
    let mut actions = bound();
    actions.take_held_keys(&mut last);
    let up = vec![release(Key::O, ctrl())];
    assert_eq!(dispatch(&mut actions, up, GRABBED), []);
}

/// A frame with a widget that has the focus.
struct Frame {
    events: Vec<Event>,
    is_declared: bool,
    is_covered: bool,
}

const PLAIN: Frame = Frame {
    events: Vec::new(),
    is_declared: true,
    is_covered: false,
};

/// Draws `frame`; what the widgets see of its events.
fn draw(ctx: &Context, actions: &mut Actions, frame: Frame) -> Vec<Event> {
    let input = RawInput {
        events: frame.events,
        ..RawInput::default()
    };
    let mut seen = Vec::new();
    let out = ctx.run_ui(input, |ui| {
        assert_eq!(actions.handle_input(ui.ctx()), []);
        seen.extend(ui.input(|i| i.events.clone()));
        screen(ui, frame.is_declared);
        if frame.is_covered {
            egui::Modal::new(Id::unique("dialog")).show(ui.ctx(), |ui| ui.label("Quit?"));
        }
    });
    out.drop_without_applying_deltas();
    seen
}

fn screen(ui: &mut Ui, is_declared: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(50.0, 50.0), Sense::hover());
    let id = Id::unique(("screen", ui.ctx().viewport_id()));
    let response = ui.interact(rect, id, Sense::click());
    if is_declared {
        GRAB.declare(&response);
    }
    response.request_focus();
}

fn open_key() -> Vec<Event> {
    vec![release(Key::O, ctrl()), press(Key::O, ctrl())]
}

#[test]
fn a_grab_holds_while_its_widget_declares_it() {
    let ctx = Context::default();
    let mut actions = bound();
    draw(&ctx, &mut actions, PLAIN);
    let keys = |is_declared| Frame {
        events: open_key(),
        is_declared,
        ..PLAIN
    };
    assert_eq!(draw(&ctx, &mut actions, keys(true)), open_key());
    assert_eq!(draw(&ctx, &mut actions, keys(false)), open_key());
    assert_eq!(actions.take_fired(), []);
    let seen = draw(&ctx, &mut actions, keys(false));
    assert_eq!(seen, [release(Key::O, ctrl())], "declared no more");
    assert_eq!(fired_ids(&mut actions), ["a.open"]);
}

#[test]
fn an_open_popup_or_dialog_ends_the_grab() {
    let ctx = Context::default();
    let mut actions = bound();
    let keys = || Frame {
        events: open_key(),
        ..PLAIN
    };
    draw(&ctx, &mut actions, PLAIN);
    Popup::open_id(&ctx, Id::unique("menu"));
    draw(&ctx, &mut actions, keys());
    assert_eq!(fired_ids(&mut actions), ["a.open"]);
    // Nobody draws the popup, so it is gone.
    draw(&ctx, &mut actions, PLAIN);
    draw(&ctx, &mut actions, keys());
    assert_eq!(actions.take_fired(), []);

    let dialog = Frame {
        is_covered: true,
        ..PLAIN
    };
    draw(&ctx, &mut actions, dialog);
    draw(&ctx, &mut actions, keys());
    assert_eq!(fired_ids(&mut actions), ["a.open"]);
}

// egui closes the window on Ctrl+Q at the end of the pass, whatever has the focus.
#[test]
fn ctrl_q_for_the_widget_does_not_close_the_window() {
    let ctx = Context::default();
    let closes = |is_declared| {
        let mut is_closing = false;
        for events in [vec![], vec![press(Key::Q, ctrl())]] {
            let input = RawInput {
                events,
                ..RawInput::default()
            };
            let mut out = ctx.run_ui(input, |ui| screen(ui, is_declared));
            out.textures_delta.clear();
            let mut commands = out.viewport_output.values().flat_map(|v| &v.commands);
            is_closing = commands.any(|c| matches!(c, egui::ViewportCommand::Close));
        }
        is_closing
    };
    assert!(!closes(true));
    assert!(closes(false));
}

thread_local! {
    /// The keys pressed in the inner window in its next frame; the renderer that egui calls for it is a plain callback.
    static INNER_KEYS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

// Where windows share a context, one is drawn inside the frame of another.
#[test]
fn a_window_inside_the_frame_of_another_goes_by_its_own_focus() {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    Context::set_immediate_viewport_renderer(|ctx, mut viewport| {
        let window = viewport.ids.this;
        let input = RawInput {
            viewport_id: window,
            viewports: std::iter::once((window, egui::ViewportInfo::default())).collect(),
            events: INNER_KEYS.take(),
            ..RawInput::default()
        };
        let out = ctx.run_ui(input, |ui| (viewport.viewport_ui_cb)(ui));
        out.drop_without_applying_deltas();
    });
    let mut main = bound();
    let mut inner = bound();
    let mut both = |main_keys: Vec<Event>, inner_keys: Vec<Event>| {
        INNER_KEYS.set(inner_keys);
        let input = RawInput {
            events: main_keys,
            ..RawInput::default()
        };
        let mut seen = Vec::new();
        let out = ctx.run_ui(input, |ui| {
            assert_eq!(main.handle_input(ui.ctx()), []);
            ui.label("nothing has the focus");
            let window = ViewportId::from_hash_of("inner");
            let builder = egui::ViewportBuilder::default();
            ui.ctx().show_viewport_immediate(window, builder, |ui, _| {
                assert_eq!(inner.handle_input(ui.ctx()), []);
                seen = ui.input(|i| i.events.clone());
                screen(ui, true);
            });
        });
        out.drop_without_applying_deltas();
        (seen, fired_ids(&mut main), fired_ids(&mut inner))
    };
    both(vec![], vec![]);
    let (seen, _, fired) = both(vec![], open_key());
    assert_eq!(seen, open_key());
    assert_eq!(fired, Vec::<&str>::new());
    let (_, fired, _) = both(open_key(), vec![]);
    assert_eq!(fired, ["a.open"], "the main window has no grab");
}
