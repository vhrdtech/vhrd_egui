//! Menu entries that exist only at run time: a File > Recent submenu of project names, an open-windows list.

use super::Actions;
use super::registry::valid_id;
use std::borrow::Cow;

/// Most entries of one [`DynamicMenu`] kept; the rest of a longer list is dropped.
pub const DYNAMIC_ENTRIES_MAX: usize = 256;

/// One runtime entry of a [`DynamicMenu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicEntry {
    key: String,
    label: String,
    mark: Option<String>,
    tooltip: String,
    off: Option<String>,
}

impl DynamicEntry {
    /// An entry with the `key` the app gets back when it is picked (a project's id) and the `label` menus show.
    /// Keys should be unique within one menu; a repeated key is kept, the first one wins a pick.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            mark: None,
            tooltip: String::new(),
            off: None,
        }
    }

    /// A short badge at the row's end (`saved`, `autosave`).
    pub fn mark(mut self, mark: impl Into<String>) -> Self {
        self.mark = Some(mark.into());
        self
    }

    /// The tooltip on hover.
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = tooltip.into();
        self
    }

    /// The entry cannot be picked now; `reason` says why and what enables it. Menus show it under the entry
    /// and as its tooltip.
    pub fn disabled_because(mut self, reason: impl Into<String>) -> Self {
        self.off = Some(reason.into());
        self
    }

    /// The key given back on a pick.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The label.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The badge, if any.
    pub fn mark_text(&self) -> Option<&str> {
        self.mark.as_deref()
    }

    /// The tooltip, empty when none.
    pub fn tooltip_text(&self) -> &str {
        &self.tooltip
    }

    /// `Err(reason)` when the entry cannot be picked now.
    pub fn enabled(&self) -> Result<(), &str> {
        self.off.as_deref().map_or(Ok(()), Err)
    }
}

/// A submenu whose entries the app gives at run time, each frame it changes: `File/Recent`.
///
/// Set it with [`Actions::set_dynamic`]; menus show it under its group path, entries in the order given. A pick
/// fires [`Fired`](super::Fired) with the menu's `id` and the entry's key in `Fired::key`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicMenu {
    id: &'static str,
    group: String,
    order: i32,
    empty: (String, String),
    entries: Vec<DynamicEntry>,
}

impl DynamicMenu {
    /// A menu with its stable `id` (as an action id: `file.recent`) in the submenu `group`, a path like
    /// [`Action::group`](super::Action::group): `File/Recent`. No entries yet, order 0.
    pub fn new(id: &'static str, group: impl Into<String>) -> Self {
        Self {
            id,
            group: group.into(),
            order: 0,
            empty: (
                "Nothing here".to_owned(),
                "There are no entries yet".to_owned(),
            ),
            entries: Vec::new(),
        }
    }

    /// Where the submenu sits among its siblings, as [`Action::order`](super::Action::order).
    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    /// The disabled entry shown while there are no entries: its `label` and the `reason` under it.
    pub fn when_empty(mut self, label: impl Into<String>, reason: impl Into<String>) -> Self {
        self.empty = (label.into(), reason.into());
        self
    }

    /// The entries, shown in this order (newest first when the app lists them so). Beyond
    /// [`DYNAMIC_ENTRIES_MAX`] they are dropped.
    pub fn entries(mut self, entries: impl IntoIterator<Item = DynamicEntry>) -> Self {
        self.entries = entries.into_iter().take(DYNAMIC_ENTRIES_MAX).collect();
        self
    }

    /// The stable id.
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// The submenu's group path.
    pub fn group(&self) -> &str {
        &self.group
    }

    /// The entries as given.
    pub fn entry_list(&self) -> &[DynamicEntry] {
        &self.entries
    }

    /// The label and reason of the disabled entry shown when there are no entries.
    pub fn empty_text(&self) -> (&str, &str) {
        (&self.empty.0, &self.empty.1)
    }

    /// The menu path, `None` when a part is empty.
    pub(super) fn path(&self) -> Option<Vec<String>> {
        let parts: Vec<String> = self.group.split('/').map(|p| p.trim().to_owned()).collect();
        parts.iter().all(|p| !p.is_empty()).then_some(parts)
    }

    pub(super) fn order_value(&self) -> i32 {
        self.order
    }
}

impl Actions {
    /// Gives the submenu `menu.group()` its entries, replacing the menu with the same id. Meant for every frame
    /// the list may have changed; the last call wins.
    ///
    /// An id that is no valid action id, one an action has, or a group with an empty part is a mistake in the
    /// app's code: debug builds assert, release builds ignore the call.
    pub fn set_dynamic(&mut self, menu: DynamicMenu) {
        let ok = valid_id(menu.id) && self.index(menu.id).is_none() && menu.path().is_some();
        debug_assert!(ok, "set_dynamic: bad id or group of \"{}\"", menu.id);
        if !ok {
            return;
        }
        match self.dynamic.iter_mut().find(|m| m.id == menu.id) {
            Some(slot) => *slot = menu,
            None => self.dynamic.push(menu),
        }
    }

    /// Takes a dynamic menu away: its submenu disappears.
    pub fn clear_dynamic(&mut self, id: &str) {
        self.dynamic.retain(|m| m.id != id);
    }

    /// The dynamic menu with this id.
    pub fn dynamic(&self, id: &str) -> Option<&DynamicMenu> {
        self.dynamic.iter().find(|m| m.id == id)
    }

    /// Picks the entry `key` of the dynamic menu `id`: queues [`Fired`](super::Fired) with `key` set.
    /// Refused when the menu or the key is unknown, or the entry is disabled.
    pub fn trigger_entry(
        &mut self,
        id: &str,
        key: &str,
        source: super::Source,
    ) -> Result<(), super::Refused> {
        let menu = self
            .dynamic(id)
            .ok_or_else(|| super::Refused::Unknown(id.to_owned()))?;
        let menu_id = menu.id;
        let entry = menu
            .entries
            .iter()
            .find(|e| e.key == key)
            .ok_or_else(|| super::Refused::Unknown(format!("{id}/{key}")))?;
        if let Err(reason) = entry.enabled() {
            return Err(super::Refused::Disabled {
                id: menu_id,
                reason: Cow::Owned(reason.to_owned()),
                source,
            });
        }
        let mut fired = super::Fired::new(menu_id, source);
        fired.key = Some(key.to_owned());
        self.queue(fired);
        Ok(())
    }
}
