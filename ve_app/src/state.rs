//! What `ve_app` persists besides the chrome's state (`ve_shell`): per page a desk of widgets with their frame state
//! and tile trees.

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
/// 3: a desk of widgets and trees per page (WID-15).
const SHELL_VERSION: u32 = 3;

/// What a fresh layout is made of ([`crate::ShellOptions::default_layout`]).
pub(crate) type Defaults = Box<dyn Fn() -> Layout>;

/// The fresh layouts: per page ([`crate::ShellOptions::page_layout`]), else the default one.
pub(crate) struct Layouts {
    pub(crate) default: Defaults,
    pub(crate) pages: BTreeMap<String, Defaults>,
    /// The shell's scope (CHR-39): the desks it builds keep their window and tile ids apart from another
    /// shell's.
    pub(crate) scope: Option<String>,
}

impl Layouts {
    /// The fresh layout of `page`.
    pub(crate) fn of(&self, page: &str) -> Layout {
        match self.pages.get(page) {
            Some(layout) => layout(),
            None => (self.default)(),
        }
    }
}

/// A tile tree; its panes name widgets of [`State::widgets`].
pub(crate) type Tree = egui_tiles::Tree<SlotId>;

/// `tree` with the id `id`, its tiles kept.
fn reseat_tree(tree: &mut Tree, id: egui::Id) {
    if tree.id() == id {
        return;
    }
    let tiles = std::mem::take(&mut tree.tiles);
    *tree = match tree.root {
        Some(root) => Tree::new(id, root, tiles),
        None => Tree::empty(id),
    };
}

/// Every open widget with its frame state (size switch, placement).
pub(crate) type Widgets = Dock<Box<dyn Widget>>;

/// The widgets of one page with their tile trees: the main window's grid, and those of the page's other OS
/// windows. A session tab (one project per tab, each with its pages) keys its desks one level up.
#[derive(Serialize, Deserialize)]
pub(crate) struct Desk {
    /// The page's title, for its OS windows' titles.
    #[serde(default)]
    pub(crate) title: String,
    pub(crate) widgets: Widgets,
    /// The tiles of the main window.
    pub(crate) tree: Tree,
    /// The tiles of each extra OS window with a grid, by its `ViewportSlot` number.
    #[serde(default)]
    pub(crate) extra: BTreeMap<u32, Tree>,
}

impl Desk {
    /// The fresh desk of `page`, its widgets not yet initialised.
    pub(crate) fn new(page: &str, title: &str, layouts: &Layouts) -> Self {
        let (widgets, tree) = layouts.of(page).build(layouts.scope.as_deref(), page);
        Self {
            title: title.to_owned(),
            widgets,
            tree,
            extra: BTreeMap::new(),
        }
    }

    /// Gives a desk of `page` restored from a save the ids of the shell scoped `scope`, whatever it was saved
    /// with: its dock's scope and its trees' ids.
    fn reseat(&mut self, scope: Option<&str>, page: &str) {
        self.widgets.set_scope(Self::dock_scope(scope, page));
        reseat_tree(&mut self.tree, Self::tree_id(scope, page, None));
        for (n, tree) in &mut self.extra {
            reseat_tree(tree, Self::tree_id(scope, page, Some(*n)));
        }
    }

    /// The egui id of a tile tree of `page` in the shell scoped `scope`: the main window's (`None`) or an
    /// extra OS window's.
    pub(crate) fn tree_id(scope: Option<&str>, page: &str, viewport: Option<u32>) -> egui::Id {
        let base = match viewport {
            None => format!("ve_app_tiles_{page}"),
            Some(n) => format!("ve_app_tiles_{page}_{n}"),
        };
        ve_shell::scoped_id(egui::Id::new(base), scope)
    }

    /// The scope of the dock of `page` in the shell scoped `scope`: the page alone in an unscoped shell.
    pub(crate) fn dock_scope(scope: Option<&str>, page: &str) -> String {
        match scope {
            None => page.to_owned(),
            Some(scope) => format!("{}:{scope}/{page}", scope.len()),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct State {
    /// `SHELL_VERSION` and the app's `layout_version` this was saved with.
    pub(crate) version: (u32, u32),
    /// The desk of each page seen, by its place id; `""` in an app without pages.
    pub(crate) desks: BTreeMap<String, Desk>,
}

impl State {
    pub(crate) fn new(layout_version: u32) -> Self {
        Self {
            version: (SHELL_VERSION, layout_version),
            desks: BTreeMap::new(),
        }
    }

    /// The saved state when there is one from this layout version, else a fresh one.
    pub(crate) fn load(
        storage: Option<&dyn Load>,
        layout_version: u32,
        scope: Option<&str>,
    ) -> Self {
        let Some(json) = storage.and_then(|s| s.get_string(&ve_shell::scoped_key(KEY, scope)))
        else {
            return Self::new(layout_version);
        };
        match Self::from_json(&json, layout_version) {
            Ok(mut state) => {
                for (page, desk) in &mut state.desks {
                    desk.reseat(scope, page);
                }
                state
            }
            Err(reason) => {
                log::info!("ve_app: starting with the default layout, {reason}");
                Self::new(layout_version)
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

    /// Writes the layout under the key of the shell scoped `scope`.
    pub(crate) fn save(&self, storage: &mut dyn Save, scope: Option<&str>) {
        match serde_json::to_string(self) {
            Ok(json) => storage.set_string(&ve_shell::scoped_key(KEY, scope), json),
            Err(e) => log::warn!("ve_app: layout not saved: {e}"),
        }
    }
}
