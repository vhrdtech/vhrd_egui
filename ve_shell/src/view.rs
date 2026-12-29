//! *View → Scale* and the scroll speeds (CHR-24, CHR-25): the UI scale as egui's zoom factor, stepped by the
//! shell's actions, and the trackpad's and the mouse wheel's speed applied to egui's input by a plugin.
//!
//! The shell owns the zoom factor: it turns egui's own Ctrl+Plus, Ctrl+Minus and Ctrl+0 off
//! (`egui::Options::zoom_with_keyboard`), so those keys reach the shell's actions and the scale is saved with
//! the shell's state, not in egui's memory.
//!
//! egui takes a trackpad's smooth scroll as points one for one: winit hands over the compositor's surface pixels
//! (on Wayland `wl_pointer.axis`), egui-winit divides them by the pixels per point, and egui scrolls by that
//! much. GTK 4 scrolls 2.5 times that (`MAGIC_SCROLL_FACTOR` in `gtkscrolledwindow.c`) and keeps going after
//! the fingers lift, so an egui app feels slow beside it. [`ScrollSpeed::trackpad`] multiplies the trackpad's
//! deltas (`egui::MouseWheelUnit::Point`), [`ScrollSpeed::wheel`] the wheel's (`Line`, egui's 40 points a
//! notch), before egui reads them.

use egui::{Event, MouseWheelUnit, RawInput};
use serde::{Deserialize, Serialize};
use ve_basics::actions::Action;

/// *View → Scale → Zoom in*: the next larger scale step.
pub const ZOOM_IN: &str = "view.zoom_in";
/// *View → Scale → Zoom out*: the next smaller scale step.
pub const ZOOM_OUT: &str = "view.zoom_out";
/// *View → Scale → Actual size*: back to [`SCALE_DEFAULT`].
pub const ZOOM_RESET: &str = "view.zoom_reset";

/// The scales the menu, the keys and the Settings window step through, smallest first. The zoom entries'
/// reasons in `sync_actions` name the ends.
pub const SCALE_STEPS: [f32; 8] = [0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
/// The scale of a first start and of *Actual size*.
pub const SCALE_DEFAULT: f32 = 1.0;
/// The trackpad's speed of a first start: GTK 4's factor for smooth scrolling on Wayland.
pub const TRACKPAD_SPEED_DEFAULT: f32 = 2.5;
/// The wheel's speed of a first start: egui's 40 points a notch as they are.
pub const WHEEL_SPEED_DEFAULT: f32 = 1.0;
/// The smallest scroll speed the Settings window takes, for either device.
pub const SCROLL_SPEED_MIN: f32 = 0.25;
/// The largest scroll speed the Settings window takes, for either device.
pub const SCROLL_SPEED_MAX: f32 = 8.0;

/// The ids of the step entries, as [`SCALE_STEPS`].
const STEP_IDS: [&str; 8] = [
    "view.scale_75",
    "view.scale_90",
    "view.scale_100",
    "view.scale_110",
    "view.scale_125",
    "view.scale_150",
    "view.scale_175",
    "view.scale_200",
];
/// The step entries' titles and the Settings window's labels, as [`SCALE_STEPS`].
const STEP_TITLES: [&str; 8] = [
    "75 %", "90 %", "100 %", "110 %", "125 %", "150 %", "175 %", "200 %",
];

/// The submenu the scale entries sit in.
const SCALE_MENU: &str = "View/Scale";

/// What the shell saves of the view: the scale and the scroll speeds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    /// The UI scale, egui's zoom factor: one of [`SCALE_STEPS`].
    pub scale: f32,
    /// How far a trackpad and a mouse wheel scroll.
    pub scroll: ScrollSpeed,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            scale: SCALE_DEFAULT,
            scroll: ScrollSpeed::default(),
        }
    }
}

impl ViewSettings {
    /// The settings with every value a saved file could have broken put back to its default: a scale that is
    /// not a step, a speed outside [`SCROLL_SPEED_MIN`] to [`SCROLL_SPEED_MAX`]. Logs each one.
    pub(crate) fn checked(self) -> Self {
        let d = Self::default();
        let scale = if step_of(self.scale).is_some() {
            self.scale
        } else {
            log::info!(
                "ve_shell: saved scale {} is not a step, using {}",
                self.scale,
                d.scale
            );
            d.scale
        };
        Self {
            scale,
            scroll: ScrollSpeed {
                trackpad: checked_speed("trackpad", self.scroll.trackpad, d.scroll.trackpad),
                wheel: checked_speed("wheel", self.scroll.wheel, d.scroll.wheel),
            },
        }
    }
}

/// How far a trackpad and a mouse wheel scroll, as multiples of what egui does by itself.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScrollSpeed {
    /// Times the trackpad's smooth scroll (egui's `MouseWheelUnit::Point`).
    pub trackpad: f32,
    /// Times the mouse wheel's notches (egui's `MouseWheelUnit::Line`, 40 points each).
    pub wheel: f32,
}

impl Default for ScrollSpeed {
    fn default() -> Self {
        Self {
            trackpad: TRACKPAD_SPEED_DEFAULT,
            wheel: WHEEL_SPEED_DEFAULT,
        }
    }
}

impl ScrollSpeed {
    /// Multiplies the scroll events of `input` by the speeds: points by [`Self::trackpad`], lines by
    /// [`Self::wheel`]. Pages stay as they are.
    pub fn apply(&self, input: &mut RawInput) {
        for event in &mut input.events {
            if let Event::MouseWheel { unit, delta, .. } = event {
                match unit {
                    MouseWheelUnit::Point => *delta *= self.trackpad,
                    MouseWheelUnit::Line => *delta *= self.wheel,
                    MouseWheelUnit::Page => {}
                }
            }
        }
    }
}

fn checked_speed(name: &str, speed: f32, default: f32) -> f32 {
    if (SCROLL_SPEED_MIN..=SCROLL_SPEED_MAX).contains(&speed) {
        speed
    } else {
        log::info!("ve_shell: saved {name} scroll speed {speed} is out of range, using {default}");
        default
    }
}

/// The index of `scale` in [`SCALE_STEPS`].
fn step_of(scale: f32) -> Option<usize> {
    SCALE_STEPS.iter().position(|s| (s - scale).abs() < 1e-4)
}

/// The step after `scale` (`up`) or before it, from any scale, also one between steps; `None` past the ends.
pub(crate) fn next_step(scale: f32, up: bool) -> Option<f32> {
    if up {
        SCALE_STEPS.iter().copied().find(|s| *s > scale + 1e-4)
    } else {
        SCALE_STEPS
            .iter()
            .rev()
            .copied()
            .find(|s| *s < scale - 1e-4)
    }
}

/// The scale a step entry sets, by its action id.
pub(crate) fn step_action(id: &str) -> Option<f32> {
    STEP_IDS
        .iter()
        .position(|s| *s == id)
        .map(|i| SCALE_STEPS[i])
}

/// The scale as the menu and the Settings window write it: `125 %`.
pub fn scale_label(scale: f32) -> String {
    match step_of(scale) {
        Some(i) => STEP_TITLES[i].to_owned(),
        None => format!("{:.0} %", scale * 100.0),
    }
}

/// The steps with their labels, for the Settings window.
pub(crate) fn steps() -> impl Iterator<Item = (f32, &'static str)> {
    SCALE_STEPS.into_iter().zip(STEP_TITLES)
}

/// The scale's actions: zoom in, out, actual size, then one entry per step, checked at the current scale.
pub(crate) fn actions() -> Vec<Action> {
    let mut list = vec![
        Action::new(ZOOM_IN, "Zoom in")
            .group(SCALE_MENU)
            .order(10)
            .keys(&["Ctrl++", "Ctrl+="])
            .repeats()
            .help("Make the whole UI one scale step larger, up to 200 %"),
        Action::new(ZOOM_OUT, "Zoom out")
            .group(SCALE_MENU)
            .order(20)
            .keys(&["Ctrl+-"])
            .repeats()
            .help("Make the whole UI one scale step smaller, down to 75 %"),
        Action::new(ZOOM_RESET, "Actual size")
            .group(SCALE_MENU)
            .order(30)
            .keys(&["Ctrl+0"])
            .help("Back to 100 %"),
    ];
    for (i, (id, title)) in STEP_IDS.into_iter().zip(STEP_TITLES).enumerate() {
        let order = 40 + i32::try_from(i).expect("eight steps fit an i32");
        list.push(
            Action::new(id, title)
                .group(SCALE_MENU)
                .order(order)
                .toggle()
                .help("Scale the whole UI to this size; checked at the current scale"),
        );
    }
    list
}

/// The step entries' checks and the zoom entries' enabled state at `scale`.
pub(crate) fn sync_actions(actions: &mut ve_basics::actions::Actions, scale: f32) {
    let current = step_of(scale);
    for (i, id) in STEP_IDS.into_iter().enumerate() {
        actions.set_checked(id, current == Some(i));
    }
    let reason = |free: bool, why: &'static str| if free { Ok(()) } else { Err(why.into()) };
    actions.set_enabled(
        ZOOM_IN,
        reason(
            next_step(scale, true).is_some(),
            "Already at the largest scale, 200 %",
        ),
    );
    actions.set_enabled(
        ZOOM_OUT,
        reason(
            next_step(scale, false).is_some(),
            "Already at the smallest scale, 75 %",
        ),
    );
    actions.set_enabled(
        ZOOM_RESET,
        reason((scale - SCALE_DEFAULT).abs() > 1e-4, "Already at 100 %"),
    );
}

/// Applies the scale to egui and turns egui's own zoom keys off: once at start and whenever it changes.
pub(crate) fn apply_scale(ctx: &egui::Context, scale: f32) {
    if ctx.options(|o| o.zoom_with_keyboard) {
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
    }
    if (ctx.zoom_factor() - scale).abs() > 1e-4 {
        ctx.set_zoom_factor(scale);
    }
}

/// The plugin that applies the scroll speeds to every frame's input, before egui reads it.
pub(crate) struct ScrollPlugin {
    pub(crate) speed: ScrollSpeed,
}

impl egui::Plugin for ScrollPlugin {
    fn debug_name(&self) -> &'static str {
        "ve_shell::ScrollPlugin"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut RawInput) {
        self.speed.apply(input);
    }
}

/// Installs the plugin on `ctx` (once per context) with `speed`, or gives it the new `speed`.
pub(crate) fn set_scroll_speed(ctx: &egui::Context, speed: ScrollSpeed) {
    if ctx
        .with_plugin(|p: &mut ScrollPlugin| p.speed = speed)
        .is_none()
    {
        ctx.add_plugin(ScrollPlugin { speed });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_walk_up_and_down_from_any_scale() {
        assert_eq!(next_step(1.0, true), Some(1.1));
        assert_eq!(next_step(1.0, false), Some(0.9));
        assert_eq!(next_step(2.0, true), None);
        assert_eq!(next_step(0.75, false), None);
        assert_eq!(next_step(1.3, true), Some(1.5), "between steps, up");
        assert_eq!(next_step(1.3, false), Some(1.25), "between steps, down");
        assert_eq!(next_step(0.5, true), Some(0.75), "below the smallest");
    }

    /// `sync_actions` names the ends in its fixed reasons.
    #[test]
    fn the_ends_are_75_and_200_percent() {
        assert_eq!(scale_label(SCALE_STEPS[0]), "75 %");
        assert_eq!(scale_label(SCALE_STEPS[SCALE_STEPS.len() - 1]), "200 %");
    }

    #[test]
    fn ids_titles_and_steps_line_up() {
        for (i, s) in SCALE_STEPS.into_iter().enumerate() {
            assert_eq!(step_action(STEP_IDS[i]), Some(s));
            assert_eq!(scale_label(s), STEP_TITLES[i]);
        }
        assert_eq!(scale_label(1.3), "130 %");
    }

    #[test]
    fn broken_saved_values_fall_back_to_their_defaults() {
        let broken = ViewSettings {
            scale: f32::NAN,
            scroll: ScrollSpeed {
                trackpad: 100.0,
                wheel: 0.0,
            },
        };
        assert_eq!(broken.checked(), ViewSettings::default());
        let fine = ViewSettings {
            scale: 1.5,
            scroll: ScrollSpeed {
                trackpad: 3.0,
                wheel: 2.0,
            },
        };
        assert_eq!(fine.checked(), fine);
    }

    #[test]
    fn points_scale_by_the_trackpad_lines_by_the_wheel_pages_not_at_all() {
        let wheel = |unit| Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit,
            delta: egui::vec2(0.0, 2.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        };
        let mut input = RawInput {
            events: vec![
                wheel(MouseWheelUnit::Point),
                wheel(MouseWheelUnit::Line),
                wheel(MouseWheelUnit::Page),
            ],
            ..RawInput::default()
        };
        ScrollSpeed {
            trackpad: 3.0,
            wheel: 0.5,
        }
        .apply(&mut input);
        let ys: Vec<f32> = input
            .events
            .iter()
            .filter_map(|e| match e {
                Event::MouseWheel { delta, .. } => Some(delta.y),
                _ => None,
            })
            .collect();
        assert_eq!(ys, [6.0, 1.0, 2.0]);
    }
}
