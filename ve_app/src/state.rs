//! What `ve_app` persists besides the chrome's state (`ve_shell`): the widgets with their frame state and the tile
//! trees. Saves from before the chrome moved to `ve_shell` load: the fields that moved are skipped.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ve_frame::{Dock, SlotId};
use ve_shell::{Load, Save};
use ve_widget::Widget;

use crate::layout::Layout;

/// Storage key of the widgets and tiles. JSON, not eframe's RON: typetag's internally tagged
/// widgets need `deserialize_any`, which serde_json handles fully.
const KEY: &str = "ve_app_shell";

/// Bump when [`State`] changes shape in a way old saves can't be read into.
/// 2: widgets live in a dock with their frame state, the trees name them (FRM-7).
const SHELL_VERSION: u32 = 2;

/// The egui id of the main window's tile tree.
pub(crate) const TREE_ID: &str = "ve_app_tiles";

/// What a fresh layout is made of ([`crate::ShellOptions::default_layout`]).
pub(crate) type Defaults = Box<dyn Fn() -> Layout>;

/// A tile tree; its panes name widgets of [`State::widgets`].
pub(crate) type Tree = egui_tiles::Tree<SlotId>;

/// Every open widget with its frame state (size switch, placement).
pub(crate) type Widgets = Dock<Box<dyn Widget>>;

#[derive(Serialize, Deserialize)]
pub(crate) struct State {
    /// `SHELL_VERSION` and the app's `layout_version` this was saved with.
    pub(crate) version: (u32, u32),
    pub(crate) widgets: Widgets,
    /// The tiles of the main window.
    pub(crate) tree: Tree,
    /// The tiles of each extra OS window, by its `ViewportSlot` number.
    #[serde(default)]
    pub(crate) extra: BTreeMap<u32, Tree>,
}

impl State {
    pub(crate) fn new(defaults: &Defaults, layout_version: u32) -> Self {
        let (widgets, tree) = default_layout(defaults);
        Self {
            version: (SHELL_VERSION, layout_version),
            widgets,
            tree,
            extra: BTreeMap::new(),
        }
    }

    /// The saved state when there is one from this layout version, else a fresh one.
    pub(crate) fn load(
        storage: Option<&dyn Load>,
        defaults: &Defaults,
        layout_version: u32,
    ) -> Self {
        let Some(json) = storage.and_then(|s| s.get_string(KEY)) else {
            return Self::new(defaults, layout_version);
        };
        match Self::from_json(&json, layout_version) {
            Ok(state) => state,
            Err(reason) => {
                log::info!("ve_app: starting with the default layout, {reason}");
                Self::new(defaults, layout_version)
            }
        }
    }

    fn from_json(json: &str, layout_version: u32) -> Result<Self, String> {
        let state: Self =
            serde_json::from_str(json).map_err(|e| format!("saved layout unreadable: {e}"))?;
        let expected = (SHELL_VERSION, layout_version);
        if state.version != expected {
            return Err(format!(
                "saved layout is version {:?}, this build uses {expected:?}",
                state.version
            ));
        }
        Ok(state)
    }

    pub(crate) fn save(&self, storage: &mut dyn Save) {
        match serde_json::to_string(self) {
            Ok(json) => storage.set_string(KEY, json),
            Err(e) => log::warn!("ve_app: layout not saved: {e}"),
        }
    }
}

/// The app's default layout of the main window.
pub(crate) fn default_layout(defaults: &Defaults) -> (Widgets, Tree) {
    defaults().build()
}
