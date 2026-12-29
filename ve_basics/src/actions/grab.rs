//! A focused widget that keeps nearly every key, such as one that hands them to a program (CHR-69).

use super::{Chord, Focus, Platform};
use egui::{Context, Id, LayerId, Response, ViewportId};
use std::collections::HashMap;

/// The chords a focused widget keeps from the actions: every one but those with Ctrl and Shift (on macOS those with
/// ⌘), so the keyboard always gets out, and the few of those that the widget uses itself.
///
/// The widget declares it with [`KeyGrab::declare`] in each frame it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyGrab {
    own: &'static [Chord],
}

impl KeyGrab {
    /// A grab that also keeps the chords `own`, for a widget that has a use for them.
    pub const fn new(own: &'static [Chord]) -> Self {
        Self { own }
    }

    /// Whether the widget keeps `chord` from the actions.
    pub fn keeps(self, chord: Chord, platform: Platform) -> bool {
        let is_for_app = match platform {
            Platform::Mac => chord.command,
            Platform::Other => chord.command && chord.shift,
        };
        !is_for_app || self.own.contains(&chord)
    }

    /// Declares the grab for the widget of `response`: it holds for the next frame's keys if the widget has the focus
    /// then and nothing covers it. Call it in every frame, focused or not; a widget that stops keeps nothing more.
    pub fn declare(self, response: &Response) {
        let ctx = &response.ctx;
        if Focus::before_input(ctx).is_none() {
            super::input::attach(ctx);
        }
        let grab = Declared {
            widget: response.id,
            layer: response.layer_id,
            grab: self,
        };
        with_window(ctx, ctx.viewport_id(), |window| window.declared.push(grab));
    }
}

/// Whether the keys of this frame are not for the widget of `response`, though it has the focus: a popup, a menu or a
/// dialog above it is open, or was when they were pressed.
pub fn is_covered(response: &Response) -> bool {
    let ctx = &response.ctx;
    let was_popup_open = with_window(ctx, ctx.viewport_id(), |window| window.was_popup_open);
    was_popup_open || is_covered_now(ctx, response.layer_id)
}

/// Whether the widget that had the focus when this frame's keys were pressed keeps `chord` by a [`KeyGrab`]: then code
/// that reads its keys without [`super::Actions`] leaves them.
pub fn is_grabbed(ctx: &Context, chord: Chord) -> bool {
    match Focus::before_input(ctx) {
        Some(Focus::Grab(grab)) => grab.keeps(chord, Platform::of(ctx)),
        _ => false,
    }
}

fn is_covered_now(ctx: &Context, layer: LayerId) -> bool {
    egui::Popup::is_any_open(ctx) || !ctx.memory(|m| m.is_above_modal_layer(layer))
}

/// The grab in force in the window that is drawn: declared by the widget with the focus, which nothing covers.
pub(super) fn in_force(ctx: &Context, window: ViewportId) -> Option<KeyGrab> {
    let focused = ctx.memory(|m| m.focused())?;
    let declared = with_window(ctx, window, |window| {
        let mut declared = window.declared.iter();
        declared.find(|d| d.widget == focused).copied()
    })?;
    (!is_covered_now(ctx, declared.layer)).then_some(declared.grab)
}

#[derive(Clone, Copy, Debug)]
struct Declared {
    widget: Id,
    layer: LayerId,
    grab: KeyGrab,
}

/// What is known of the keyboard in one window of the context.
#[derive(Clone, Debug, Default)]
pub(super) struct WindowFocus {
    /// What had the keyboard when the frame's keys were pressed.
    pub(super) before_input: Option<Focus>,
    /// What had it at the end of the last pass.
    pub(super) after_pass: Option<Focus>,
    /// A popup was open when the frame's keys were pressed.
    pub(super) was_popup_open: bool,
    /// The grabs declared since the last pass began.
    declared: Vec<Declared>,
}

impl WindowFocus {
    /// The grabs of the last pass end.
    pub(super) fn forget_declared(&mut self) {
        self.declared.clear();
    }
}

/// The windows of a context, each with its own focus.
type Windows = HashMap<ViewportId, WindowFocus>;

fn windows_id() -> Id {
    Id::unique("ve_basics::actions::window_focus")
}

pub(super) fn with_window<R>(
    ctx: &Context,
    window: ViewportId,
    read: impl FnOnce(&mut WindowFocus) -> R,
) -> R {
    ctx.data_mut(|d| {
        let windows = d.get_temp_mut_or_default::<Windows>(windows_id());
        read(windows.entry(window).or_default())
    })
}

/// Forgets the windows that are gone.
pub(super) fn retain_windows(ctx: &Context, is_open: impl Fn(&ViewportId) -> bool) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Windows>(windows_id())
            .retain(|window, _| is_open(window));
    });
}
