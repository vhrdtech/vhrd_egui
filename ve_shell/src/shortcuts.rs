//! The shell's keys in the app's other OS windows (WID-24): a window with a context of its own takes the presses of
//! the shell's actions out of its input and leaves them here; the main window runs them, also while it is hidden.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use egui::ViewportId;
use ve_basics::Repainter;
use ve_basics::actions::{Action, Actions, Chord};

/// How many presses wait for the main window; more only when it hangs, and those are dropped.
const PRESSED_MAX: usize = 16;

/// The shell's keys for another OS window, from [`crate::Shell::shortcuts`]; any thread may hold one.
#[derive(Clone)]
pub struct Shortcuts(Arc<Shared>);

struct Shared {
    offer: Mutex<Offer>,
    pressed: Mutex<Vec<&'static str>>,
    /// Wakes the main window.
    main: Repainter,
}

/// The actions with keys in every scope, as the main window last had them.
#[derive(Default)]
struct Offer {
    /// Counts the changes, from 1.
    version: u64,
    bound: Vec<(Action, Vec<Chord>)>,
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic under one of these locks leaves whole data: nothing of the app runs under them.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shortcuts {
    pub(crate) fn new(main: Repainter) -> Self {
        Self(Arc::new(Shared {
            offer: Mutex::default(),
            pressed: Mutex::default(),
            main,
        }))
    }

    /// Tells the other windows the keys of `actions`, when they changed. An action of a scope is left out: its scope
    /// is a place in the main window.
    pub(crate) fn publish(&self, actions: &Actions) {
        let bound = || {
            actions
                .iter()
                .filter(|a| a.action.key_scope().is_empty() && !a.keys.is_empty())
        };
        let mut offer = lock(&self.0.offer);
        let is_same = bound().count() == offer.bound.len()
            && bound()
                .zip(&offer.bound)
                .all(|(now, (action, keys))| now.action == action && now.keys == keys);
        if !is_same {
            offer.bound = bound().map(|a| (*a.action, a.keys.to_vec())).collect();
            offer.version += 1;
        }
    }

    /// The actions pressed in the other windows since the last call, oldest first.
    pub(crate) fn take_pressed(&self) -> Vec<&'static str> {
        std::mem::take(&mut *lock(&self.0.pressed))
    }

    fn press(&self, id: &'static str) {
        {
            let mut pressed = lock(&self.0.pressed);
            if pressed.len() == PRESSED_MAX {
                log::warn!("ve_shell: the main window hangs, {id} is lost on it");
                return;
            }
            pressed.push(id);
        }
        self.0.main.repaint_of(ViewportId::ROOT);
    }
}

/// One other window's end of [`Shortcuts`]; made and used on that window's thread.
pub struct WindowShortcuts {
    shared: Shortcuts,
    /// The [`Offer::version`] in `actions`.
    seen: u64,
    /// The shell's actions with their keys alone: they fire into its queue.
    actions: Actions,
}

impl WindowShortcuts {
    /// The end of the window of `ctx`.
    pub fn new(shared: Shortcuts, ctx: &egui::Context) -> Self {
        let actions = Actions::from_list([]);
        actions.attach(ctx);
        Self {
            shared,
            seen: 0,
            actions,
        }
    }

    /// Takes the presses of the shell's keys out of this window's input and hands them to the main window. Call it at
    /// the start of the window's ui, before a widget reads keys. What a focused text field or widget takes stays
    /// ([`ve_basics::actions::Focus`]), and so do Copy, Cut and Paste, which are this window's own.
    pub fn take(&mut self, ctx: &egui::Context) {
        self.follow();
        // Only a paste is refused here, and none is taken.
        let _refused = self.actions.handle_input(ctx);
        for fired in self.actions.take_fired() {
            self.shared.press(fired.id);
        }
    }

    /// Binds what the main window last told.
    fn follow(&mut self) {
        let bound = {
            let offer = lock(&self.shared.0.offer);
            if offer.version == self.seen {
                return;
            }
            self.seen = offer.version;
            offer.bound.clone()
        };
        self.actions = Actions::from_list(bound.iter().map(|(action, _)| *action));
        // All free first, so two actions that swapped their keys do not refuse each other.
        let free = bound.iter().map(|(action, _)| (action.id(), Vec::new()));
        let clipboard = [egui::Key::C, egui::Key::X, egui::Key::V].map(Chord::command);
        let keys = bound.iter().map(|(action, keys)| {
            let mut keys = keys.clone();
            keys.retain(|k| !clipboard.contains(k));
            (action.id(), keys)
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

    use egui::{Context, Event, Key, Modifiers, RawInput, ViewportCommand};
    use ve_theme::topbar::PALETTE_ACTION;

    use super::*;
    use crate::{ABOUT, Shell, ShellOptions};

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
        text: String,
    }

    impl Bench {
        fn new() -> Self {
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
                .session(ve_native::Session::Other)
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
                    self.keys.take(ui.ctx());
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
    fn palette_and_about_open_in_the_main_window_and_bring_it_forward() {
        let mut bench = Bench::new();
        bench.draw_other(vec![ctrl(Key::K)], false);
        assert!(!bench.shell.palette_open());
        let sent = bench.tick_main();
        assert!(bench.shell.palette_open(), "{PALETTE_ACTION}");
        assert!(sent.contains(&ViewportCommand::Focus), "{sent:?}");
        // Pressed again behind the main window: it stays open.
        bench.draw_other(vec![ctrl(Key::K)], false);
        let sent = bench.tick_main();
        assert!(bench.shell.palette_open());
        assert!(sent.contains(&ViewportCommand::Focus), "{sent:?}");

        bench.draw_other(vec![press(Key::F1, Modifiers::NONE)], false);
        let sent = bench.tick_main();
        assert!(bench.shell.state.windows.about, "the key it was rebound to");
        assert!(sent.contains(&ViewportCommand::Focus), "{sent:?}");

        bench.draw_other(vec![ctrl(Key::S)], false);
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
        let shared = Shortcuts::new(Repainter::new(Context::default()));
        for _ in 0..PRESSED_MAX + 5 {
            shared.press(SAVE);
        }
        assert_eq!(shared.take_pressed().len(), PRESSED_MAX);
    }
}
