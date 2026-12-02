//! The shell's own actions (K10, CHR-11): its menus *File*, *View*, *Windows* and *Help* are entries of the
//! action registry (`ve_basics::actions`, CHR-1), next to the app's, so the top bar, the keys and later the
//! command palette read one list. Each registered widget gets an *Open widget* action of its own.

use std::sync::OnceLock;

use ve_basics::actions::{Action, Actions};
use ve_widget::WidgetInfo;

use crate::widget_menu::registered_widgets;

/// *File → Settings…*: the settings window; also a global action on the top bar.
pub const SETTINGS: &str = "app.settings";
/// *File → Quit*: close the app, asking first while a widget is busy.
pub const QUIT: &str = "app.quit";
/// The theme switch on the top bar: dark and light in turn.
pub const THEME: &str = "view.theme";
/// *View → Left panel*: show the left side panel or hide it behind its edge tab.
pub const LEFT_PANEL: &str = "view.left_panel";
/// *View → Right panel*: the same for the right one.
pub const RIGHT_PANEL: &str = "view.right_panel";
/// *View → Reset layout*: every widget closed and the default ones opened again.
pub const RESET_LAYOUT: &str = "view.reset_layout";
/// *Windows → Debug*: the tile tree, tab bars and egui internals.
pub const DEBUG: &str = "windows.debug";
/// *Windows → Center on screen*.
pub const CENTER: &str = "windows.center";
/// *Help → About*: the app menu (name, description, build, storage reset) in a window.
pub const ABOUT: &str = "help.about";
/// *Help → Reset UI memory*: window positions, scroll offsets and folds forgotten.
pub const RESET_UI_MEMORY: &str = "help.reset_ui_memory";

/// Why the command palette's entry and field do nothing yet: it is piece K7 of the chrome design.
pub const PALETTE_NOT_BUILT: &str =
    "The command palette is not built yet (chrome piece K7); use the menus";

/// The top bar's global actions, left to right.
pub(crate) const GLOBALS: &[&str] = &[THEME, SETTINGS];

/// The shell's own actions. The panels' entries are left out when the app has no such panel.
pub(crate) fn shell_actions(left: bool, right: bool) -> Vec<Action> {
    let mut list = vec![
        Action::new(SETTINGS, "Settings…")
            .group("File")
            .order(10)
            .icon("gear-six")
            .toggle()
            .help("Theme, colours, the bars and the app's own settings"),
        Action::new(THEME, "Dark theme")
            .group("View")
            .order(40)
            .icon("circle-half")
            .toggle()
            .help("Switch between the dark and the light theme"),
        Action::new(RESET_LAYOUT, "Reset layout")
            .group("View")
            .order(90)
            .help("Close every widget and open the default ones again; widget settings are lost"),
        Action::new(DEBUG, "Debug")
            .group("Windows")
            .order(10)
            .toggle()
            .help("Tile tree, tab bar settings and egui internals, for developers"),
        Action::new(CENTER, "Center on screen")
            .group("Windows")
            .order(20)
            .help("Move the app window to the middle of the screen"),
        Action::new(ABOUT, "About")
            .group("Help")
            .order(10)
            .toggle()
            .help("The app's name, description and build; reset storage to defaults"),
        Action::new(RESET_UI_MEMORY, "Reset UI memory")
            .group("Help")
            .order(20)
            .help(
                "Forget window positions, scroll offsets and collapsed sections; the layout stays",
            ),
        ve_theme::topbar::palette_action(),
    ];
    if !cfg!(target_arch = "wasm32") {
        list.push(
            Action::new(QUIT, "Quit")
                .group("File")
                .order(99)
                .keys(&["Ctrl+Q"])
                .help("Close the app; asks first when a widget is busy"),
        );
    }
    if left {
        list.push(
            Action::new(LEFT_PANEL, "Left panel")
                .group("View")
                .order(20)
                .toggle()
                .help("Show the left side panel, or hide it behind its edge tab"),
        );
    }
    if right {
        list.push(
            Action::new(RIGHT_PANEL, "Right panel")
                .group("View")
                .order(30)
                .toggle()
                .help("Show the right side panel, or hide it behind its edge tab"),
        );
    }
    list
}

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

/// The registry of one shell: its own actions, the open-widget ones `filter` lets through, and the app's.
/// Problems in the declarations (a taken key, a repeated id) are logged; the registry keeps the first.
pub(crate) fn registry(
    app: &[Action],
    filter: fn(&WidgetInfo) -> bool,
    left: bool,
    right: bool,
) -> Actions {
    let widgets = open_widget_actions()
        .iter()
        .filter(|w| filter(w.info))
        .map(|w| w.action);
    let mut actions = Actions::from_list(
        shell_actions(left, right)
            .into_iter()
            .chain(widgets)
            .chain(app.iter().copied()),
    )
    .menu_order(&["File", "Edit", "View", "Windows", "Help"]);
    for p in actions.problems() {
        log::warn!("ve_app: action registry: {p}");
    }
    // spirit-level: allow(ui-disabled-without-reason) the Err is the reason the menu shows under the entry
    actions.set_enabled(
        ve_theme::topbar::PALETTE_ACTION,
        Err(PALETTE_NOT_BUILT.into()),
    );
    actions
}
