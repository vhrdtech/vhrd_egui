//! What the shell persists: the side panels, the splits, the bars' and the look's settings and which windows are
//! open.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ShellOptions;
use crate::storage::{Load, Save};

/// The key the shell's state is saved under. JSON, as the rest of the app's saved state.
pub(crate) const KEY: &str = "ve_shell";

/// Bump when [`State`] changes shape in a way old saves can't be read into.
const SHELL_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
pub(crate) struct State {
    /// `SHELL_VERSION` and the app's `layout_version` this was saved with.
    pub(crate) version: (u32, u32),
    /// The left side panel's place, width and whether it shows (CHR-6).
    #[serde(default)]
    pub(crate) side_panel: ve_theme::panel::SidePanelState,
    /// The id of the tab picked in a left panel of tabs; `None` until a person picks one.
    #[serde(default)]
    pub(crate) left_tab: Option<String>,
    /// The right side panel's.
    #[serde(default = "right_panel_state")]
    pub(crate) right_panel: ve_theme::panel::SidePanelState,
    /// Each split's ratio, by the key the app gave it (CHR-12).
    #[serde(default)]
    pub(crate) splits: BTreeMap<String, ve_theme::split::SplitState>,
    /// The top bar's settings (S1, S4, S5, S13, S23, S24).
    #[serde(default = "top_bar_settings")]
    pub(crate) top_bar: ve_theme::topbar::TopBarSettings,
    /// The bottom bar's settings (S8, S10).
    #[serde(default)]
    pub(crate) bottom_bar: ve_dash::BarSettings,
    /// The chrome's density (S3).
    #[serde(default)]
    pub(crate) density: ve_theme::Density,
    /// How status lights are drawn (S29).
    #[serde(default)]
    pub(crate) lights: ve_theme::LightStyle,
    /// The settings window's open category.
    #[serde(default)]
    pub(crate) settings_page: ve_theme::settings::SettingsState,
    #[serde(default)]
    pub(crate) windows: OpenWindows,
    /// Where the colours come from: the desktop theme, the brand, or a fixed accent (THM-18).
    #[serde(default)]
    pub(crate) colors: ve_theme::ColorSource,
    /// The UI scale and the scroll speeds (CHR-24, CHR-25).
    #[serde(default)]
    pub(crate) view: crate::ViewSettings,
}

/// Which of the shell's windows are open.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct OpenWindows {
    pub(crate) settings: bool,
    pub(crate) debug: bool,
    pub(crate) about: bool,
}

/// A fresh right panel: docked right, open.
fn right_panel_state() -> ve_theme::panel::SidePanelState {
    ve_theme::panel::SidePanelState::docked(ve_theme::panel::Side::Right)
}

/// The top bar as the shell starts it: the menu row and the command field in the centre (C, the pick). Until
/// the command palette is built (K7) the field says so when clicked.
fn top_bar_settings() -> ve_theme::topbar::TopBarSettings {
    ve_theme::topbar::TopBarSettings::default()
}

impl State {
    pub(crate) fn new(options: &ShellOptions) -> Self {
        Self {
            version: (SHELL_VERSION, options.layout_version),
            side_panel: ve_theme::panel::SidePanelState::docked(ve_theme::panel::Side::Left),
            left_tab: None,
            right_panel: right_panel_state(),
            splits: BTreeMap::new(),
            top_bar: top_bar_settings(),
            bottom_bar: ve_dash::BarSettings::default(),
            density: ve_theme::Density::default(),
            lights: ve_theme::LightStyle::default(),
            settings_page: ve_theme::settings::SettingsState::default(),
            windows: OpenWindows::default(),
            colors: ve_theme::ColorSource::default(),
            view: crate::ViewSettings::default(),
        }
    }

    /// The saved state when there is one from this layout version, else a fresh one.
    pub(crate) fn load(storage: Option<&dyn Load>, options: &ShellOptions) -> Self {
        let Some(json) = storage.and_then(|s| s.get_string(KEY)) else {
            return Self::new(options);
        };
        match Self::from_json(&json, options) {
            Ok(state) => state,
            Err(reason) => {
                log::info!("ve_shell: starting with the default layout, {reason}");
                Self::new(options)
            }
        }
    }

    fn from_json(json: &str, options: &ShellOptions) -> Result<Self, String> {
        let state: Self =
            serde_json::from_str(json).map_err(|e| format!("saved layout unreadable: {e}"))?;
        let expected = (SHELL_VERSION, options.layout_version);
        if state.version != expected {
            return Err(format!(
                "saved layout is version {:?}, this build uses {expected:?}",
                state.version
            ));
        }
        Ok(Self {
            view: state.view.checked(),
            ..state
        })
    }

    pub(crate) fn save(&self, storage: &mut dyn Save) {
        match serde_json::to_string(self) {
            Ok(json) => storage.set_string(KEY, json),
            Err(e) => log::warn!("ve_shell: layout not saved: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> ShellOptions {
        ShellOptions::new(
            "test",
            ve_basics::BuildInfo {
                name: "test",
                version: "1.0.0",
                git_sha: "abc1234",
                build_time: "1 Dec 2026 12:00",
                debug: false,
                commit_unix: None,
            },
        )
    }

    /// A layout saved with the removed vernier strip still loads, with the plain line.
    #[test]
    fn a_saved_vernier_strip_loads_as_the_plain_line() {
        let options = options();
        let mut state = State::new(&options);
        state.bottom_bar.strip = ve_dash::ProgressStrip::Off;
        let json = serde_json::to_string(&state).expect("the state serializes");
        let old = json.replace(r#""strip":"Off""#, r#""strip":"Vernier""#);
        assert_ne!(old, json, "the strip is in the saved state");
        let loaded = State::from_json(&old, &options).expect("an old layout loads");
        assert_eq!(loaded.bottom_bar.strip, ve_dash::ProgressStrip::Plain);
    }
}
