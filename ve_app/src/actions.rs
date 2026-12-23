//! The actions `ve_app` adds to the shell's (CHR-11): *View → Reset layout*, one *Open widget* action per
//! registered widget and one per app view (WID-12), under *View → Open widget* by their group paths.

use std::sync::{Mutex, OnceLock};

use ve_basics::actions::Action;
use ve_widget::WidgetInfo;

use crate::views::ViewInfo;
use crate::widget_menu::registered_widgets;

/// *View → Reset layout*: every widget closed and the default ones opened again.
pub const RESET_LAYOUT: &str = "view.reset_layout";

/// One *Open widget* action per registered widget: its id, the action, and the widget.
pub(crate) struct OpenWidget {
    pub id: &'static str,
    pub action: Action,
    pub info: &'static WidgetInfo,
}

/// The *Open widget* actions of every widget registered in this binary, made once per process: their ids and
/// menu groups are built from the widgets' names and group paths, and the registry needs them `'static`.
pub(crate) fn open_widget_actions() -> &'static [OpenWidget] {
    static ALL: OnceLock<Vec<OpenWidget>> = OnceLock::new();
    ALL.get_or_init(|| {
        registered_widgets()
            .into_iter()
            .enumerate()
            .map(|(i, info)| {
                let id = leak(format!("view.open_widget.{i}"));
                let group = menu_group(info.group_path);
                let action = Action::new(id, info.base_title)
                    .group(group)
                    .order(10)
                    .help("Open a new one as a tab in the main area");
                OpenWidget { id, action, info }
            })
            .collect()
    })
}

/// The submenu of *View → Open widget* for a group path, made once per path.
fn menu_group(group_path: &str) -> &'static str {
    let mut group = String::from("View/Open widget");
    for part in group_path.split('/').filter(|s| !s.is_empty()) {
        group.push('/');
        group.push_str(part);
    }
    interned(group)
}

/// The action that opens the view `key`, its id made once per key.
pub(crate) fn open_view_id(key: &str) -> &'static str {
    interned(format!("view.open_view.{key}"))
}

/// The view a fired action opens, if it is an open-view action.
pub(crate) fn opened_view(id: &str) -> Option<&str> {
    id.strip_prefix("view.open_view.")
}

/// The *Open widget* action of each app view.
fn open_view_actions(views: &'static [ViewInfo]) -> impl Iterator<Item = Action> {
    views.iter().map(|v| {
        Action::new(open_view_id(v.key), v.title)
            .group(menu_group(v.group_path))
            .order(10)
            .help(v.about)
    })
}

/// `s` as a `'static` string, one allocation per distinct value for the process: the action registry takes
/// `'static` ids and menu groups, and shells are built again (tests, a reset) with the same ones.
fn interned(s: String) -> &'static str {
    // One owner: this function; it only ever adds.
    static ALL: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().expect("the interned strings are only pushed to");
    if let Some(found) = all.iter().find(|a| **a == s) {
        return found;
    }
    let new = leak(s);
    all.push(new);
    new
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The widget actions of one shell: reset layout, the open-widget ones `filter` lets through and one per view.
pub(crate) fn widget_actions(
    filter: fn(&WidgetInfo) -> bool,
    views: &'static [ViewInfo],
) -> Vec<Action> {
    let reset = Action::new(RESET_LAYOUT, "Reset layout")
        .group("View")
        .order(90)
        .help("Close every widget and open the default ones again; widget settings are lost. A busy widget stays");
    std::iter::once(reset)
        .chain(
            open_widget_actions()
                .iter()
                .filter(|w| filter(w.info))
                .map(|w| w.action),
        )
        .chain(open_view_actions(views))
        .collect()
}
