//! The shell's own actions (K10, CHR-11): its menus *File*, *View*, *Windows* and *Help* are entries of the
//! action registry (`ve_basics::actions`, CHR-1), next to the app's, so the top bar, the keys and the command
//! palette (CHR-22) read one list.

use ve_basics::actions::{Action, Actions};

/// *File → Settings…*: the settings window; also a global action on the top bar.
pub const SETTINGS: &str = "app.settings";
/// *File → Quit*: close the app, asking first while something is busy ([`crate::Body::busy`]).
pub const QUIT: &str = "app.quit";
/// The theme switch on the top bar: dark and light in turn.
pub const THEME: &str = "view.theme";
/// *View → Left panel*, and its toggle at the top bar's left end: show the left side panel or hide it.
pub const LEFT_PANEL: &str = "view.left_panel";
/// *View → Right panel*: the same for the right one.
pub const RIGHT_PANEL: &str = "view.right_panel";
/// *Windows → Debug*: egui's internals and what the app adds there.
pub const DEBUG: &str = "windows.debug";
/// *Windows → Center on screen*.
pub const CENTER: &str = "windows.center";
/// *Help → About*: the app menu (name, description, build, storage reset) in a window.
pub const ABOUT: &str = "help.about";
/// *Help → Reset UI memory*: window positions, scroll offsets and folds forgotten.
pub const RESET_UI_MEMORY: &str = "help.reset_ui_memory";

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
        Action::new(DEBUG, "Debug")
            .group("Windows")
            .order(10)
            .toggle()
            .help("egui internals and the app's own debug views, for developers"),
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
    list.extend(crate::view::actions());
    if !cfg!(target_arch = "wasm32") {
        list.push(
            Action::new(QUIT, "Quit")
                .group("File")
                .order(99)
                .keys(&["Ctrl+Q"])
                .help("Close the app; asks first when something is busy"),
        );
    }
    if left {
        list.push(
            Action::new(LEFT_PANEL, "Left panel")
                .group("View")
                .order(20)
                .toggle()
                .icon("sidebar-left")
                .help("Step the left side panel: open, rail, hidden, open; this button stays"),
        );
    }
    if right {
        list.push(
            Action::new(RIGHT_PANEL, "Right panel")
                .group("View")
                .order(30)
                .toggle()
                .icon("sidebar-right")
                .help("Step the right side panel: open, rail, hidden, open; this button stays"),
        );
    }
    list
}

/// The registry of one shell: its own actions and the app's. Problems in the declarations (a taken key, a
/// repeated id) are logged; the registry keeps the first.
pub(crate) fn registry(app: &[Action], left: bool, right: bool) -> Actions {
    let actions = Actions::from_list(
        shell_actions(left, right)
            .into_iter()
            .chain(app.iter().copied()),
    )
    .menu_order(&["File", "Edit", "View", "Windows", "Help"]);
    for p in actions.problems() {
        log::warn!("ve_shell: action registry: {p}");
    }
    actions
}

/// Whether *Center on screen* can work, and when not, why: on Wayland the compositor places windows (xdg-shell
/// gives a client no way to set its position), and a browser tab has no window to move.
pub(crate) fn center_reason(session: ve_native::Session) -> Result<(), &'static str> {
    if cfg!(target_arch = "wasm32") {
        Err("A browser tab has no window to move")
    } else if session == ve_native::Session::Wayland {
        Err(
            "On Wayland the compositor places windows; use its own command (Hyprland: centerwindow)",
        )
    } else {
        Ok(())
    }
}
