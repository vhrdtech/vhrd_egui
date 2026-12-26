//! What the shell persists: the side panels, the splits, the bars' and the look's settings and which windows are
//! open.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ShellOptions;
use crate::saved::{self, Carried, Reading, Unread};
use crate::storage::{Load, Save};

/// The key the shell's state is saved under. JSON, as the rest of the app's saved state.
pub(crate) const KEY: &str = "ve_shell";

/// Bump when a field of [`State`] changes its meaning, with a step in [`State::from_saved`] that takes a save of the
/// version before, as `ve_app`'s `migrate` does. A new field, one gone or one of another shape needs none: each is
/// read by itself (CHR-72).
const SHELL_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
pub(crate) struct State {
    /// `SHELL_VERSION` and the app's `layout_version` this was saved with; that of a newer build stays.
    pub(crate) version: (u32, u32),
    /// The left side panel's place, width and whether it shows (CHR-6).
    #[serde(default)]
    pub(crate) side_panel: ve_theme::panel::SidePanelState,
    /// The id of the tab picked in a left panel of tabs; `None` until a person picks one.
    #[serde(default)]
    pub(crate) left_tab: Option<String>,
    /// The id of the place picked in the navigation list; `None` until a person picks one.
    #[serde(default)]
    pub(crate) place: Option<String>,
    /// The id of the tool panel open in the left panel's lower split (CHR-37); `None` while none is.
    #[serde(default)]
    pub(crate) tool: Option<String>,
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
    /// The person's changes to how the app comes back (CHR-32).
    #[serde(default)]
    pub(crate) coming_back: crate::resume::ComingBack,
    /// What another build saved and this one does not read.
    #[serde(default, skip_serializing_if = "Carried::is_empty")]
    pub(crate) carried: Carried,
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

/// The key of the state of the shell scoped `scope`.
pub(crate) fn saved_key(scope: Option<&str>) -> String {
    crate::scoped_key(KEY, scope)
}

impl State {
    pub(crate) fn new(options: &ShellOptions) -> Self {
        Self {
            version: (SHELL_VERSION, options.layout_version),
            side_panel: ve_theme::panel::SidePanelState {
                shown: options.panels_shown[0],
                ..ve_theme::panel::SidePanelState::docked(ve_theme::panel::Side::Left)
            },
            left_tab: None,
            place: None,
            tool: options.first_tool.clone(),
            right_panel: ve_theme::panel::SidePanelState {
                shown: options.panels_shown[1],
                ..right_panel_state()
            },
            splits: BTreeMap::new(),
            top_bar: top_bar_settings(),
            bottom_bar: ve_dash::BarSettings::default(),
            density: ve_theme::Density::default(),
            lights: ve_theme::LightStyle::default(),
            settings_page: ve_theme::settings::SettingsState::default(),
            windows: OpenWindows::default(),
            colors: ve_theme::ColorSource::default(),
            view: crate::ViewSettings::default(),
            coming_back: crate::resume::ComingBack::default(),
            carried: Carried::default(),
        }
    }

    /// The saved state, each field that does not read as in a fresh one, and what did not read.
    pub(crate) fn load(storage: Option<&dyn Load>, options: &ShellOptions) -> (Self, Vec<Unread>) {
        let key = saved_key(options.scope.as_deref());
        let Some(json) = storage.and_then(|s| s.get_string(&key)) else {
            return (Self::new(options), Vec::new());
        };
        match serde_json::from_str(&json) {
            Ok(saved) => Self::from_saved(saved, options),
            Err(why) => (
                Self::new(options),
                vec![
                    Unread::new(Vec::new(), Value::String(json), why)
                        .named(ve_i18n::t!("saved-all-looks")),
                ],
            ),
        }
    }

    fn from_saved(mut saved: Value, options: &ShellOptions) -> (Self, Vec<Unread>) {
        let fresh = Self::new(options);
        let mut take = |key| saved.as_object_mut()?.remove(key);
        let found: Option<(u32, u32)> =
            take("version").and_then(|v| serde_json::from_value(v).ok());
        let carried: Carried = take("carried")
            .and_then(|c| serde_json::from_value(c).ok())
            .unwrap_or_default();
        let read = serde_json::to_value(&fresh)
            .and_then(|fresh| saved::read::<Self>(saved, &carried, &fresh));
        match read {
            Ok(Reading {
                value,
                carried,
                unread,
            }) => {
                let state = Self {
                    version: (
                        found.map_or(SHELL_VERSION, |(shell, _)| shell.max(SHELL_VERSION)),
                        options.layout_version,
                    ),
                    view: value.view.checked(),
                    carried,
                    ..value
                };
                (state, unread)
            }
            Err(e) => {
                log::error!("ve_shell: a fresh state does not read: {e}");
                (fresh, Vec::new())
            }
        }
    }

    /// Writes the state under the key of the shell scoped `scope`.
    pub(crate) fn save(&self, storage: &mut dyn Save, scope: Option<&str>) {
        match serde_json::to_string(self) {
            Ok(json) => storage.set_string(&saved_key(scope), json),
            Err(e) => log::warn!("ve_shell: layout not saved: {e}"),
        }
    }
}
