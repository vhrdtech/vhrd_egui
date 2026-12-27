//! The application shell every vhrd egui app on eframe is built on: the chrome of `ve_shell` (top bar, a left and
//! a right side panel, bottom bar, the About / Settings / Debug windows), a tiled area of
//! [`ve_widget::Widget`]s or the app's own view, and a layout that survives restarts (CHR-11, K10 of the chrome
//! design). [`host`] has the eframe adapters for an app that keeps a `ve_shell::Shell` itself, without widgets
//! (CHR-14).
//!
//! ```ignore
//! fn main() -> eframe::Result {
//!     let cx = ve_widget::context::Context::new(Box::new(MyAppState::default()));
//!     ve_native::run_native("My app", ve_native::native_options(), Box::new(|cc| {
//!         let options = ve_app::ShellOptions::new("My app", ve_basics::build_info!())
//!             .default_widgets(|| vec![Box::new(MyWidget::default())]);
//!         Ok(Box::new(ve_app::Shell::new(cc, cx, options)))
//!     }))
//! }
//! ```
//!
//! An app with a state of its own around the shell calls [`Shell::show`] from its `eframe::App::ui` with the
//! [`Slots`] it fills this frame (top bar items, bottom bar items, the side panels' contents, the centre as one
//! view or a [`ve_theme::split::Split`] of two) and runs the actions [`ShellOutput::fired`] names.
//!
//! An app whose state can't live in the widgets' [`Context`] (not `Send`, tied to the UI thread) shows its parts
//! as views (WID-12): it names them in [`ShellOptions::views`] and draws them each frame through [`Views`],
//! handed to [`Shell::show_views`]. They are tabs like the widgets', one of each, moved, split, closed and
//! opened again by the user. [`ShellOptions::default_layout`] arranges widgets and views in splits and tabs
//! ([`Layout`], WID-13).
//!
//! [`Shell::new`] turns on the VHRD theme (`ve_theme::Look`: following the desktop theme by default, a setting in
//! the Settings window, THM-18) and non-selectable labels
//! (`ve_basics::setup_labels`), restores the saved layout and calls [`Widget::init`] on every widget.
//! Widgets register themselves with `inventory::submit!(WidgetInfo { .. })` and show up in
//! *View → Open widget* (and the ➕ of every tab bar), grouped by [`ve_widget::WidgetInfo::group_path`] (WID-3).
//!
//! The chrome is `ve_shell`'s; `ve_app` adds the widgets as its `ve_shell::Body`:
//!
//! - Top bar (`ve_theme::topbar::TopBar`, CHR-8): the app's name and logo ([`ShellOptions::logo`]), the menus,
//!   the app's slot items, the build badge (the app menu of `ve_basics::AppMenu`, BAS-4: name, description,
//!   build, reset storage to defaults), the theme and settings buttons, window controls where the desktop has
//!   none. Every entry is an action of one registry (`ve_basics::actions`, CHR-1; [`Shell::actions_mut`]): the
//!   shell's *File* (Settings, Quit), *View* (Open widget, the panels, theme, reset layout), *Windows* (Debug,
//!   center), *Help* (About, reset UI memory), and the app's own ([`ShellOptions::actions`]).
//! - Side panels (`ve_theme::panel::SidePanel`, CHR-6): a left and a right one, each docking, floating,
//!   collapsing to its rail, hiding (its toggle at the top bar's end brings it back) and resizing; their places
//!   and widths are saved.
//! - Bottom bar (`ve_dash::BottomBar`, CHR-5): the app's items, the session's messages ([`Shell::messages`]),
//!   background jobs ([`Shell::jobs`]) and the frame-time readout.
//! - Windows (WID-8): Settings (`ve_theme::settings::SettingsPanel`, CHR-10: appearance, density, the bars, the
//!   app's own [`ShellOptions::settings`]), About, Debug (tile tree, tab bar settings, the Memory section with
//!   the widgets' parts, egui inspection).
//! - Quit (WID-9): when a widget says it is not closeable ([`Widget::is_closeable`]), quitting asks first and
//!   names the busy widgets.
//! - Frames (FRM-7): every widget sits in a `ve_frame::WidgetFrame`. Its ☰ menu pops the widget out as a
//!   floating window and back into the tiles, opens it alone in an OS window of its own (FRM-21), sends it to
//!   another OS window (which has tiles of its own), or to another machine when the app gives a transport
//!   ([`ShellOptions::remote`], [`Shell::receive`]). What [`Widget::frame_spec`] returns adds an LED, an ⓘ and
//!   the size switch.
//! - Pages (WID-15): each place of `Slots::nav` has widgets and tiles of its own ([`Shell::page`],
//!   [`ShellOptions::page_layout`]); an app without pages has one.
//! - [`Repainter`]: a cheap handle background tasks use to wake the UI.
//! - Frame recording (WID-11): every frame goes into a `ve_basics::perf` recorder ([`ShellOptions::recorder`],
//!   on by default), one frame across egui's passes. Each widget's `ui` runs in a scope named by its
//!   [`Widget::base_title`] with the widget's slot as the instance, so each widget has a row of its own; the
//!   `logic` of all widgets together runs in one scope, [`LOGIC_SCOPE`], a single row that names no widget.
//!   Also recorded: egui's repaint causes, eframe's CPU time of the
//!   whole frame and the monitor's refresh rate. Code with a `Ui` marks its own scopes through the recorder
//!   `ve_basics::perf::recorder(ui.ctx())` finds (fetch it once). [`Shell::readout`] holds the numbers to show
//!   (the bottom bar's frame readout); once frames stop, the shell wakes once to show the readout as idle, and
//!   that frame is not recorded.
//! - Input method echo (PLT-17): the `eframe::App` impl drops the input method's empty preedits from the raw
//!   input (`ve_native::ImeEchoFilter`), which on Wayland would repaint a focused text field without end. An
//!   app that wraps the shell in its own `eframe::App` forwards `raw_input_hook` to it.
//! - Trackpad pinch (PLT-21): on Wayland, where winit makes none, the same hook adds a pinch as egui's zoom
//!   (`ve_pinch::Pinch`), so `zoom_delta` sees it. [`Shell::new`] and [`Shell::in_window`] start it on their window,
//!   and each of the widgets' other OS windows has its own: a pinch zooms only the window it is over.
//! - [`prelude`]: what a widget implementation needs in one `use`.
//!
//! Persistence: with `persist` on (the default, [`ShellOptions::persist`]) the tile tree and the widgets go to
//! eframe storage, next to the chrome's state (side panels, splits, the bars' settings, open windows). A saved
//! layout is read part by part (WID-28). A widget that does not read, such as one of a type renamed or removed, keeps
//! its place and its saved data: its tile says so and offers to start it afresh. Of a widget that reads in part, only
//! the fields that do not are reset. When [`ShellOptions::layout_version`] was raised, [`ShellOptions::migrate_layout`]
//! takes the old layout over; without it the tiles start fresh. Old values that did not read are kept under a key of
//! their own, and one message names them ([`ve_shell::saved`]).

ve_i18n::locales!();

mod actions;
mod arrange;
mod at;
mod body;
mod debug;
mod grid;
pub mod host;
mod layout;
mod nest;
mod open;
mod owners;
pub mod prelude;
mod restore;
pub mod settings;
mod shown;
mod state;
mod tab;
mod tiles;
mod views;
mod widget_menu;
mod windows;

pub use actions::RESET_LAYOUT;
pub use at::At;
pub use grid::{Grid, Hands, Node};
pub use layout::{Layout, Side};
pub use open::Open;
pub use state::ArrangementError;
pub use ve_frame::{SlotId, TileKey, ViewportSlot, clicked_header, drawn_root, drawn_tile};
pub use ve_shell;
pub use ve_shell::{
    ABOUT, CAUSES_PER_FRAME_MAX, CENTER, DEBUG, LEFT_PANEL, LOGIC_SCOPE, QUIT, RESET_UI_MEMORY,
    RIGHT_PANEL, Repainter, ResumeSettings, SETTINGS, ShellOutput, Slots, THEME, ZOOM_IN, ZOOM_OUT,
    ZOOM_RESET,
};
pub use views::{ViewInfo, Views, can_leave_main_window};
pub use widget_menu::registered_widgets;

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::PathBuf;
use std::sync::Arc;

use egui::Ui;
use ve_basics::BuildInfo;
use ve_basics::actions::Action;
use ve_basics::perf::{Readout, Recorder, Shown};
use ve_basics::trim::{Owned, TrimLevel, TrimReport};
use ve_dash::{Jobs, Messages};
use ve_frame::{FrameState, Parcel, Remote};
use ve_shell::{Load, Save};
use ve_theme::topbar::{Desktop, Logo};
use ve_widget::Widget;
use ve_widget::context::Context;

use crate::body::Tiles;
use crate::host::{EframeLoad, EframeSave};
use crate::state::{Desk, Layouts, Page, State, Versions};
use crate::tiles::Behavior;
use crate::views::{NoViews, ViewTable};
use crate::windows::{Common, MainShare, Parts, Rule};

/// Draws a part of the shell the app fills in (side panel, app settings), with the widgets' shared context.
pub type UiFn = Box<dyn FnMut(&mut Ui, &Context)>;

/// What the shell needs to know about the app: the chrome's options and the widgets'. Build with
/// [`ShellOptions::new`] and the setters.
pub struct ShellOptions {
    /// The chrome's options: name, description, build, logo, actions, persistence, the panels' titles, the
    /// look, the recorder.
    pub shell: ve_shell::ShellOptions,
    /// The layout of a fresh start and of *View → Reset layout*: [`Self::default_widgets`] as tabs, or
    /// [`Self::default_layout`]. Every page without a layout of its own starts with it.
    pub default_layout: Box<dyn Fn() -> Layout>,
    /// The fresh layouts of pages, by place id ([`Self::page_layout`]).
    pub page_layouts: BTreeMap<String, Box<dyn Fn() -> Layout>>,
    /// Takes a layout saved with an older [`Self::layout_version`] to this one: gets that version and the desks, a map
    /// of owners to maps of pages to desks, as [`Shell::arrangement`] has them under `desks`. `None`: the tiles start
    /// fresh when the version was raised.
    pub migrate_layout: Option<fn(from: u32, desks: &mut serde_json::Value)>,
    /// The app's own views (WID-12), drawn through [`Views`].
    pub views: &'static [ViewInfo],
    /// Which registered widgets the open-widget menus offer, e.g. by [`ve_widget::WidgetInfo::tags`].
    pub widget_filter: fn(&ve_widget::WidgetInfo) -> bool,
    /// Draws over the widgets of each extra OS window, last in its frame, in that window's context: a mark, a notice.
    /// The app draws over the main window itself.
    pub over_windows: Option<fn(&egui::Context)>,
    /// Contents of the left side panel (`ve_theme::panel::SidePanel`: docks left or right, floats, collapses to
    /// its rail, hides behind its top-bar toggle, resizes); [`Slots::left`] gives it per frame instead.
    pub side_panel: Option<UiFn>,
    /// Contents of the right side panel; [`Slots::right`] gives it per frame instead.
    pub right_panel: Option<UiFn>,
    /// The app's part of the Settings window, a category of its own.
    pub settings: Option<UiFn>,
    /// The app's transport to other machines: with it the widgets' menus offer *Send to another machine*;
    /// without it the entry is disabled and says why. The receiving side calls [`Shell::receive`].
    pub remote: Option<Box<dyn Remote>>,
}

/// Setters that hand on to the chrome's options, each documented there.
macro_rules! chrome_setters {
    ($($name:ident($($arg:ident: $ty:ty),*);)*) => {
        $(
            #[doc = concat!("See [`ve_shell::ShellOptions::", stringify!($name), "`].")]
            pub fn $name(mut self, $($arg: $ty),*) -> Self {
                self.shell = self.shell.$name($($arg),*);
                self
            }
        )*
    };
}

impl ShellOptions {
    /// Options with a name and build info; persistence on, no default widgets, every widget in the menus.
    pub fn new(app_name: impl Into<String>, build_info: BuildInfo) -> Self {
        Self {
            shell: ve_shell::ShellOptions::new(app_name, build_info).resets(RESETS),
            default_layout: Box::new(|| Layout::Tabs(Vec::new())),
            page_layouts: BTreeMap::new(),
            migrate_layout: None,
            views: &[],
            widget_filter: |_| true,
            over_windows: None,
            side_panel: None,
            right_panel: None,
            settings: None,
            remote: None,
        }
    }

    chrome_setters! {
        description(description: impl Into<String>);
        logo(logo: Logo<'static>);
        actions(actions: impl IntoIterator<Item = Action>);
        scope(key: impl Into<String>);
        desktop_theme(path: Option<PathBuf>);
        desktop(desktop: Desktop);
        persist(persist: bool);
        layout_version(version: u32);
        slot_panels(left: bool, right: bool);
        first_tool(id: impl Into<String>);
        panels_shown(left: ve_theme::panel::Shown, right: ve_theme::panel::Shown);
        recorder(recorder: Recorder);
        readout(readout: Readout);
        frame_readout(on: bool);
        trim(part: impl Owned + 'static);
    }

    /// A fresh layout of `widgets` as tabs, the first one active.
    pub fn default_widgets(mut self, widgets: fn() -> Vec<Box<dyn Widget>>) -> Self {
        self.default_layout = Box::new(move || Layout::tabs_of(widgets()));
        self
    }

    /// See [`Self::default_layout`].
    pub fn default_layout(mut self, layout: impl Fn() -> Layout + 'static) -> Self {
        self.default_layout = Box::new(layout);
        self
    }

    /// The fresh layout of the page `place` (a place of `Slots::nav`), apart from [`Self::default_layout`].
    pub fn page_layout(
        mut self,
        place: impl Into<String>,
        layout: impl Fn() -> Layout + 'static,
    ) -> Self {
        self.page_layouts.insert(place.into(), Box::new(layout));
        self
    }

    /// See the field `migrate_layout`.
    pub fn migrate_layout(mut self, step: fn(from: u32, desks: &mut serde_json::Value)) -> Self {
        self.migrate_layout = Some(step);
        self
    }

    /// See [`Self::views`].
    pub fn views(mut self, views: &'static [ViewInfo]) -> Self {
        self.views = views;
        self
    }

    /// See [`Self::over_windows`].
    pub fn over_windows(mut self, draw: fn(&egui::Context)) -> Self {
        self.over_windows = Some(draw);
        self
    }

    /// See [`Self::widget_filter`].
    pub fn widget_filter(mut self, filter: fn(&ve_widget::WidgetInfo) -> bool) -> Self {
        self.widget_filter = filter;
        self
    }

    /// See [`Self::side_panel`]: the left panel titled `title` holding what `ui` draws.
    pub fn side_panel(
        mut self,
        title: impl Into<String>,
        ui: impl FnMut(&mut Ui, &Context) + 'static,
    ) -> Self {
        self.shell.side_panel_title = title.into();
        self.side_panel = Some(Box::new(ui));
        self
    }

    /// See [`Self::right_panel`]: the right panel titled `title` holding what `ui` draws.
    pub fn right_panel(
        mut self,
        title: impl Into<String>,
        ui: impl FnMut(&mut Ui, &Context) + 'static,
    ) -> Self {
        self.shell.right_panel_title = title.into();
        self.right_panel = Some(Box::new(ui));
        self
    }

    /// See [`Self::settings`].
    pub fn settings(mut self, ui: impl FnMut(&mut Ui, &Context) + 'static) -> Self {
        self.settings = Some(Box::new(ui));
        self
    }

    /// See [`Self::remote`].
    pub fn remote(mut self, remote: impl Remote + 'static) -> Self {
        self.remote = Some(Box::new(remote));
        self
    }
}

/// A closure with the widgets' context as one the chrome calls.
fn with_context(ui: Option<UiFn>, cx: &Context) -> Option<ve_shell::UiFn> {
    let mut ui = ui?;
    let cx = cx.clone();
    Some(Box::new(move |u: &mut Ui| ui(u, &cx)))
}

/// Where [`Shell::reveal_widget`] found the widget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revealed {
    /// The owner whose layout holds it, for [`Shell::show_owner`].
    pub owner: String,
    /// The page that holds it, a place of [`Slots::nav`]; empty in an app without pages.
    pub page: String,
}

/// The app shell: `ve_shell`'s chrome with tiles of widgets. Implements [`eframe::App`]; apps with more around it
/// call [`Shell::show`] (or [`Shell::ui`]) themselves.
pub struct Shell {
    chrome: ve_shell::Shell,
    cx: Context,
    state: State,
    versions: Versions,
    behavior: Behavior,
    layouts: Layouts,
    /// The desk shown: the owner in front and the page; transient.
    page: Page,
    remote: Option<Box<dyn Remote>>,
    /// The app's name, for the titles of the other OS windows.
    app_name: String,
    /// Drops the input method's echo from the raw input (PLT-17).
    ime: ve_native::ImeEchoFilter,
    /// A trackpad pinch on Wayland as egui's zoom (PLT-21); feeds nothing off eframe.
    pinch: ve_pinch::Pinch,
    /// Set when the other OS windows run by themselves ([`Self::in_window`]).
    windows: Option<Arc<Common>>,
    /// What the person does in the main window, as of its last frame.
    hands: Hands,
}

/// The windows of a shell that ends save their widgets and close; the next start brings them back.
impl Drop for Shell {
    fn drop(&mut self) {
        if let Some(windows) = &self.windows {
            windows.end();
        }
    }
}

impl Shell {
    /// Set up theme and labels, restore the saved layout (if [`ShellOptions::persist`]) and init every widget.
    pub fn new(cc: &eframe::CreationContext<'_>, cx: Context, options: ShellOptions) -> Self {
        let load = cc.storage.map(EframeLoad);
        let mut app = Self::with_load(
            &cc.egui_ctx,
            load.as_ref().map(|l| l as &dyn Load),
            cx,
            options,
        );
        app.pinch = windows::eframe_pinch(cc);
        app
    }

    /// [`Self::new`] in a window of [`ve_native::run_windows`]: the widgets' other OS windows run by themselves (WID-24), on
    /// Wayland each on a thread of its own, so none waits for another. The shell is the window's [`ve_native::WindowApp`].
    pub fn in_window(window: &ve_native::WindowCx<'_>, cx: Context, options: ShellOptions) -> Self {
        let load = window.storage.map(EframeLoad);
        let load = load.as_ref().map(|l| l as &dyn Load);
        let mut app = Self::with_load(&window.egui_ctx, load, cx, options);
        app.pinch = windows::pinch(window);
        app.windows = Some(Arc::new(Common::new(Parts {
            main: &window.egui_ctx,
            windows: &window.windows,
            behavior: &app.behavior,
            app_name: &app.app_name,
            is_persisted: app.chrome.options().persist,
            messages: app.chrome.messages(),
            shortcuts: app.chrome.shortcuts(),
            frames: app.chrome.window_frames(),
        })));
        app
    }

    /// [`Self::new`] on a plain egui context, restoring from `load` (if [`ShellOptions::persist`]): a host
    /// that is not eframe, a test with a store of its own. [`Self::save`] writes to the same keys. The widgets' other OS
    /// windows are drawn with the main one.
    pub fn with_load(
        ctx: &egui::Context,
        load: Option<&dyn Load>,
        cx: Context,
        options: ShellOptions,
    ) -> Self {
        let ShellOptions {
            mut shell,
            default_layout,
            page_layouts,
            migrate_layout,
            views,
            widget_filter,
            over_windows,
            side_panel,
            right_panel,
            settings,
            remote,
        } = options;
        let app_actions = std::mem::take(&mut shell.actions);
        shell.actions = actions::widget_actions(widget_filter, views);
        shell.actions.extend(app_actions);
        shell.side_panel = with_context(side_panel, &cx);
        shell.right_panel = with_context(right_panel, &cx);
        shell.settings = with_context(settings, &cx);
        let versions = Versions {
            layout: shell.layout_version,
            migrate: migrate_layout,
        };
        let app_name = shell.app_name.clone();
        let load = load.filter(|_| shell.persist);
        let scope = shell.scope.clone();
        let (state, unread) = State::load(load, versions, scope.as_deref());
        let mut chrome = ve_shell::Shell::new(ctx, load, shell);
        chrome.keep_unread(&state::saved_key(scope.as_deref()), unread);
        let page = Page {
            owner: String::new(),
            id: chrome.place().unwrap_or_default().to_owned(),
            title: String::new(),
        };
        let mut app = Self {
            chrome,
            behavior: Behavior {
                over_windows,
                ..Behavior::new(cx.clone(), widget_filter, ViewTable(views), scope.clone())
            },
            cx,
            state,
            versions,
            layouts: Layouts {
                default: default_layout,
                pages: page_layouts,
                scope,
            },
            page,
            remote,
            app_name,
            ime: ve_native::ImeEchoFilter::new(),
            pinch: ve_pinch::Pinch::default(),
            windows: None,
            hands: Hands::default(),
        };
        app.init_widgets();
        app
    }

    /// The chrome this shell draws on.
    pub fn chrome(&self) -> &ve_shell::Shell {
        &self.chrome
    }

    /// The chrome, to pick the left panel's tab ([`ve_shell::Shell::pick_left_tab`]) or place
    /// ([`ve_shell::Shell::pick_place`]) and the like.
    pub fn chrome_mut(&mut self) -> &mut ve_shell::Shell {
        &mut self.chrome
    }

    /// A handle background tasks use to request a repaint.
    pub fn repainter(&self) -> Repainter {
        self.chrome.repainter()
    }

    /// The recorder every frame goes into; also in the egui context (`ve_basics::perf::recorder`).
    pub fn recorder(&self) -> &Recorder {
        self.chrome.recorder()
    }

    /// The performance numbers to show, held at the readout's rate ([`ShellOptions::readout`]).
    pub fn readout(&self) -> &Shown {
        self.chrome.readout()
    }

    /// The action registry of the menus and keys: the shell's and the app's actions. Set an app action's
    /// enabled state with its reason (`set_enabled`) and its check (`set_checked`) here, each frame or when
    /// they change; `on` runs a handler as it fires.
    pub fn actions_mut(&mut self) -> &mut ve_basics::actions::Actions {
        self.chrome.actions_mut()
    }

    /// The session's messages on the bottom bar; any thread may push to a clone.
    pub fn messages(&self) -> &Messages {
        self.chrome.messages()
    }

    /// The background jobs on the bottom bar; any thread may start one on a clone.
    pub fn jobs(&self) -> &Jobs {
        self.chrome.jobs()
    }

    /// Hand eframe's frame info to the recorder: the whole previous frame's CPU time and the monitor's refresh.
    /// [`eframe::App::ui`] does this; an app that calls [`Self::show`] itself calls this first.
    pub fn host_frame(&mut self, frame: &eframe::Frame) {
        host::host_frame(&mut self.chrome, frame);
    }

    /// The shared context handed to every widget.
    pub fn context(&self) -> &Context {
        &self.cx
    }

    /// Open `widget` as a new tab next to the others on the page shown and make it the active one; calls
    /// [`Widget::init`].
    pub fn open_widget(&mut self, mut widget: Box<dyn Widget>) {
        widget.init(&self.cx);
        body::open_in(self.desk(), widget, None, ViewportSlot::MAIN);
    }

    /// Open `widget` on the page shown as a tile of its own at `side` of all the open tiles, over `share` of the room
    /// (WID-22); calls [`Widget::init`]. The open tiles keep their tabs, splits and open tabs and share the rest. When
    /// a widget of its type, or the same app view, is open on the page, that one comes forward and `widget` is dropped.
    ///
    /// # Panics
    ///
    /// When `share` is not between 0 and 1.
    pub fn open_widget_beside(&mut self, mut widget: Box<dyn Widget>, side: Side, share: f32) {
        assert!(
            share > 0.0 && share < 1.0,
            "a share of the room, both tiles visible: {share}"
        );
        widget.init(&self.cx);
        body::open_beside_in(self.desk(), widget, side, share);
    }

    /// Open `widget` on the page shown at the tile of the first widget there that `matches` (WID-23), in that one's OS
    /// window; calls [`Widget::init`]. A window that runs by itself ([`Self::in_window`]) opens it on its own thread, in its
    /// next frame. The other tiles stay as they are. It opens beside an open one of its type too.
    ///
    /// # Errors
    ///
    /// Gives `widget` back, not initialised, when no widget of the page matches, or the one that does floats or is alone
    /// in its OS window.
    ///
    /// # Panics
    ///
    /// When the share of [`At::Side`] is not between 0 and 1.
    pub fn open_widget_at(
        &mut self,
        widget: Box<dyn Widget>,
        matches: impl Fn(&dyn Widget) -> bool,
        at: At,
    ) -> Result<(), Box<dyn Widget>> {
        at.check();
        let cx = self.cx.clone();
        let init = |widget: &mut dyn Widget| widget.init(&cx);
        let desk = self.desk();
        at::open_at_in(desk, (widget, init), |s| matches(s.widget.as_ref()), at)?;
        desk.refresh();
        Ok(())
    }

    /// [`Self::open_widget_at`] the very tile `beside`, on its desk and page whichever is shown (WID-27).
    ///
    /// # Errors
    ///
    /// Gives `widget` back, not initialised, when that tile closed, floats or is alone in its OS window.
    ///
    /// # Panics
    ///
    /// When the share of [`At::Side`] is not between 0 and 1.
    pub fn open_widget_by(
        &mut self,
        widget: Box<dyn Widget>,
        beside: TileKey,
        at: At,
    ) -> Result<(), Box<dyn Widget>> {
        at.check();
        let cx = self.cx.clone();
        let init = |widget: &mut dyn Widget| widget.init(&cx);
        let mut desks = self.state.desks.iter_mut();
        let Some(desk) = desks.find(|desk| desk.serial == beside.desk) else {
            return Err(widget);
        };
        at::open_at_in(desk, (widget, init), |s| s.id == beside.slot, at)?;
        desk.refresh();
        Ok(())
    }

    /// Open a widget that another machine sent ([`ShellOptions::remote`] on that side) on the page shown: it is
    /// rebuilt from what was saved of it, [`Widget::init`] runs, and it shows up as a new tab with its size
    /// switch as it was. `Err` when this build doesn't know the widget type or can't read it.
    pub fn receive(&mut self, parcel: Parcel) -> Result<(), String> {
        let mut widget: Box<dyn Widget> = serde_json::from_str(&parcel.widget)
            .map_err(|e| format!("{}: unreadable widget, {e}", parcel.title))?;
        widget.init(&self.cx);
        self.desk().widgets.add_with(widget, parcel.frame_state());
        Ok(())
    }

    /// Open the app's view `key` ([`ShellOptions::views`]) as a tab next to the others on the page shown, or
    /// bring its tab forward when it is open there.
    pub fn open_view(&mut self, key: &str) {
        body::open_view_in(self.desk(), key, None, ViewportSlot::MAIN);
    }

    /// Bring forward the tab of the first open widget that `matches` (WID-21), such as the one a message links to:
    /// it becomes the active tab of its tile. Returns the desk that holds it, for the app to show:
    /// [`Self::show_owner`] and [`ve_shell::Shell::pick_place`]; `None` when no open widget matches.
    ///
    /// The page shown is searched first, then the other pages of the owner in front, then the other owners. A widget
    /// that floats or is alone in its OS window stays where it is.
    pub fn reveal_widget(&mut self, matches: impl Fn(&dyn Widget) -> bool) -> Option<Revealed> {
        let mut pages = self.state.desks.pages();
        // Stable: false sorts first, the rest keeps its order.
        pages.sort_by_key(|p| (p.owner != self.page.owner, p.id != self.page.id));
        let found = pages.into_iter().find(|page| {
            let desk = self.state.desks.get_mut(page);
            desk.is_some_and(|desk| body::reveal_in(desk, &matches))
        })?;
        Some(Revealed {
            owner: found.owner,
            page: found.id,
        })
    }

    /// Whether the app's view `key` is open on the page shown: in a tile, floating or in another OS window.
    pub fn is_view_open(&self, key: &str) -> bool {
        self.page_widgets(&self.page.id)
            .any(|w| w.app_view() == Some(key))
    }

    /// The page shown: the place of `Slots::nav` the last frame showed (before the first frame, the one the
    /// chrome restored); empty in an app without pages. Each page has widgets and tiles of its own (WID-15).
    pub fn page(&self) -> &str {
        &self.page.id
    }

    /// Bring `owner` (an [`Owner::key`](ve_widget::Owner::key), such as a project's path) to the front: every page
    /// shows the widgets, tiles and floating windows of that owner, and what opens goes there (WID-20). `""` is the
    /// desk of no owner, in front until the first call.
    ///
    /// Each owner keeps its own layout, saved with the shell's; which one is in front is the app's to say after a
    /// start. A page the owner never showed gets its fresh layout. The other owners' OS windows stay open.
    pub fn show_owner(&mut self, owner: &str) {
        owner.clone_into(&mut self.page.owner);
    }

    /// The owner in front ([`Self::show_owner`]).
    pub fn owner(&self) -> &str {
        &self.page.owner
    }

    /// The owners with a layout here, open or restored from the last run; `""` is among them while the desk of no
    /// owner was shown. An app closes those it does not open again ([`Self::close_owner`]).
    pub fn owners(&self) -> impl Iterator<Item = &str> {
        self.state.desks.0.keys().map(String::as_str)
    }

    /// Close every widget of `owner`'s layout, on every page and in every OS window, and forget the layout. Closing
    /// does not ask, as [`Self::retain`]. An owner still in front starts again with the fresh layout.
    pub fn close_owner(&mut self, owner: &str) {
        self.state.desks.0.remove(owner);
    }

    /// Whether `page` of the owner in front holds no widget: never shown and with an empty fresh layout, or all
    /// closed. An app shows such a page's empty state by giving it as a place without `Tab::body`.
    pub fn is_page_empty(&self, page: &str) -> bool {
        match self.state.desks.get(&self.page.owner, page) {
            Some(desk) => desk.slots().next().is_none(),
            None => matches!(self.layouts.of(page), Layout::Tabs(t) if t.is_empty()),
        }
    }

    /// The open widgets of `page` of the owner in front, in the order they were opened: tiles, floating windows and
    /// other OS windows alike. An app view is one too ([`Widget::app_view`]).
    ///
    /// Where the OS windows run by themselves ([`Self::in_window`]), a widget of another one is a copy, not initialised:
    /// its type and seed as that window last told them, at most a second old while it draws. Such copies come last.
    pub fn page_widgets(&self, page: &str) -> impl Iterator<Item = &dyn Widget> {
        self.state
            .desks
            .get(&self.page.owner, page)
            .into_iter()
            .flat_map(|d| d.slots().map(|s| s.widget.as_ref()))
    }

    /// Every open widget of every owner and page, page by page in the order they were opened; copies as in
    /// [`Self::page_widgets`].
    pub fn widgets(&self) -> impl Iterator<Item = &dyn Widget> {
        self.state
            .desks
            .iter()
            .flat_map(|d| d.slots().map(|s| s.widget.as_ref()))
    }

    /// The band colour of `owner` in `ctx`'s theme (CHR-64), as its tiles show it this frame: for the app's own
    /// list of owners. `None` while widgets of fewer than two owners are open, or `owner` has none open.
    pub fn owner_band(
        &self,
        ctx: &egui::Context,
        owner: &ve_widget::Owner,
    ) -> Option<egui::Color32> {
        let tokens = ve_theme::Tokens::of(ctx, ctx.theme());
        self.behavior.owners.band(owner, &tokens.colors)
    }

    /// Where each open widget sits and what its size switch is set to, in the order of [`Self::widgets`].
    pub fn frames(&self) -> impl Iterator<Item = &FrameState> {
        self.state
            .desks
            .iter()
            .flat_map(|d| d.slots().map(|s| &s.frame))
    }

    /// Draw the whole shell into the root `ui` with nothing from the app this frame: [`Self::show`] with
    /// empty [`Slots`].
    pub fn ui(&mut self, ui: &mut Ui) {
        let _ = self.show(ui, Slots::new());
    }

    /// Draw the whole shell into the root `ui` with what the app puts into it this frame: top bar, bottom bar,
    /// side panels, windows, the centre (the app's view, or the tiles), floating widgets, the other OS windows,
    /// the quit dialog. Returns the app's actions that fired and what the bars and panels reported.
    pub fn show(&mut self, ui: &mut Ui, slots: Slots<'_>) -> ShellOutput {
        self.show_views(ui, slots, &mut NoViews)
    }

    /// [`Self::show`] with the app's views drawn by `views` ([`ShellOptions::views`], WID-12).
    pub fn show_views(
        &mut self,
        ui: &mut Ui,
        slots: Slots<'_>,
        views: &mut dyn Views,
    ) -> ShellOutput {
        let shown = self.state.desks.get(&self.page.owner, &self.page.id);
        self.hands = shown.map_or_else(Hands::default, |desk| Hands::of(ui.ctx(), &desk.widgets));
        let messages = self.chrome.messages().clone();
        let mut body = Tiles::new(
            &self.cx,
            &mut self.state,
            &mut self.behavior,
            &self.layouts,
            views,
            self.remote.as_deref_mut(),
            messages,
            &self.app_name,
            self.windows.as_ref(),
            &mut self.page,
        );
        self.chrome.show_with(ui, slots, &mut body)
    }

    /// The frame's logic: presence, memory pressure and the trims they call for, then every widget's
    /// [`Widget::logic`]; also while the window is hidden and nothing is drawn (CHR-29). [`eframe::App::logic`]
    /// calls it; [`Self::show`] does when the host did not.
    pub fn logic(&mut self, ctx: &egui::Context) {
        let mut views = NoViews;
        let mut body = Tiles::new(
            &self.cx,
            &mut self.state,
            &mut self.behavior,
            &self.layouts,
            &mut views,
            self.remote.as_deref_mut(),
            self.chrome.messages().clone(),
            &self.app_name,
            self.windows.as_ref(),
            &mut self.page,
        );
        self.chrome.logic_with(ctx, &mut body);
    }

    /// The app's actions fired since the last frame by keys pressed in the widgets' other OS windows
    /// (`ve_shell::Shell::take_fired`): for an app that acts on them while its main window is hidden, after
    /// [`Self::logic`]. Those it leaves are in the next [`ShellOutput::fired`].
    pub fn take_fired(&mut self) -> Vec<ve_basics::actions::Fired> {
        self.chrome.take_fired()
    }

    /// Trims the memory the app can rebuild at `level` (BAS-13): the context's trim registry, every widget's
    /// ([`Widget::trim`]), the app's own (`ve_shell::ShellOptions::trim`), then the heap.
    pub fn trim(&mut self, ctx: &egui::Context, level: TrimLevel) -> &TrimReport {
        let mut views = NoViews;
        let mut body = Tiles::new(
            &self.cx,
            &mut self.state,
            &mut self.behavior,
            &self.layouts,
            &mut views,
            self.remote.as_deref_mut(),
            self.chrome.messages().clone(),
            &self.app_name,
            self.windows.as_ref(),
            &mut self.page,
        );
        self.chrome.trim_with(ctx, level, &mut body)
    }

    /// The shell's arrangement: every owner's and page's widgets with their seeds and frame state, and their tile
    /// trees in the main and the other OS windows. Not the chrome (theme, panels, bars). It carries no scope: any
    /// shell of the app takes it with [`Self::arrange`].
    pub fn arrangement(&self) -> Result<serde_json::Value, ArrangementError> {
        let mut whole = self.state.whole()?;
        // of a newer build perhaps, for its next start: here it is one of this
        whole["version"] = serde_json::to_value((state::SHELL_VERSION, self.versions.layout))?;
        Ok(whole)
    }

    /// Replace the widgets and tiles with `arrangement` (from [`Self::arrangement`]) in place: the chrome, its
    /// messages and jobs stay. The new widgets are initialised; the old ones are dropped. A widget that does not read
    /// keeps its place, as in a saved layout (WID-28). A failed arrangement changes nothing.
    pub fn arrange(&mut self, arrangement: serde_json::Value) -> Result<(), ArrangementError> {
        let (state, unread) =
            State::from_arrangement(arrangement, self.versions, self.chrome.scope())?;
        self.state = state;
        self.chrome.keep_unread(ARRANGEMENT, unread);
        self.init_widgets();
        Ok(())
    }

    /// The arrangement of `owner`'s layout alone (`""` for the desk of no owner), cut to the widgets `keep` keeps
    /// (CHR-66). It does not name the owner: [`Self::arrange_beside`] gives it to any, such as the same project under
    /// the key of its next session.
    ///
    /// A tab is a child of the root tabs container of a page's grid or of an extra OS window's grid; a root that
    /// is no tabs container is one tab; a floating widget, or one alone in its OS window, is a tab of its own.
    /// `keep(widget, tab)` gets the widget and all widgets of its tab, itself among them. Splits keep their
    /// shares, emptied containers and tabs go, extra OS windows keep only what is left, a page left without
    /// widgets is not in it. The shell is not changed.
    pub fn arrangement_of(
        &self,
        owner: &str,
        keep: impl Fn(&dyn Widget, &[&dyn Widget]) -> bool,
    ) -> Result<serde_json::Value, ArrangementError> {
        let mut part = State::new(self.versions.layout);
        if let Some(open) = self.state.desks.0.get(owner) {
            let mut whole = self.state.whole()?;
            let mut pages: BTreeMap<String, Desk> =
                serde_json::from_value(whole["desks"][owner].take())?;
            pages.retain(|page, desk| {
                let kept = open
                    .get(page)
                    .map(|open| {
                        let mut kept = arrange::kept(open, &keep);
                        for copy in open.copies.values() {
                            kept.extend(arrange::kept(&copy.desk, &keep));
                        }
                        kept
                    })
                    .unwrap_or_default();
                arrange::cut(desk, &kept);
                !desk.widgets.is_empty()
            });
            part.desks.0.insert(String::new(), pages);
        }
        Ok(serde_json::to_value(&part)?)
    }

    /// Give `arrangement` (from [`Self::arrangement_of`] or [`Self::arrangement`]) to `owner`, page by page (CHR-66),
    /// such as the layout a reopened project kept, beside the other owners'.
    ///
    /// A page `owner` has no layout of takes the arrangement's as it is, splits included, in place of the fresh one.
    /// On a page it has, the tabs and extra OS windows are added to those open. Call [`Self::close_owner`] first to
    /// replace them.
    ///
    /// There the open widgets are not touched: the same instances with their state, slots and OS windows. The added
    /// widgets get fresh slots and OS window numbers, so two arrangements made with the same numbers don't
    /// collide, and only they are initialised. An app view open on the page already is not added again. A page's
    /// root that is a split becomes the first tab of a tabs container. The added tab active in `arrangement` is the
    /// active one, the first added when that one is not added. Tabs that are splits last until the page is next
    /// drawn, for [`Self::retain`] to pick among: then the active one takes the page and the others' widgets become
    /// tabs of its first tile.
    /// A failed arrangement changes nothing.
    pub fn arrange_beside(
        &mut self,
        owner: &str,
        arrangement: serde_json::Value,
    ) -> Result<(), ArrangementError> {
        let (from, unread) =
            State::from_arrangement(arrangement, self.versions, self.chrome.scope())?;
        self.chrome.keep_unread(ARRANGEMENT, unread);
        let scope = self.layouts.scope.as_deref();
        let cx = &self.cx;
        for (id, mut added) in from.desks.0.into_values().flatten() {
            let name = state::desk_name(owner, &id);
            let pages = self.state.desks.0.entry(owner.to_owned()).or_default();
            match pages.entry(id) {
                Entry::Occupied(open) => {
                    arrange::add_beside(open.into_mut(), added, scope, &name, |w| w.init(cx));
                }
                Entry::Vacant(free) => {
                    added.reseat(scope, &name);
                    for slot in added.widgets.iter_mut() {
                        slot.widget.init(cx);
                    }
                    free.insert(added);
                }
            }
        }
        Ok(())
    }

    /// Close the widgets `keep` does not keep, of every owner, on every page and in every OS window (CHR-66): `keep`
    /// as for [`Self::arrangement_of`]. Closing does not ask: a widget that is busy ([`Widget::is_closeable`]) is
    /// closed too unless `keep` keeps it. Emptied containers and tabs go; a page left empty stays empty.
    ///
    /// An OS window that runs by itself ([`Self::in_window`]) asks `keep` on its own thread, in its next frame.
    pub fn retain(
        &mut self,
        keep: impl Fn(&dyn Widget, &[&dyn Widget]) -> bool + Send + Sync + 'static,
    ) {
        let keep: Rule = Arc::new(keep);
        for desk in self.state.desks.iter_mut() {
            MainShare::receive(desk);
            let kept = arrange::kept(desk, &*keep);
            arrange::cut(desk, &kept);
            for copy in desk.copies.values_mut() {
                let kept = arrange::kept(&copy.desk, &*keep);
                arrange::cut(&mut copy.desk, &kept);
            }
            if let Some(share) = &desk.share {
                share.retain(&keep);
            }
        }
    }

    /// Write the chrome's state and, with [`ShellOptions::persist`] on, the layout and widgets to `storage`.
    /// [`eframe::App::save`] does this to eframe's storage.
    pub fn save(&mut self, storage: &mut dyn Save) {
        self.chrome.save(storage);
        if self.chrome.options().persist {
            let _saving = self.windows.as_ref().map(|w| w.saving());
            self.state.save(storage, self.chrome.scope());
        }
    }

    /// The desk of the page shown, made when it is new.
    fn desk(&mut self) -> &mut Desk {
        body::desk(&mut self.state.desks, &self.layouts, &self.cx, &self.page)
    }

    fn init_widgets(&mut self) {
        for slot in self
            .state
            .desks
            .iter_mut()
            .flat_map(|d| d.widgets.iter_mut())
        {
            slot.widget.init(&self.cx);
        }
    }
}

impl eframe::App for Shell {
    // eframe calls `logic` before every `ui`: the host's facts go in before the frame's recording begins there.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.host_frame(frame);
        Shell::logic(self, ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        Shell::ui(self, ui);
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.ime.filter(raw_input);
        self.pinch.feed(raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        Shell::save(self, &mut EframeSave(storage));
    }

    fn persist_egui_memory(&self) -> bool {
        self.chrome.options().persist
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

impl ve_native::WindowApp for Shell {
    fn logic(&mut self, ctx: &egui::Context, window: &mut ve_native::WindowFrame<'_>) {
        host::window_frame(&mut self.chrome, window);
        Shell::logic(self, ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _window: &mut ve_native::WindowFrame<'_>) {
        Shell::ui(self, ui);
    }

    fn raw_input(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        self.ime.filter(input);
        self.pinch.feed(input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        Shell::save(self, &mut EframeSave(storage));
    }

    fn persist_egui_memory(&self) -> bool {
        self.chrome.options().persist
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

/// What the values of an arrangement that did not read are kept as, in place of a storage key.
const ARRANGEMENT: &str = "arrangement";

/// What *Reset storage to defaults* puts back, for its confirm dialog.
const RESETS: &str = "the layout, every widget and its settings, the panels, the bars, the open windows and the theme switch";
