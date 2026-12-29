//! What `ve_app` persists besides the chrome's state (`ve_shell`): per owner and page a desk of widgets with their
//! frame state and tile trees.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ve_frame::{Dock, Placement, Slot, SlotId};
use ve_i18n::t;
use ve_shell::saved::{Carried, Unread};
use ve_shell::{Load, Save};
use ve_widget::Widget;

use crate::grid::Wanted;
use crate::layout::Layout;
use crate::restore::{self, Reader};
use crate::shown::Shown;
use crate::windows::{Copy, MainShare};

/// Storage key of the widgets and tiles. JSON, not eframe's RON: typetag's internally tagged
/// widgets need `deserialize_any`, which serde_json handles fully.
const KEY: &str = "ve_app_shell";

/// Bump when [`State`] changes shape in a way old saves can't be read into, with a step in [`restore::migrate`] that
/// takes a save of the version before. A new field needs none.
/// 2: widgets live in a dock with their frame state, the trees name them (FRM-7).
/// 3: a desk of widgets and trees per page (WID-15).
/// 4: a desk per owner and page (WID-20).
pub(crate) const SHELL_VERSION: u32 = 4;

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

/// Which desk is meant: the owner it belongs to and the page it shows on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Page {
    /// The owner's key (`Owner::key`); `""` without one.
    pub(crate) owner: String,
    /// The page's place id; `""` in an app without pages.
    pub(crate) id: String,
    /// The page's title; `""` when it is not known here.
    pub(crate) title: String,
}

impl Page {
    /// The name the egui ids of the desk are made of ([`desk_name`]).
    pub(crate) fn desk_name(&self) -> String {
        desk_name(&self.owner, &self.id)
    }
}

/// The name of the desk of `owner` on the page `page`: the page alone for the desk of no owner.
pub(crate) fn desk_name(owner: &str, page: &str) -> String {
    match owner {
        "" => page.to_owned(),
        // The length keeps an owner with a slash apart from another owner's page.
        _ => format!("{}@{owner}/{page}", owner.len()),
    }
}

/// A tile tree; its panes name widgets of [`State::widgets`].
pub(crate) type Tree = egui_tiles::Tree<SlotId>;

/// `tree` with the id `id`, its tiles kept.
pub(crate) fn reseat_tree(tree: &mut Tree, id: egui::Id) {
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

/// The title a page's OS windows start with: the app's name, and the page's title when it has one.
pub(crate) fn window_title(app_name: &str, page_title: &str) -> String {
    match page_title {
        "" => app_name.to_owned(),
        title => format!("{app_name} · {title}"),
    }
}

/// The storage key of the layout of the shell scoped `scope`.
pub(crate) fn saved_key(scope: Option<&str>) -> String {
    ve_shell::scoped_key(KEY, scope)
}

/// The widgets of one page with their tile trees: the main window's grid, and those of the page's other OS
/// windows. Once those run by themselves ([`MainShare`]), their widgets are theirs and here are copies.
#[derive(Serialize, Deserialize)]
pub(crate) struct Desk {
    /// Tells it from every other desk of the process, one laid out anew too.
    #[serde(skip, default = "next_serial")]
    pub(crate) serial: u64,
    /// The page's title, for its OS windows' titles.
    #[serde(default)]
    pub(crate) title: String,
    pub(crate) widgets: Widgets,
    /// The tiles of the main window.
    pub(crate) tree: Tree,
    /// The tiles of each extra OS window with a grid, by its `ViewportSlot` number.
    #[serde(default)]
    pub(crate) extra: BTreeMap<u32, Tree>,
    /// The order its tabs were shown in, in all its windows (WID-29).
    #[serde(default, skip_serializing_if = "Shown::is_empty")]
    pub(crate) shown: Shown,
    /// What the desk shares with its other OS windows, each of which has its own widgets and tiles.
    #[serde(skip)]
    pub(crate) share: Option<MainShare>,
    /// What those last told of their widgets.
    #[serde(skip)]
    pub(crate) copies: BTreeMap<u32, Copy>,
    /// The tiles the main window is to have once all their widgets are in it.
    #[serde(skip)]
    pub(crate) wanted: Option<Wanted>,
    /// What another build saved with the desk and this one does not know (WID-28).
    #[serde(default, skip_serializing_if = "Carried::is_empty")]
    pub(crate) carried: Carried,
}

fn next_serial() -> u64 {
    static MADE: AtomicU64 = AtomicU64::new(0);
    MADE.fetch_add(1, Ordering::Relaxed)
}

impl Desk {
    /// The fresh desk of `page`, its widgets not yet initialised.
    pub(crate) fn new(page: &Page, layouts: &Layouts) -> Self {
        let layout = layouts.of(&page.id);
        let (widgets, tree) = layout.build(layouts.scope.as_deref(), &page.desk_name());
        Self {
            serial: next_serial(),
            title: page.title.clone(),
            widgets,
            tree,
            extra: BTreeMap::new(),
            shown: Shown::default(),
            share: None,
            copies: BTreeMap::new(),
            wanted: None,
            carried: Carried::default(),
        }
    }

    /// A desk without widgets.
    pub(crate) fn empty() -> Self {
        Self {
            serial: next_serial(),
            title: String::new(),
            widgets: Widgets::new(),
            tree: Tree::empty(egui::Id::unique("ve_app_no_tiles")),
            extra: BTreeMap::new(),
            shown: Shown::default(),
            share: None,
            copies: BTreeMap::new(),
            wanted: None,
            carried: Carried::default(),
        }
    }

    /// Every widget of the page: the main window's, then the copies of the others'.
    pub(crate) fn slots(&self) -> impl Iterator<Item = &Slot<Box<dyn Widget>>> {
        let copies = self.copies.values().flat_map(|c| c.desk.widgets.iter());
        // One that moves is in the last word of two windows for a moment.
        let mut seen = BTreeSet::new();
        let all = self.widgets.iter().chain(copies);
        all.filter(move |s| seen.insert(s.id))
    }

    /// Takes the news of the other OS windows into [`Self::copies`].
    pub(crate) fn refresh(&mut self) {
        if let Some(share) = &self.share {
            share.refresh(&mut self.copies);
        }
    }

    /// Puts the app views of other OS windows into the main grid, where they stay (WID-24).
    fn settle_views(&mut self) {
        for slot in self.widgets.iter_mut() {
            let place = &mut slot.frame.placement;
            if !place.viewport.is_main() && slot.widget.app_view().is_some() {
                *place = Placement::default();
            }
        }
    }

    /// Gives the desk restored from a save the ids of the desk `name` ([`desk_name`]) in the shell scoped `scope`,
    /// whatever it was saved with: its dock's scope and its trees' ids.
    pub(crate) fn reseat(&mut self, scope: Option<&str>, name: &str) {
        self.widgets.set_scope(Self::dock_scope(scope, name));
        reseat_tree(&mut self.tree, Self::tree_id(scope, name, None));
        for (n, tree) in &mut self.extra {
            reseat_tree(tree, Self::tree_id(scope, name, Some(*n)));
        }
    }

    /// The egui id of a tile tree of the desk `name` in the shell scoped `scope`: the main window's (`None`) or
    /// an extra OS window's.
    pub(crate) fn tree_id(scope: Option<&str>, name: &str, viewport: Option<u32>) -> egui::Id {
        let base = match viewport {
            None => format!("ve_app_tiles_{name}"),
            Some(n) => format!("ve_app_tiles_{name}_{n}"),
        };
        ve_shell::scoped_id(egui::Id::unique(base), scope)
    }

    /// The scope of the dock of the desk `name` in the shell scoped `scope`: the name alone in an unscoped shell.
    pub(crate) fn dock_scope(scope: Option<&str>, name: &str) -> String {
        match scope {
            None => name.to_owned(),
            Some(scope) => format!("{}:{scope}/{name}", scope.len()),
        }
    }
}

/// Why an arrangement ([`crate::Shell::arrange`]) or a saved layout was not taken.
#[derive(Debug)]
pub enum ArrangementError {
    /// Not the shape of one. A widget that does not read is no error: it keeps its place and its data (WID-28).
    Json(serde_json::Error),
    /// Made by a build with another layout: `(shell format, app's layout_version)` found and expected.
    Version {
        /// The versions the layout was made with.
        found: (u32, u32),
        /// The versions of this build.
        expected: (u32, u32),
    },
}

impl std::fmt::Display for ArrangementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(e) => write!(f, "layout unreadable: {e}"),
            Self::Version { found, expected } => {
                write!(
                    f,
                    "layout is version {found:?}, this build uses {expected:?}"
                )
            }
        }
    }
}

impl std::error::Error for ArrangementError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(e) => Some(e),
            Self::Version { .. } => None,
        }
    }
}

impl From<serde_json::Error> for ArrangementError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct State {
    /// `SHELL_VERSION` and the app's `layout_version` this was saved with; those of a newer build stay.
    pub(crate) version: (u32, u32),
    pub(crate) desks: Desks,
    /// What another build saved beside them and this one does not know (WID-28).
    #[serde(default, skip_serializing_if = "Carried::is_empty")]
    pub(crate) carried: Carried,
}

/// Takes the saved desks (a map of owners to maps of pages to desks) from an older `layout_version` of the app to this
/// one's ([`crate::ShellOptions::migrate_layout`]).
pub(crate) type MigrateLayout = fn(from: u32, desks: &mut serde_json::Value);

/// The app's side of a load: which layout version it has, and how it takes an older one to it.
#[derive(Clone, Copy)]
pub(crate) struct Versions {
    pub(crate) layout: u32,
    pub(crate) migrate: Option<MigrateLayout>,
}

/// The versions `saved` was made with.
fn found(saved: &Value) -> Result<(u32, u32), serde_json::Error> {
    <(u32, u32)>::deserialize(&saved["version"])
}

/// `saved` in the shape of this build, by the steps of the shell and then the app's own.
fn to_this_build(
    saved: Value,
    found: (u32, u32),
    versions: Versions,
) -> Result<Value, serde_json::Error> {
    let mut saved = restore::migrate(saved, found.0)?;
    if let Some(migrate) = versions.migrate
        && found.1 < versions.layout
        && let Some(desks) = saved.get_mut("desks")
    {
        migrate(found.1, desks);
    }
    Ok(saved)
}

/// The desk of each page seen, by owner and then by page ([`Page`]).
#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Desks(pub(crate) BTreeMap<String, BTreeMap<String, Desk>>);

impl Desks {
    pub(crate) fn get(&self, owner: &str, page: &str) -> Option<&Desk> {
        self.0.get(owner)?.get(page)
    }

    pub(crate) fn get_mut(&mut self, page: &Page) -> Option<&mut Desk> {
        self.0.get_mut(&page.owner)?.get_mut(&page.id)
    }

    pub(crate) fn remove(&mut self, page: &Page) {
        if let Some(pages) = self.0.get_mut(&page.owner) {
            pages.remove(&page.id);
        }
    }

    /// Every desk, owner by owner and page by page.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Desk> {
        self.0.values().flat_map(BTreeMap::values)
    }

    /// [`Self::iter`], to change them.
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Desk> {
        self.0.values_mut().flat_map(BTreeMap::values_mut)
    }

    /// Which desks there are, in the order of [`Self::iter`], without their titles.
    pub(crate) fn pages(&self) -> Vec<Page> {
        let named = |owner: &String, id: &String| Page {
            owner: owner.clone(),
            id: id.clone(),
            title: String::new(),
        };
        self.0
            .iter()
            .flat_map(|(owner, pages)| pages.keys().map(move |id| named(owner, id)))
            .collect()
    }

    /// Gives every desk the ids of the shell scoped `scope`.
    fn reseat(&mut self, scope: Option<&str>) {
        for (owner, pages) in &mut self.0 {
            for (page, desk) in pages {
                desk.settle_views();
                desk.reseat(scope, &desk_name(owner, page));
            }
        }
    }
}

impl State {
    pub(crate) fn new(layout_version: u32) -> Self {
        Self {
            version: (SHELL_VERSION, layout_version),
            desks: Desks::default(),
            carried: Carried::default(),
        }
    }

    /// The saved state, part by part, and what of it did not read.
    pub(crate) fn load(
        storage: Option<&dyn Load>,
        versions: Versions,
        scope: Option<&str>,
    ) -> (Self, Vec<Unread>) {
        let Some(json) = storage.and_then(|s| s.get_string(&saved_key(scope))) else {
            return (Self::new(versions.layout), Vec::new());
        };
        let read = match serde_json::from_str(&json) {
            Ok(saved) => Self::from_saved(saved, versions),
            Err(why) => Err((Value::String(json), why.to_string())),
        };
        let (mut state, lost) = read.unwrap_or_else(|(saved, why)| {
            let lost = Unread::new(Vec::new(), saved, why).named(t!("reset-layout"));
            (Self::new(versions.layout), vec![lost])
        });
        state.desks.reseat(scope);
        (state, lost)
    }

    /// Reads as much of `saved` as there is to read; it back with the reason when that is nothing.
    fn from_saved(
        saved: Value,
        versions: Versions,
    ) -> Result<(Self, Vec<Unread>), (Value, String)> {
        let own = (SHELL_VERSION, versions.layout);
        let whole = saved.clone();
        let read = || -> Result<_, ArrangementError> {
            let found = found(&saved)?;
            if found.1 < own.1 && versions.migrate.is_none() {
                return Err(ArrangementError::Version {
                    found,
                    expected: own,
                });
            }
            let mut saved = to_this_build(saved, found, versions)?;
            let mut reader = Reader::default();
            let mut state = Self::new(versions.layout);
            state.carried = saved
                .get_mut("carried")
                .and_then(|c| serde_json::from_value(c.take()).ok())
                .unwrap_or_default();
            state.carried.put_back(&mut saved);
            state.desks = reader.desks(saved["desks"].take())?;
            state.carried = Carried::unknown(&saved, &["version", "desks", "carried"]);
            // The numbers of a newer build stay while all its desks do: their unknown parts are as it wrote them.
            if !reader.is_desk_lost {
                state.version = (found.0.max(own.0), found.1.max(own.1));
            }
            Ok((state, reader.lost))
        };
        read().map_err(|why| (whole, why.to_string()))
    }

    /// The state an arrangement ([`crate::Shell::arrangement`]) holds, its desks given the ids of the shell
    /// scoped `scope`, and what of it did not read.
    pub(crate) fn from_arrangement(
        arrangement: Value,
        versions: Versions,
        scope: Option<&str>,
    ) -> Result<(Self, Vec<Unread>), ArrangementError> {
        let expected = (SHELL_VERSION, versions.layout);
        let found = found(&arrangement)?;
        let is_older = found.1 < expected.1 && versions.migrate.is_some();
        if found.0 > expected.0 || (found.1 != expected.1 && !is_older) {
            return Err(ArrangementError::Version { found, expected });
        }
        let mut saved = to_this_build(arrangement, found, versions)?;
        let mut reader = Reader::default();
        let mut state = Self::new(versions.layout);
        state.desks = reader.desks(saved["desks"].take())?;
        if reader.is_desk_lost {
            let why = reader.lost.pop().map_or_else(String::new, |lost| lost.why);
            return Err(ArrangementError::Json(serde::de::Error::custom(why)));
        }
        state.desks.reseat(scope);
        Ok((state, reader.lost))
    }

    /// The saved form, with the widgets of every OS window.
    pub(crate) fn whole(&self) -> Result<Value, serde_json::Error> {
        let mut whole = serde_json::to_value(self)?;
        for (owner, pages) in &self.desks.0 {
            for (page, desk) in pages {
                if let Some(share) = &desk.share {
                    share.complete(&mut whole["desks"][owner][page])?;
                }
            }
        }
        Ok(whole)
    }

    /// Writes the layout under the key of the shell scoped `scope`.
    pub(crate) fn save(&self, storage: &mut dyn Save, scope: Option<&str>) {
        match self.whole().and_then(|v| serde_json::to_string(&v)) {
            Ok(json) => storage.set_string(&saved_key(scope), json),
            Err(e) => log::warn!("ve_app: layout not saved: {e}"),
        }
    }
}
