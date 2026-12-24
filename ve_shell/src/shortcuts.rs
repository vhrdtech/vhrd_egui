//! The shell's keys in the app's other OS windows (WID-24): a window with a context of its own takes the presses of
//! the shell's actions out of its input and leaves them here; the main window runs them, also while it is hidden.
//!
//! The command palette opens in the window that asked, over the actions alone: the app's own groups are drawn from what
//! it lends the main window each frame. Settings, About and Debug are the main window's. On Wayland no window can take
//! the focus by itself, so the window that asked says where they are.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use egui::ViewportId;
use ve_basics::Repainter;
use ve_basics::actions::{Action, Actions, Chord, Refused, Source};
use ve_native::Session;
use ve_theme::command_palette::{Anchor, CommandPalette, PaletteState};
use ve_theme::topbar::PALETTE_ACTION;

use crate::{ABOUT, DEBUG, QUIT, SETTINGS};

/// How many presses wait for the main window; more only when it hangs, and those are dropped.
const PRESSED_MAX: usize = 16;

/// The shell's keys for another OS window, from [`crate::Shell::shortcuts`]; any thread may hold one.
#[derive(Clone)]
pub struct Shortcuts(Arc<Shared>);

struct Shared {
    offer: Mutex<Offer>,
    pressed: Mutex<Vec<(&'static str, Source)>>,
    /// Wakes the main window.
    main: Repainter,
    session: Session,
}

/// The actions of no scope, as the main window last had them.
#[derive(Default)]
struct Offer {
    version: Version,
    actions: Vec<Offered>,
    /// Counts the windows that made a [`WindowShortcuts`].
    windows: u64,
}

/// Counts the changes, from 1.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Version {
    /// Of the actions and their keys.
    keys: u64,
    /// Of what is enabled and checked.
    state: u64,
}

#[derive(Clone)]
struct Offered {
    action: Action,
    keys: Vec<Chord>,
    /// Why it cannot run now.
    disabled: Option<String>,
    /// A toggle's state.
    checked: Option<bool>,
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic under one of these locks leaves whole data: nothing of the app runs under them.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shortcuts {
    pub(crate) fn new(main: Repainter, session: Session) -> Self {
        Self(Arc::new(Shared {
            offer: Mutex::default(),
            pressed: Mutex::default(),
            main,
            session,
        }))
    }

    /// Tells the other windows the `actions`, when they changed. An action of a scope is left out: its scope
    /// is a place in the main window.
    pub(crate) fn publish(&self, actions: &Actions) {
        let now = || actions.iter().filter(|a| a.action.key_scope().is_empty());
        let mut offer = lock(&self.0.offer);
        let has_keys = now().count() == offer.actions.len()
            && now()
                .zip(&offer.actions)
                .all(|(now, was)| *now.action == was.action && now.keys == was.keys);
        let has_state = has_keys
            && now().zip(&offer.actions).all(|(now, was)| {
                now.checked == was.checked && now.enabled.err() == was.disabled.as_deref()
            });
        if has_state {
            return;
        }
        offer.version.keys += u64::from(!has_keys);
        offer.version.state += 1;
        offer.actions = now()
            .map(|a| Offered {
                action: *a.action,
                keys: a.keys.to_vec(),
                disabled: a.enabled.err().map(str::to_owned),
                checked: a.checked,
            })
            .collect();
    }

    /// The actions pressed or picked in the other windows since the last call, oldest first.
    pub(crate) fn take_pressed(&self) -> Vec<(&'static str, Source)> {
        std::mem::take(&mut *lock(&self.0.pressed))
    }

    fn press(&self, id: &'static str, source: Source) {
        {
            let mut pressed = lock(&self.0.pressed);
            if pressed.len() == PRESSED_MAX {
                log::warn!("ve_shell: the main window hangs, {id} is lost on it");
                return;
            }
            pressed.push((id, source));
        }
        self.0.main.repaint_of(ViewportId::ROOT);
    }
}

/// One other window's end of [`Shortcuts`]; made and used on that window's thread.
pub struct WindowShortcuts {
    shared: Shortcuts,
    /// The [`Offer::version`] in `actions`.
    seen: Version,
    /// The shell's actions without what they do: they fire into its queue.
    actions: Actions,
    palette: PaletteState,
    /// Its number: windows that share a context have a palette each.
    window: u64,
}

impl WindowShortcuts {
    /// The end of the window of `ctx`.
    pub fn new(shared: Shortcuts, ctx: &egui::Context) -> Self {
        let actions = Actions::from_list([]);
        actions.attach(ctx);
        let window = {
            let mut offer = lock(&shared.0.offer);
            offer.windows += 1;
            offer.windows
        };
        Self {
            shared,
            seen: Version::default(),
            actions,
            palette: PaletteState::default(),
            window,
        }
    }

    /// Takes the presses of the shell's keys out of this window's input and hands them to the main window; the
    /// palette's opens it here, and it is drawn while open. Call it at the start of the window's ui, before a widget
    /// reads keys.
    /// What a focused text field or widget takes stays ([`ve_basics::actions::Focus`]), and so do Copy, Cut and Paste,
    /// which are this window's own.
    ///
    /// Returns what to tell the person: that something opened in the main window, where that one may stay behind.
    pub fn take(&mut self, ctx: &egui::Context) -> Option<String> {
        self.follow();
        for refused in self.actions.handle_input(ctx) {
            // The main window says why.
            if let Refused::Disabled { id, source, .. } = refused {
                self.shared.press(id, source);
            }
        }
        let pressed = self.hand_over(ctx);
        // A refused pick says why in the palette, which stays open.
        CommandPalette::new()
            .id_salt(("ve_shell::shortcuts", self.window))
            .actions(&mut self.actions)
            .show(ctx, &mut self.palette);
        self.hand_over(ctx).or(pressed)
    }

    /// Hands what fired to the main window, but for the palette's own action; the note of [`Self::take`].
    fn hand_over(&mut self, ctx: &egui::Context) -> Option<String> {
        let mut note = None;
        for fired in self.actions.take_fired() {
            if fired.id == PALETTE_ACTION {
                // Picked in the palette, it closed on the pick.
                if fired.source != Source::Palette {
                    self.palette.toggle(Anchor::window(ctx));
                }
                continue;
            }
            self.shared.press(fired.id, fired.source);
            if self.shared.0.session != Session::Wayland {
                continue;
            }
            note = match fired.id {
                SETTINGS | ABOUT | DEBUG => self.actions.get(fired.id).map(|a| {
                    let title = a.action.title().trim_end_matches('…');
                    format!("{title} is open in the main window")
                }),
                // Without a question the app is gone before anybody reads it.
                QUIT => Some("The main window asks before it quits".to_owned()),
                _ => note,
            };
        }
        note
    }

    /// Takes over what the main window last told.
    fn follow(&mut self) {
        let (offered, has_keys) = {
            let offer = lock(&self.shared.0.offer);
            if offer.version == self.seen {
                return;
            }
            let has_keys = offer.version.keys == self.seen.keys;
            self.seen = offer.version;
            (offer.actions.clone(), has_keys)
        };
        if !has_keys {
            self.bind(&offered);
        }
        for Offered {
            action,
            disabled,
            checked,
            ..
        } in offered
        {
            let enabled = disabled.map_or(Ok(()), |why| Err(why.into()));
            self.actions.set_enabled(action.id(), enabled);
            if let Some(on) = checked {
                self.actions.set_checked(action.id(), on);
            }
        }
    }

    fn bind(&mut self, offered: &[Offered]) {
        let mut last = std::mem::replace(
            &mut self.actions,
            Actions::from_list(offered.iter().map(|o| o.action)),
        );
        self.actions.take_held_keys(&mut last);
        // All free first, so two actions that swapped their keys do not refuse each other.
        let free = offered.iter().map(|o| (o.action.id(), Vec::new()));
        let clipboard = [egui::Key::C, egui::Key::X, egui::Key::V].map(Chord::command);
        let keys = offered.iter().map(|o| {
            let mut keys = o.keys.clone();
            keys.retain(|k| !clipboard.contains(k));
            (o.action.id(), keys)
        });
        for (id, keys) in free.chain(keys) {
            if let Err(problem) = self.actions.rebind(id, keys) {
                log::warn!("ve_shell: {id} has no key in another window: {problem}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use egui::{Context, Event, Key, Modifiers, RawInput, UserAttentionType, ViewportCommand};

    use super::*;
    use crate::{Shell, ShellOptions};

    const SAVE: &str = "test.save";
    const OFF: &str = "test.off";
    const COPY: &str = "test.copy";
    const SCOPED: &str = "test.scoped";
    const ENTER: &str = "test.enter";

    fn action(id: &'static str, keys: &'static [&'static str]) -> Action {
        Action::new(id, "Test").keys(keys)
    }

    /// The shell in its main window, and another window with a context of its own.
    struct Bench {
        main: Context,
        shell: Shell,
        other: Context,
        keys: WindowShortcuts,
        /// What the other window was last to tell the person.
        note: Option<String>,
        text: String,
    }

    impl Bench {
        fn new() -> Self {
            Self::on(Session::Other)
        }

        fn on(session: Session) -> Self {
            let (main, other) = (Context::default(), Context::default());
            let build = ve_basics::BuildInfo {
                name: "keys",
                version: "1",
                git_sha: "0",
                build_time: "",
                debug: false,
                commit_unix: None,
            };
            let resume = crate::ResumeSettings {
                hyprland: false,
                pressure: None,
                ..crate::ResumeSettings::default()
            };
            let options = ShellOptions::new("Keys", build)
                .desktop_theme(None)
                .session(session)
                .resume(resume)
                .actions([
                    action(SAVE, &["Ctrl+S"]),
                    action(OFF, &["Ctrl+O"]),
                    action(COPY, &["Ctrl+C"]),
                    action(SCOPED, &["Ctrl+E"]).scope("editor"),
                    action(ENTER, &["Enter"]),
                ]);
            let mut shell = Shell::new(&main, None, options);
            shell
                .actions_mut()
                .rebind(ABOUT, vec![Chord::key(Key::F1)])
                .expect("F1 is free");
            shell
                .actions_mut()
                .set_enabled(OFF, Err("nothing open".into()));
            let keys = WindowShortcuts::new(shell.shortcuts(), &other);
            let mut bench = Self {
                main,
                shell,
                other,
                keys,
                note: None,
                text: String::new(),
            };
            bench.draw_main();
            bench
        }

        /// A frame of the main window; the app's actions it says fired.
        fn draw_main(&mut self) -> Vec<&'static str> {
            let mut fired = Vec::new();
            let out = self.main.run_ui(RawInput::default(), |ui| {
                let shown = self.shell.show(ui, crate::Slots::new());
                fired.extend(shown.fired.iter().map(|f| f.id));
            });
            out.drop_without_applying_deltas();
            fired
        }

        /// The main window's logic alone, as while it is hidden; the commands it sent.
        fn tick_main(&mut self) -> Vec<ViewportCommand> {
            let shell = &mut self.shell;
            let mut out = self
                .main
                .run_logic(&RawInput::default(), |ctx| shell.logic(ctx));
            out.viewport_commands
                .remove(&ViewportId::ROOT)
                .unwrap_or_default()
        }

        /// A frame of the other window with a text field in it and `events`; what the window's own widgets still see.
        /// The keys go up in the frame before: egui takes a second press without that for a repeat.
        fn draw_other(&mut self, events: Vec<Event>, is_typing: bool) -> Vec<Event> {
            let seen = Rc::new(RefCell::new(Vec::new()));
            let mut released = events.clone();
            released.retain_mut(|e| match e {
                Event::Key { pressed, .. } => {
                    *pressed = false;
                    true
                }
                _ => false,
            });
            for events in [released, events] {
                let input = RawInput {
                    events,
                    ..RawInput::default()
                };
                let out = self.other.run_ui(input, |ui| {
                    let note = self.keys.take(ui.ctx());
                    self.note = note.or(self.note.take());
                    *seen.borrow_mut() = ui.input(|i| i.events.clone());
                    let field = ui.text_edit_singleline(&mut self.text);
                    if is_typing {
                        field.request_focus();
                    } else {
                        field.surrender_focus();
                    }
                });
                out.drop_without_applying_deltas();
            }
            seen.take()
        }
    }

    fn press(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn ctrl(key: Key) -> Event {
        press(key, Modifiers::CTRL | Modifiers::COMMAND)
    }

    #[test]
    fn a_key_pressed_in_another_window_runs_in_the_main_one() {
        let mut bench = Bench::new();
        assert!(bench.draw_other(vec![ctrl(Key::S)], false).is_empty());
        assert_eq!(bench.draw_main(), [SAVE]);
        assert_eq!(bench.draw_main(), [""; 0], "once");
    }

    #[test]
    fn the_app_takes_what_was_fired_while_its_main_window_is_hidden() {
        let mut bench = Bench::new();
        bench.draw_other(vec![ctrl(Key::S)], false);
        bench.tick_main();
        let taken: Vec<_> = bench.shell.take_fired().iter().map(|f| f.id).collect();
        assert_eq!(taken, [SAVE]);
        assert_eq!(bench.draw_main(), [""; 0], "it was taken");

        bench.draw_other(vec![ctrl(Key::S)], false);
        bench.tick_main();
        assert_eq!(bench.draw_main(), [SAVE], "nobody took it: the next frame");
    }

    #[test]
    fn the_palette_opens_in_the_window_that_asked_and_its_pick_runs_in_the_main_one() {
        let mut bench = Bench::new();
        bench.draw_other(vec![ctrl(Key::K)], false);
        assert!(bench.keys.palette.is_open());
        let sent = bench.tick_main();
        assert!(!bench.shell.palette_open());
        assert!(!sent.contains(&ViewportCommand::Focus), "{sent:?}");

        bench.keys.palette.set_query(SAVE);
        bench.draw_other(vec![press(Key::Enter, Modifiers::NONE)], false);
        assert!(!bench.keys.palette.is_open());
        bench.tick_main();
        let taken = bench.shell.take_fired();
        let taken: Vec<_> = taken.iter().map(|f| (f.id, f.source)).collect();
        assert_eq!(taken, [(SAVE, Source::Palette)]);

        bench.draw_other(vec![ctrl(Key::K)], false);
        bench.draw_other(vec![ctrl(Key::K)], false);
        assert!(!bench.keys.palette.is_open(), "the same key closes it");
    }

    #[test]
    fn the_palette_knows_what_is_off_and_what_is_checked() {
        let mut bench = Bench::new();
        bench.draw_other(Vec::new(), false);
        let off = |bench: &Bench| {
            let action = bench.keys.actions.get(OFF).expect("offered");
            action.enabled.err().map(str::to_owned)
        };
        assert_eq!(off(&bench).as_deref(), Some("nothing open"));
        bench.shell.actions_mut().set_enabled(OFF, Ok(()));
        bench.tick_main();
        bench.draw_other(vec![press(Key::F1, Modifiers::NONE)], false);
        assert_eq!(off(&bench), None);

        bench.tick_main();
        bench.draw_other(Vec::new(), false);
        let about = bench.keys.actions.get(ABOUT).expect("offered");
        assert_eq!(about.checked, Some(true));
    }

    #[test]
    fn about_opens_in_the_main_window_and_brings_it_forward() {
        let attention = ViewportCommand::RequestUserAttention(UserAttentionType::Critical);
        for session in [Session::Other, Session::Wayland] {
            let is_wayland = session == Session::Wayland;
            let mut bench = Bench::on(session);
            // Pressed again behind the main window: it stays open.
            for _ in 0..2 {
                bench.note = None;
                bench.draw_other(vec![press(Key::F1, Modifiers::NONE)], false);
                let said = is_wayland.then_some("About is open in the main window");
                assert_eq!(bench.note.as_deref(), said);
                let sent = bench.tick_main();
                assert!(bench.shell.state.windows.about, "the key it was rebound to");
                assert!(sent.contains(&ViewportCommand::Focus), "{sent:?}");
                // The focus asked for does nothing there.
                assert_eq!(sent.contains(&attention), is_wayland, "{sent:?}");
            }
        }
    }

    #[test]
    fn quit_says_where_the_question_is() {
        for (session, said) in [
            (Session::Other, None),
            (
                Session::Wayland,
                Some("The main window asks before it quits"),
            ),
        ] {
            let mut bench = Bench::on(session);
            bench.draw_other(vec![ctrl(Key::Q)], false);
            assert_eq!(bench.note.as_deref(), said);
        }
    }

    #[test]
    fn an_action_that_opens_nothing_leaves_the_main_window_where_it_is() {
        let mut bench = Bench::on(Session::Wayland);
        bench.draw_other(vec![ctrl(Key::S)], false);
        assert_eq!(bench.note, None);
        let sent = bench.tick_main();
        assert!(!sent.contains(&ViewportCommand::Focus), "{sent:?}");
    }

    #[test]
    fn what_a_focused_text_field_takes_stays_in_its_window() {
        let mut bench = Bench::new();
        let enter = press(Key::Enter, Modifiers::NONE);
        let seen = bench.draw_other(vec![enter.clone()], true);
        assert_eq!(seen, std::slice::from_ref(&enter));
        assert_eq!(bench.draw_main(), [""; 0]);
        assert!(bench.draw_other(vec![enter], false).is_empty());
        assert_eq!(bench.draw_main(), [ENTER], "without the focus it is taken");
    }

    #[test]
    fn the_clipboard_and_a_scope_s_keys_stay_in_their_window() {
        let mut bench = Bench::new();
        let events = vec![Event::Copy, ctrl(Key::E)];
        assert_eq!(bench.draw_other(events.clone(), false), events);
        assert_eq!(bench.draw_main(), [""; 0]);
    }

    #[test]
    fn a_disabled_action_says_why_in_the_main_window() {
        let mut bench = Bench::new();
        let before = bench.shell.messages().len();
        assert!(bench.draw_other(vec![ctrl(Key::O)], false).is_empty());
        assert_eq!(bench.draw_main(), [""; 0]);
        assert_eq!(bench.shell.messages().len(), before + 1);
    }

    #[test]
    fn swapped_keys_reach_the_other_window() {
        let mut bench = Bench::new();
        let actions = bench.shell.actions_mut();
        for (id, keys) in [
            (SAVE, vec![]),
            (ENTER, vec![Chord::command(Key::S)]),
            (SAVE, vec![Chord::key(Key::Enter)]),
        ] {
            actions.rebind(id, keys).expect("free");
        }
        bench.draw_main();
        bench.draw_other(vec![ctrl(Key::S)], false);
        assert_eq!(bench.draw_main(), [ENTER]);
    }

    #[test]
    fn a_main_window_that_hangs_gets_a_bounded_number_of_presses() {
        let shared = Shortcuts::new(Repainter::new(Context::default()), Session::Other);
        for _ in 0..PRESSED_MAX + 5 {
            shared.press(SAVE, Source::Key);
        }
        assert_eq!(shared.take_pressed().len(), PRESSED_MAX);
    }
}
