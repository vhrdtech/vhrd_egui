//! Key presses to actions: who keeps a press, matching it, firing outside egui's locks.

use super::grab::{self, KeyGrab};
use super::held::Way;
use super::{Actions, Chord, Platform, Refused, Source};
use egui::{Context, Event, FullOutput, Key, RawInput, Ui};

/// Largest pasted text an action receives; a larger paste is refused with [`Refused::PasteTooLarge`].
pub const PASTED_BYTES_MAX: usize = 1024 * 1024;

/// What has the keyboard, which decides the presses left to it (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// Nothing: every bound chord goes to its action.
    None,
    /// A widget that is no text edit (a button, a slider), or an open popup or menu: it keeps Enter, Space,
    /// Escape, Tab and the arrows.
    Widget,
    /// A text edit: it keeps typing, its editing chords, Copy, Cut and Paste, and on macOS Option chords.
    TextEdit,
    /// A widget that declared a [`KeyGrab`], with no popup, menu or dialog over it: it keeps what the grab says.
    Grab(KeyGrab),
}

impl Focus {
    /// What has the keyboard in `ctx` now. Inside a frame this is after egui handled the frame's input, which
    /// already dropped a focus on Escape; [`Focus::before_input`] is what had it when the keys were pressed.
    pub fn of(ctx: &Context) -> Self {
        if ctx.text_edit_focused() {
            Self::TextEdit
        } else if let Some(grab) = grab::in_force(ctx, ctx.viewport_id()) {
            Self::Grab(grab)
        } else if ctx.memory(|m| m.focused().is_some()) || egui::Popup::is_any_open(ctx) {
            Self::Widget
        } else {
            Self::None
        }
    }

    /// What had the keyboard when this frame's keys were pressed: recorded just before egui handled the
    /// input, once [`Actions::attach`] has installed the recorder. `None` before that.
    pub fn before_input(ctx: &Context) -> Option<Self> {
        grab::with_window(ctx, ctx.viewport_id(), |window| window.before_input)
    }

    /// Whether this focus keeps the chord from the actions.
    pub fn keeps(self, chord: Chord, platform: Platform) -> bool {
        match self {
            Self::None => false,
            Self::Widget => chord.is_navigation(),
            Self::TextEdit => {
                chord.is_navigation()
                    || chord.is_typing()
                    || chord.is_text_editing()
                    || (platform == Platform::Mac && chord.alt && !chord.command)
            }
            Self::Grab(grab) => grab.keeps(chord, platform),
        }
    }
}

/// Records [`Focus::of`] before egui handles each frame's input, where Escape and Tab still find the focus
/// they act on; a window that is drawn inside the frame of another one goes by the end of its last pass.
struct FocusRecorder;

impl egui::Plugin for FocusRecorder {
    fn debug_name(&self) -> &'static str {
        "ve_basics::actions focus"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        // egui turns to the window of `input` only after this.
        let now = (ctx.viewport_id() == input.viewport_id)
            .then(|| (Focus::of(ctx), egui::Popup::is_any_open(ctx)));
        grab::with_window(ctx, input.viewport_id, |window| {
            if let Some((focus, is_popup_open)) = now {
                window.before_input = Some(focus);
                window.was_popup_open = is_popup_open;
            } else {
                window.before_input = window.after_pass;
            }
            window.forget_declared();
        });
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        // egui's own shortcuts come after this, and Ctrl+Q would close the window.
        if let Some(Focus::Grab(grab)) = Focus::before_input(ctx) {
            let platform = Platform::of(ctx);
            ctx.input_mut(|i| i.events.retain(|e| !is_kept_press(e, grab, platform)));
        }
        let focus = Focus::of(ctx);
        let is_popup_open = egui::Popup::is_any_open(ctx);
        grab::with_window(ctx, ctx.viewport_id(), |window| {
            window.after_pass = Some(focus);
            window.was_popup_open = is_popup_open;
        });
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut FullOutput) {
        grab::retain_windows(ctx, |window| output.viewport_output.contains_key(window));
    }
}

/// Installs the recorder on `ctx`; again is harmless.
pub(super) fn attach(ctx: &Context) {
    ctx.add_plugin(FocusRecorder);
}

fn is_kept_press(event: &Event, grab: KeyGrab, platform: Platform) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => Chord::of_press(*key, *modifiers, platform)
            .is_none_or(|chord| grab.keeps(chord, platform)),
        _ => false,
    }
}

/// A press taken for an action, fired after the input is released.
struct Press {
    entry: usize,
    pasted: Option<String>,
}

impl Actions {
    /// Install the focus recorder on `ctx` (once; again is harmless), so key presses go by the focus that held
    /// when they were pressed. Call it at start; [`Actions::handle_input`] calls it too, so only the first
    /// frame goes by the focus after egui's own handling.
    pub fn attach(&self, ctx: &Context) {
        attach(ctx);
    }

    /// Dispatch this frame's key presses: each press of a bound chord, and the platform's Copy, Cut and Paste
    /// when no text edit has focus, is taken out of the input (so widgets do not see it, nor the text it would
    /// type) and fires its action. What the focus keeps stays (see [`Focus`]). The repeats and the release of a
    /// key go the way of its press, also when the focus moved since. Call it at the start of the frame, before any
    /// widget reads keys. Handlers run after egui's input is released. Returns the presses
    /// refused: their action disabled, or a paste over [`PASTED_BYTES_MAX`].
    pub fn handle_input(&mut self, ctx: &Context) -> Vec<Refused> {
        let platform = Platform::of(ctx);
        let focus = Focus::before_input(ctx).unwrap_or_else(|| {
            self.attach(ctx);
            Focus::of(ctx)
        });
        let presses = ctx.input_mut(|i| {
            let presses = self.take_presses(&mut i.events, platform, focus);
            self.held.modifiers = i.modifiers;
            presses
        });
        self.fire_presses(presses)
    }

    /// [`Actions::handle_input`] on a list of events.
    pub fn handle_events(
        &mut self,
        events: &mut Vec<Event>,
        platform: Platform,
        focus: Focus,
    ) -> Vec<Refused> {
        let presses = self.take_presses(events, platform, focus);
        self.fire_presses(presses)
    }

    fn fire_presses(&mut self, presses: Vec<Result<Press, Refused>>) -> Vec<Refused> {
        presses
            .into_iter()
            .filter_map(|p| match p {
                Ok(p) => self.fire(p.entry, Source::Key, p.pasted).err(),
                Err(refused) => Some(refused),
            })
            .collect()
    }

    /// Takes over the keys that are down from `last`, whose place this registry takes in the same window: their
    /// releases go the way of their presses still.
    pub fn take_held_keys(&mut self, last: &mut Self) {
        self.held = std::mem::take(&mut last.held);
    }

    fn take_presses(
        &mut self,
        events: &mut Vec<Event>,
        platform: Platform,
        focus: Focus,
    ) -> Vec<Result<Press, Refused>> {
        let mut presses = Vec::new();
        let mut kept = Vec::with_capacity(events.len());
        let mut drop_text = false;
        for event in events.drain(..) {
            let after_taken_press = std::mem::take(&mut drop_text);
            if matches!(event, Event::Text(_)) && after_taken_press {
                continue;
            }
            self.held.follow(&event);
            let taken = match self.step_of(&event, platform, focus) {
                Step::Keep => {
                    kept.push(event);
                    continue;
                }
                Step::Drop => None,
                Step::Fire(entry) => Some(entry),
            };
            drop_text = matches!(event, Event::Key { pressed: true, .. });
            let Some(entry) = taken else {
                continue;
            };
            let pasted = match event {
                Event::Paste(text) if text.len() > PASTED_BYTES_MAX => {
                    presses.push(Err(Refused::PasteTooLarge {
                        id: self.entries[entry].action.id,
                        size_bytes: text.len(),
                    }));
                    continue;
                }
                Event::Paste(text) => Some(text),
                _ => None,
            };
            presses.push(Ok(Press { entry, pasted }));
        }
        *events = kept;
        presses
    }

    /// What happens to an event, noting who gets a press.
    fn step_of(&mut self, event: &Event, platform: Platform, focus: Focus) -> Step {
        let stroke = match *event {
            Event::Copy => self.clipboard_stroke(Key::C, platform, focus),
            Event::Cut => self.clipboard_stroke(Key::X, platform, focus),
            Event::Paste(_) => self.clipboard_stroke(Key::V, platform, focus),
            Event::Key {
                key,
                physical_key,
                pressed: false,
                ..
            } => {
                return match self.held.release(key, physical_key) {
                    Some(Way::App(..)) => Step::Drop,
                    Some(Way::Widget) | None => Step::Keep,
                };
            }
            Event::Key {
                key,
                physical_key,
                repeat,
                modifiers,
                ..
            } => Stroke {
                chord: Chord::of_press(key, modifiers, platform),
                place: physical_key.unwrap_or(key),
                is_repeat: repeat,
                is_clipboard: false,
            },
            _ => return Step::Keep,
        };
        if stroke.is_repeat
            && let Some(way) = self.held.way(stroke.place)
        {
            return match way {
                Way::Widget => Step::Keep,
                Way::App(id, chord) if stroke.chord == Some(chord) => self
                    .index(id)
                    .filter(|&entry| self.entries[entry].action.repeats)
                    .map_or(Step::Drop, Step::Fire),
                Way::App(..) => Step::Drop,
            };
        }
        let reached = stroke
            .chord
            .and_then(|chord| Some((chord, self.reached(chord, &stroke, platform, focus)?)));
        let Some((chord, entry)) = reached else {
            self.held.press(stroke.place, Way::Widget);
            return Step::Keep;
        };
        let action = &self.entries[entry].action;
        self.held.press(stroke.place, Way::App(action.id, chord));
        if stroke.is_repeat && !action.repeats {
            Step::Drop
        } else {
            Step::Fire(entry)
        }
    }

    /// The platform's Copy, Cut or Paste as a press of `key` with the command key. A grab tells Ctrl+C from Ctrl+Shift+C,
    /// so for it the modifiers held count.
    fn clipboard_stroke(&self, key: Key, platform: Platform, focus: Focus) -> Stroke {
        let chord = match focus {
            Focus::Grab(_) => Chord::of_press(key, self.held.modifiers, platform),
            _ => Some(Chord::command(key)),
        };
        Stroke {
            chord,
            place: key,
            is_repeat: false,
            is_clipboard: true,
        }
    }

    /// The action a press reaches past the focus. From a grab, a chord with Ctrl and Shift that is bound to nothing
    /// reaches the action of the chord without Shift, which the grab keeps.
    fn reached(
        &self,
        chord: Chord,
        stroke: &Stroke,
        platform: Platform,
        focus: Focus,
    ) -> Option<usize> {
        if (stroke.is_clipboard && focus == Focus::TextEdit) || focus.keeps(chord, platform) {
            return None;
        }
        let at_place = (chord.shift && chord.is_symbol() && is_digit_or_symbol(stroke.place))
            .then_some(Chord {
                key: stroke.place,
                ..chord
            });
        let bound = self
            .lookup(chord)
            .or_else(|| at_place.and_then(|chord| self.find_bound(chord)));
        let Focus::Grab(grab) = focus else {
            return bound;
        };
        bound.or_else(|| {
            [Some(chord), at_place]
                .into_iter()
                .flatten()
                .filter(|chord| chord.command && chord.shift)
                .map(without_shift)
                .filter(|&chord| grab.keeps(chord, platform))
                .find_map(|chord| self.find_bound(chord))
        })
    }

    /// The action a press of `chord` reaches: the innermost active scope first, then global; punctuation also
    /// without the Shift its layout needed to type it.
    fn lookup(&self, chord: Chord) -> Option<usize> {
        self.find_bound(chord).or_else(|| {
            (chord.shift && chord.is_symbol())
                .then(|| self.find_bound(without_shift(chord)))
                .flatten()
        })
    }

    fn find_bound(&self, chord: Chord) -> Option<usize> {
        let mut scopes = self.scopes.iter().copied().chain([""]);
        scopes.find_map(|scope| self.holder(scope, chord))
    }
}

/// What happens to an event.
enum Step {
    /// It stays for the widgets.
    Keep,
    /// It is an action's, which does not fire for it.
    Drop,
    /// It fires the action with this index.
    Fire(usize),
}

/// A press: of a key, or the platform's Copy, Cut or Paste.
struct Stroke {
    /// `None` with a modifier that no chord uses.
    chord: Option<Chord>,
    /// The key by its place on the keyboard, where that is known.
    place: Key,
    is_repeat: bool,
    is_clipboard: bool,
}

fn without_shift(chord: Chord) -> Chord {
    Chord {
        shift: false,
        ..chord
    }
}

/// Whether Shift turns the key into another symbol: a press of Shift and 1 arrives as `!` on a US keyboard.
fn is_digit_or_symbol(key: Key) -> bool {
    let is_digit = matches!(key.name().as_bytes(), [b'0'..=b'9']);
    is_digit || Chord::key(key).is_symbol()
}
