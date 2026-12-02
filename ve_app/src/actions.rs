//! The actions `ve_app` adds to the shell's (CHR-11): *View → Reset layout* and one *Open widget* action per
//! registered widget, under *View → Open widget* by its group path.

use std::sync::OnceLock;

use ve_basics::actions::Action;
use ve_widget::WidgetInfo;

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
                let id: &'static str = Box::leak(format!("view.open_widget.{i}").into_boxed_str());
                let mut group = String::from("View/Open widget");
                for part in info.group_path.split('/').filter(|s| !s.is_empty()) {
                    group.push('/');
                    group.push_str(part);
                }
                let group: &'static str = Box::leak(group.into_boxed_str());
                let action = Action::new(id, info.base_title)
                    .group(group)
                    .order(10)
                    .help("Open a new one as a tab in the main area");
                OpenWidget { id, action, info }
            })
            .collect()
    })
}

/// The widget actions of one shell: reset layout and the open-widget ones `filter` lets through.
pub(crate) fn widget_actions(filter: fn(&WidgetInfo) -> bool) -> Vec<Action> {
    let reset = Action::new(RESET_LAYOUT, "Reset layout")
        .group("View")
        .order(90)
        .help("Close every widget and open the default ones again; widget settings are lost");
    std::iter::once(reset)
        .chain(
            open_widget_actions()
                .iter()
                .filter(|w| filter(w.info))
                .map(|w| w.action),
        )
        .collect()
}
