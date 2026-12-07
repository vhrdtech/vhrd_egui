//! The Settings window's *Coming back* category (CHR-32): the person's choices over the app's
//! [`ResumeSettings`], saved with the shell's state.

use std::ops::RangeInclusive;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ve_os::PrefetchSettings;
use ve_theme::props::{ScalarField, Segmented};
use ve_theme::settings::{Setting, SettingsUi};

use super::ResumeSettings;

/// The frame budgets a person may pick, ms.
const BUDGET_MS: RangeInclusive<f32> = 16.0..=2000.0;
/// The longest warmings a person may pick, s.
const WARM_MAX_S: RangeInclusive<f32> = 0.5..=30.0;
/// Why the budget row is off.
const BUDGET_OFF: &str = "Every part is drawn at once: turn on Part by part to use a budget";

/// What the person changed of the app's [`ResumeSettings`]; `None`: the app's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ComingBack {
    /// Draw a returning app part by part under the budget.
    part_by_part: Option<bool>,
    /// The frame budget, ms, within `BUDGET_MS`.
    frame_budget_ms: Option<f32>,
    /// The longest warming, s, within `WARM_MAX_S`.
    warm_max_s: Option<f32>,
    /// Bring swapped memory back on a return.
    prefetch: Option<bool>,
}

impl ComingBack {
    /// The app's settings with the person's changes; a saved value out of its range is left out, and logged.
    pub(crate) fn apply(&self, mut s: ResumeSettings) -> ResumeSettings {
        let budget = checked("frame budget", self.frame_budget_ms, &BUDGET_MS)
            .map(|ms| Duration::from_secs_f32(ms / 1000.0));
        let parts = self.part_by_part.unwrap_or(s.frame_budget.is_some());
        s.frame_budget = parts.then(|| {
            budget
                .or(s.frame_budget)
                .unwrap_or(super::FRAME_BUDGET_DEFAULT)
        });
        if let Some(secs) = checked("longest warming", self.warm_max_s, &WARM_MAX_S) {
            s.rules.warm_max = Duration::from_secs_f32(secs);
        }
        match (self.prefetch, s.prefetch) {
            (Some(false), _) => s.prefetch = None,
            (Some(true), None) => s.prefetch = Some(PrefetchSettings::default()),
            _ => {}
        }
        s
    }
}

/// `value` when it lies in `range`; else `None`, logged.
fn checked(what: &str, value: Option<f32>, range: &RangeInclusive<f32>) -> Option<f32> {
    let v = value?;
    if range.contains(&v) {
        Some(v)
    } else {
        log::info!("ve_shell: saved {what} {v} is outside {range:?}, using the app's");
        None
    }
}

/// The category: part by part, the frame budget, the longest warming, the prefetch; each bound to the app's
/// value in `app`.
pub(crate) fn coming_back_settings(
    s: &mut SettingsUi<'_>,
    saved: &mut ComingBack,
    app: &ResumeSettings,
) {
    s.category(
        "coming_back",
        "Coming back",
        "How the app returns after it was hidden or swapped out",
        |s| {
            s.section("Coming back", |s| {
                let app_parts = app.frame_budget.is_some();
                let mut parts = saved.part_by_part.unwrap_or(app_parts);
                on_off(
                    s,
                    Setting::new("coming_back.part_by_part", "Part by part")
                        .description(
                            "On return, draw the chrome first, then the parts while the frame stays within the \
                             budget; the rest say Coming back",
                        )
                        .keywords(&["resume", "swap", "warm", "budget", "return"])
                        .default_text(if app_parts { "On" } else { "Off" }),
                    &mut parts,
                    app_parts,
                );
                saved.part_by_part = (parts != app_parts).then_some(parts);

                let app_ms = app
                    .frame_budget
                    .unwrap_or(super::FRAME_BUDGET_DEFAULT)
                    .as_secs_f32()
                    * 1000.0;
                let mut ms = saved.frame_budget_ms.unwrap_or(app_ms);
                s.value(
                    Setting::new("coming_back.frame_budget", "Frame budget")
                        .description("A part not drawn since the return waits once a frame took this long")
                        .keywords(&["resume", "frame", "budget", "ms"])
                        .default_text(format!("{app_ms:.0} ms"))
                        .disabled_because((!parts).then_some(BUDGET_OFF)),
                    &mut ms,
                    &app_ms,
                    |ui, v| {
                        ui.add(
                            ScalarField::new(v)
                                .unit("ms")
                                .range(f64::from(*BUDGET_MS.start())..=f64::from(*BUDGET_MS.end()))
                                .speed(5.0)
                                .decimals(0)
                                .tooltip("Drag or type from 16 to 2000 ms"),
                        )
                    },
                );
                saved.frame_budget_ms = (ms != app_ms).then_some(ms);

                let app_s = app.rules.warm_max.as_secs_f32();
                let mut secs = saved.warm_max_s.unwrap_or(app_s);
                s.value(
                    Setting::new("coming_back.warm_max", "Longest warming")
                        .description("After this, every part is drawn, also before the prefetch is done")
                        .keywords(&["resume", "warm", "max", "time"])
                        .default_text(format!("{app_s:.1} s")),
                    &mut secs,
                    &app_s,
                    |ui, v| {
                        ui.add(
                            ScalarField::new(v)
                                .unit("s")
                                .range(f64::from(*WARM_MAX_S.start())..=f64::from(*WARM_MAX_S.end()))
                                .speed(0.1)
                                .decimals(1)
                                .tooltip("Drag or type from 0.5 to 30 s"),
                        )
                    },
                );
                saved.warm_max_s = (secs != app_s).then_some(secs);

                let app_prefetch = app.prefetch.is_some();
                let mut prefetch = saved.prefetch.unwrap_or(app_prefetch);
                on_off(
                    s,
                    Setting::new("coming_back.prefetch", "Prefetch")
                        .description(
                            "On return, bring swapped memory back on worker threads before the parts need it",
                        )
                        .keywords(&["resume", "swap", "prefetch", "memory"])
                        .default_text(if app_prefetch { "On" } else { "Off" }),
                    &mut prefetch,
                    app_prefetch,
                );
                saved.prefetch = (prefetch != app_prefetch).then_some(prefetch);
            });
        },
    );
}

/// A row of On and Off bound to its default.
fn on_off(s: &mut SettingsUi<'_>, setting: Setting, value: &mut bool, default: bool) {
    s.value(setting, value, &default, |ui, v| {
        Segmented::new(v)
            .item(true, "On", "On")
            .item(false, "Off", "Off")
            .show(ui)
    });
}
