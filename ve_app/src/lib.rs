//! The application shell every vhrd egui app on eframe is built on: the chrome of `ve_shell` (top bar, a left and
//! a right side panel, bottom bar, the About / Settings / Debug windows), a tiled area of
//! [`ve_widget::Widget`]s or the app's own view, and a layout that survives restarts (CHR-11, K10 of the chrome
//! design). [`host`] has the eframe adapters for an app that keeps a `ve_shell::Shell` itself, without widgets
//! (CHR-14).
//!
//! ```ignore
//! fn main() -> eframe::Result {
//!     let cx = ve_widget::context::Context::new(Box::new(MyAppState::default()));
//!     eframe::run_native("My app", ve_native::native_options(), Box::new(|cc| {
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
//!   floating window and back into the tiles, sends it to another OS window (which has tiles of its own), or to
//!   another machine when the app gives a transport ([`ShellOptions::remote`], [`Shell::receive`]). What
//!   [`Widget::frame_spec`] returns adds an LED, an ⓘ and the size switch.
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
//!   (`ve_pinch::Pinch`), so `zoom_delta` sees it; [`Shell::new`] starts it on eframe's window.
//! - [`prelude`]: what a widget implementation needs in one `use`.
//!
//! Persistence: with `persist` on (the default, [`ShellOptions::persist`]) the tile tree and the widgets go to
//! eframe storage, next to the chrome's state (side panels, splits, the bars' settings, open windows). A saved
//! layout is dropped (with a log line) when it no longer deserializes — a widget type was renamed or removed —
//! or when [`ShellOptions::layout_version`] changed.

mod actions;
mod debug;
pub mod host;
mod layout;
pub mod prelude;
mod state;
mod tab;
mod tiles;
mod views;
mod widget_menu;

pub use actions::RESET_LAYOUT;
pub use layout::Layout;
pub use ve_shell;
pub use ve_shell::{
    ABOUT, CAUSES_PER_FRAME_MAX, CENTER, DEBUG, LEFT_PANEL, LOGIC_SCOPE, QUIT, RESET_UI_MEMORY,
    RIGHT_PANEL, Repainter, ResumeSettings, SETTINGS, ShellOutput, Slots, THEME, ZOOM_IN, ZOOM_OUT,
    ZOOM_RESET,
};
pub use views::{ViewInfo, Views};
pub use widget_menu::registered_widgets;

use std::path::PathBuf;

use egui::Ui;
use ve_basics::BuildInfo;
use ve_basics::actions::Action;
use ve_basics::perf::{Readout, Recorder, Shown};
use ve_basics::trim::{Owned, PartBytes, PartTrim, TrimLevel, TrimReport};
use ve_dash::{Jobs, Message, Messages};
use ve_frame::{Applied, FrameAction, FrameState, Moves, Parcel, Remote, SlotId, ViewportSlot};
use ve_shell::{Body, Load, Save};
use ve_theme::Tone;
use ve_theme::topbar::{Desktop, Logo};
use ve_widget::Widget;
use ve_widget::context::Context;

use crate::host::{EframeLoad, EframeSave};
use crate::state::{Defaults, State};
use crate::tiles::{Behavior, Drawn, Pass};
use crate::views::{NoViews, View, ViewTable};
use crate::widget_menu::Pick;

/// Draws a part of the shell the app fills in (side panel, app settings), with the widgets' shared context.
pub type UiFn = Box<dyn FnMut(&mut Ui, &Context)>;

/// What the shell needs to know about the app: the chrome's options and the widgets'. Build with
/// [`ShellOptions::new`] and the setters.
pub struct ShellOptions {
    /// The chrome's options: name, description, build, logo, actions, persistence, the panels' titles, the
    /// look, the recorder.
    pub shell: ve_shell::ShellOptions,
    /// The layout of a fresh start and of *View → Reset layout*: [`Self::default_widgets`] as tabs, or
    /// [`Self::default_layout`].
    pub default_layout: Box<dyn Fn() -> Layout>,
    /// The app's own views (WID-12), drawn through [`Views`].
    pub views: &'static [ViewInfo],
    /// Which registered widgets the open-widget menus offer, e.g. by [`ve_widget::WidgetInfo::tags`].
    pub widget_filter: fn(&ve_widget::WidgetInfo) -> bool,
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
            views: &[],
            widget_filter: |_| true,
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
        desktop_theme(path: Option<PathBuf>);
        desktop(desktop: Desktop);
        persist(persist: bool);
        layout_version(version: u32);
        slot_panels(left: bool, right: bool);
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

    /// See [`Self::views`].
    pub fn views(mut self, views: &'static [ViewInfo]) -> Self {
        self.views = views;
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

/// The app shell: `ve_shell`'s chrome with tiles of widgets. Implements [`eframe::App`]; apps with more around it
/// call [`Shell::show`] (or [`Shell::ui`]) themselves.
pub struct Shell {
    chrome: ve_shell::Shell,
    cx: Context,
    state: State,
    behavior: Behavior,
    defaults: Defaults,
    remote: Option<Box<dyn Remote>>,
    /// The app's name, for the titles of the other OS windows.
    app_name: String,
    /// Drops the input method's echo from the raw input (PLT-17).
    ime: ve_native::ImeEchoFilter,
    /// A trackpad pinch on Wayland as egui's zoom (PLT-21); feeds nothing off eframe.
    pinch: ve_pinch::Pinch,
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
        app.pinch = ve_pinch::Pinch::start(cc);
        app
    }

    /// [`Self::new`] on a plain egui context, restoring from `load` (if [`ShellOptions::persist`]): a host
    /// that is not eframe, a test with a store of its own. [`Self::save`] writes to the same keys.
    pub fn with_load(
        ctx: &egui::Context,
        load: Option<&dyn Load>,
        cx: Context,
        options: ShellOptions,
    ) -> Self {
        let ShellOptions {
            mut shell,
            default_layout: defaults,
            views,
            widget_filter,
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
        let layout_version = shell.layout_version;
        let app_name = shell.app_name.clone();
        let load = load.filter(|_| shell.persist);
        let state = State::load(load, &defaults, layout_version);
        let chrome = ve_shell::Shell::new(ctx, load, shell);
        let mut app = Self {
            chrome,
            behavior: Behavior::new(cx.clone(), widget_filter, ViewTable(views)),
            cx,
            state,
            defaults,
            remote,
            app_name,
            ime: ve_native::ImeEchoFilter::new(),
            pinch: ve_pinch::Pinch::default(),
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

    /// Open `widget` as a new tab next to the others and make it the active one; calls [`Widget::init`].
    pub fn open_widget(&mut self, mut widget: Box<dyn Widget>) {
        widget.init(&self.cx);
        let id = self.state.widgets.add(widget);
        tiles::open(&mut self.state.tree, id, None);
    }

    /// Open a widget that another machine sent ([`ShellOptions::remote`] on that side): it is rebuilt from
    /// what was saved of it, [`Widget::init`] runs, and it shows up as a new tab with its size switch as it
    /// was. `Err` when this build doesn't know the widget type or can't read it.
    pub fn receive(&mut self, parcel: Parcel) -> Result<(), String> {
        let mut widget: Box<dyn Widget> = serde_json::from_str(&parcel.widget)
            .map_err(|e| format!("{}: unreadable widget, {e}", parcel.title))?;
        widget.init(&self.cx);
        self.state.widgets.add_with(widget, parcel.frame_state());
        Ok(())
    }

    /// Open the app's view `key` ([`ShellOptions::views`]) as a tab next to the others, or bring its tab
    /// forward when it is open.
    pub fn open_view(&mut self, key: &str) {
        self.tiles(&mut NoViews)
            .open_view(key, None, ViewportSlot::MAIN);
    }

    /// Whether the app's view `key` is open: in a tile, floating or in another OS window.
    pub fn is_view_open(&self, key: &str) -> bool {
        self.widgets().any(|w| w.app_view() == Some(key))
    }

    /// Every open widget, in the order they were opened: tiles, floating windows and other OS windows alike.
    /// An app view is one too ([`Widget::app_view`]).
    pub fn widgets(&self) -> impl Iterator<Item = &dyn Widget> {
        self.state.widgets.iter().map(|s| s.widget.as_ref())
    }

    /// Where each open widget sits and what its size switch is set to, in the order of [`Self::widgets`].
    pub fn frames(&self) -> impl Iterator<Item = &FrameState> {
        self.state.widgets.iter().map(|s| &s.frame)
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
        let messages = self.chrome.messages().clone();
        let mut body = Tiles {
            cx: &self.cx,
            state: &mut self.state,
            behavior: &mut self.behavior,
            defaults: &self.defaults,
            views,
            remote: self.remote.as_deref_mut(),
            messages,
            app_name: &self.app_name,
            moves: Moves::default(),
            picked: Vec::new(),
        };
        self.chrome.show_with(ui, slots, &mut body)
    }

    /// The frame's logic: presence, memory pressure and the trims they call for, then every widget's
    /// [`Widget::logic`]; also while the window is hidden and nothing is drawn (CHR-29). [`eframe::App::logic`]
    /// calls it; [`Self::show`] does when the host did not.
    pub fn logic(&mut self, ctx: &egui::Context) {
        let mut body = Tiles {
            cx: &self.cx,
            state: &mut self.state,
            behavior: &mut self.behavior,
            defaults: &self.defaults,
            views: &mut NoViews,
            remote: self.remote.as_deref_mut(),
            messages: self.chrome.messages().clone(),
            app_name: &self.app_name,
            moves: Moves::default(),
            picked: Vec::new(),
        };
        self.chrome.logic_with(ctx, &mut body);
    }

    /// Trims the memory the app can rebuild at `level` (BAS-13): the context's trim registry, every widget's
    /// ([`Widget::trim`]), the app's own (`ve_shell::ShellOptions::trim`), then the heap.
    pub fn trim(&mut self, ctx: &egui::Context, level: TrimLevel) -> &TrimReport {
        let mut body = Tiles {
            cx: &self.cx,
            state: &mut self.state,
            behavior: &mut self.behavior,
            defaults: &self.defaults,
            views: &mut NoViews,
            remote: self.remote.as_deref_mut(),
            messages: self.chrome.messages().clone(),
            app_name: &self.app_name,
            moves: Moves::default(),
            picked: Vec::new(),
        };
        self.chrome.trim_with(ctx, level, &mut body)
    }

    /// Write the chrome's state and, with [`ShellOptions::persist`] on, the layout and widgets to `storage`.
    /// [`eframe::App::save`] does this to eframe's storage.
    pub fn save(&mut self, storage: &mut dyn Save) {
        self.chrome.save(storage);
        if self.chrome.options().persist {
            self.state.save(storage);
        }
    }

    /// The widgets as the chrome's body, outside a frame.
    fn tiles<'a>(&'a mut self, views: &'a mut dyn Views) -> Tiles<'a> {
        Tiles {
            cx: &self.cx,
            state: &mut self.state,
            behavior: &mut self.behavior,
            defaults: &self.defaults,
            views,
            remote: self.remote.as_deref_mut(),
            messages: self.chrome.messages().clone(),
            app_name: &self.app_name,
            moves: Moves::default(),
            picked: Vec::new(),
        }
    }

    fn init_widgets(&mut self) {
        init_widgets(&mut self.state, &self.cx);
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

/// What *Reset storage to defaults* puts back, for its confirm dialog.
const RESETS: &str = "the layout, every widget and its settings, the panels, the bars, the open windows and the theme switch";

/// The widgets as the chrome's body for one frame: their logic, the tiles in the centre, floating widgets, the
/// other OS windows, their menus' picks, the Debug window's tile sections, the widget actions.
struct Tiles<'a> {
    cx: &'a Context,
    state: &'a mut State,
    behavior: &'a mut Behavior,
    defaults: &'a Defaults,
    views: &'a mut dyn Views,
    remote: Option<&'a mut (dyn Remote + 'static)>,
    messages: Messages,
    app_name: &'a str,
    /// Where each widget's menu may move it, this frame.
    moves: Moves,
    /// What the widgets' menus picked this frame.
    picked: Vec<(SlotId, FrameAction)>,
}

impl Body for Tiles<'_> {
    fn logic(&mut self, rec: Option<&Recorder>) {
        let _g = rec.map(|r| r.scope(LOGIC_SCOPE));
        for slot in self.state.widgets.iter_mut() {
            slot.widget.logic(self.cx);
        }
    }

    fn begin(&mut self, rec: Option<&Recorder>) {
        self.behavior.recorder = rec.cloned();
    }

    fn centre(&mut self, ui: &mut Ui, rec: Option<&Recorder>, free: bool) {
        self.moves = self.state.widgets.moves(self.remote.as_deref());
        let State { widgets, tree, .. } = &mut *self.state;
        tiles::sync(tree, widgets, ViewportSlot::MAIN);
        if free {
            if tree.is_empty() {
                empty_hint(ui);
            } else {
                let mut pass = Pass {
                    behavior: &mut *self.behavior,
                    views: &mut *self.views,
                    widgets: &mut *widgets,
                    moves: &self.moves,
                    picked: &mut self.picked,
                    viewport: ViewportSlot::MAIN,
                    bar: tab::BarLook::of(ui),
                    bar_tabs: 0,
                };
                tree.ui(&mut pass, ui);
            }
        }
        let (cx, moves, table) = (self.cx, &self.moves, self.behavior.views);
        let views = &mut *self.views;
        let floating = widgets.show_windows(ui, ViewportSlot::MAIN, |ui, slot| {
            let drawn = Drawn {
                cx,
                rec,
                moves,
                views: &mut *views,
                table,
            };
            tiles::framed(ui, slot, drawn, false)
        });
        self.picked.extend(floating);
    }

    fn end(&mut self, ui: &mut Ui, rec: Option<&Recorder>) {
        // The other OS windows: each has tiles of its own and lives while a widget is in it.
        let State { widgets, extra, .. } = &mut *self.state;
        let open = widgets.viewports();
        extra.retain(|n, _| open.contains(&ViewportSlot(*n)));
        let (cx, moves, behavior, picked) =
            (self.cx, &self.moves, &mut *self.behavior, &mut self.picked);
        let views = &mut *self.views;
        widgets.show_viewports(ui.ctx(), self.app_name, |widgets, ui, viewport| {
            let tree = extra
                .entry(viewport.0)
                .or_insert_with(|| egui_tiles::Tree::empty(format!("ve_app_tiles_{}", viewport.0)));
            tiles::sync(tree, widgets, viewport);
            if !tree.is_empty() {
                let mut pass = Pass {
                    behavior: &mut *behavior,
                    views: &mut *views,
                    widgets: &mut *widgets,
                    moves,
                    picked: &mut *picked,
                    viewport,
                    bar: tab::BarLook::of(ui),
                    bar_tabs: 0,
                };
                tree.ui(&mut pass, ui);
            }
            let table = behavior.views;
            let floating = widgets.show_windows(ui, viewport, |ui, slot| {
                let drawn = Drawn {
                    cx,
                    rec,
                    moves,
                    views: &mut *views,
                    table,
                };
                tiles::framed(ui, slot, drawn, false)
            });
            picked.extend(floating);
        });

        for (id, action) in std::mem::take(&mut self.picked) {
            self.apply(id, action);
        }
        match self.behavior.open_request.take() {
            Some((Pick::Widget(info), parent, viewport)) => {
                self.open_registered(info, parent, viewport);
            }
            Some((Pick::View(view), parent, viewport)) => {
                self.open_view(view.key, parent, viewport);
            }
            None => {}
        }
    }

    fn debug(&mut self, ui: &mut Ui) {
        let State { widgets, tree, .. } = &mut *self.state;
        debug::debug(ui, tree, widgets, self.behavior);
    }

    fn action(&mut self, id: &str) -> bool {
        if id == RESET_LAYOUT {
            self.reset();
            return true;
        }
        if let Some(key) = actions::opened_view(id) {
            self.open_view(key, None, ViewportSlot::MAIN);
            return true;
        }
        match actions::open_widget_actions().iter().find(|w| w.id == id) {
            Some(w) => {
                self.open_registered(w.info, None, ViewportSlot::MAIN);
                true
            }
            None => false,
        }
    }

    fn busy(&self) -> Vec<String> {
        self.state
            .widgets
            .iter()
            .filter(|s| !s.widget.is_closeable())
            .map(|s| {
                self.behavior
                    .views
                    .title(s.widget.as_ref())
                    .text()
                    .to_owned()
            })
            .collect()
    }

    /// Every widget closed and the default ones opened again.
    fn reset(&mut self) {
        let (widgets, tree) = state::default_layout(self.defaults);
        self.state.widgets = widgets;
        self.state.tree = tree;
        self.state.extra.clear();
        init_widgets(self.state, self.cx);
    }

    fn memory(&self, parts: &mut Vec<PartBytes>) {
        for slot in self.state.widgets.iter() {
            let bytes = slot.widget.trim_bytes();
            if bytes > 0 {
                parts.push(PartBytes {
                    name: slot.widget.base_title().to_owned(),
                    bytes,
                });
            }
        }
    }

    fn trim(&mut self, level: TrimLevel, report: &mut TrimReport) {
        for slot in self.state.widgets.iter_mut() {
            let before = slot.widget.trim_bytes();
            let freed = slot.widget.trim(level);
            if before > 0 || freed > 0 {
                report.add(PartTrim {
                    name: slot.widget.base_title().to_owned(),
                    before,
                    freed,
                    after: slot.widget.trim_bytes(),
                });
            }
        }
    }
}

impl Tiles<'_> {
    /// Open a registered widget in `viewport`, in the tabs container `parent` or next to the others.
    fn open_registered(
        &mut self,
        info: &'static ve_widget::WidgetInfo,
        parent: Option<egui_tiles::TileId>,
        viewport: ViewportSlot,
    ) {
        let mut widget = (info.spawn_fn)();
        widget.init(self.cx);
        let mut frame = FrameState::default();
        frame.placement.viewport = viewport;
        let id = self.state.widgets.add_with(widget, frame);
        let tree = match viewport.is_main() {
            true => Some(&mut self.state.tree),
            false => self.state.extra.get_mut(&viewport.0),
        };
        if let Some(tree) = tree {
            tiles::open(tree, id, parent);
        }
    }

    /// Open the app's view `key` in `viewport`, in the tabs container `parent` or next to the others; when it is
    /// open already, bring it forward where it is.
    fn open_view(&mut self, key: &str, parent: Option<egui_tiles::TileId>, viewport: ViewportSlot) {
        let open = self
            .state
            .widgets
            .iter()
            .find(|s| s.widget.app_view() == Some(key))
            .map(|s| (s.id, s.frame.placement));
        let Some((id, placement)) = open else {
            let mut frame = FrameState::default();
            frame.placement.viewport = viewport;
            let id = self.state.widgets.add_with(View::boxed(key), frame);
            if let Some(tree) = self.tree_of(viewport) {
                tiles::open(tree, id, parent);
            }
            return;
        };
        if placement.floating {
            return;
        }
        if let Some(tree) = self.tree_of(placement.viewport) {
            tree.make_active(|_, tile| matches!(tile, egui_tiles::Tile::Pane(p) if *p == id));
        }
    }

    /// The tile tree of an OS window, while it has one.
    fn tree_of(&mut self, viewport: ViewportSlot) -> Option<&mut state::Tree> {
        match viewport.is_main() {
            true => Some(&mut self.state.tree),
            false => self.state.extra.get_mut(&viewport.0),
        }
    }

    /// Carry out what a widget's menu picked.
    fn apply(&mut self, id: SlotId, action: FrameAction) {
        match self.state.widgets.apply(id, action) {
            Applied::Moved | Applied::Gone | Applied::Tidy(_) => {}
            Applied::Close => {
                let closeable = self.state.widgets.get(id).map(|s| s.widget.is_closeable());
                if closeable == Some(true) {
                    self.state.widgets.remove(id);
                }
            }
            Applied::Send(machine) => {
                let Some(remote) = self.remote.as_deref_mut() else {
                    return;
                };
                let sent = self.state.widgets.send(id, &machine, remote, |w| {
                    let json = serde_json::to_string(w).map_err(|e| e.to_string())?;
                    Ok((w.widget_text().text().to_owned(), json))
                });
                self.messages.push(match sent {
                    Ok(()) => Message::new(Tone::Good, format!("Widget sent to {machine}")),
                    Err(e) => {
                        Message::new(Tone::Crit, format!("Widget not sent to {machine}: {e}"))
                    }
                });
            }
        }
    }
}

fn init_widgets(state: &mut State, cx: &Context) {
    for slot in state.widgets.iter_mut() {
        slot.widget.init(cx);
    }
}

fn empty_hint(ui: &mut Ui) {
    ui.centered_and_justified(|ui| {
        ui.weak("No widgets open. View → Open widget adds one.");
    });
}
