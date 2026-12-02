//! The application shell every vhrd egui app is built on: the chrome of app-chrome.md (top bar, a left and a
//! right side panel, bottom bar), a tiled area of [`ve_widget::Widget`]s or the app's own view, the About /
//! Settings / Debug windows and a layout that survives restarts (CHR-11, K10 of the chrome design).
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
//! [`Shell::new`] turns on the VHRD theme (`ve_theme::Look`: following the desktop theme by default, a setting in
//! the Settings window, THM-18) and non-selectable labels
//! (`ve_basics::setup_labels`), restores the saved layout and calls [`Widget::init`] on every widget.
//! Widgets register themselves with `inventory::submit!(WidgetInfo { .. })` and show up in
//! *View → Open widget* (and the ➕ of every tab bar), grouped by [`ve_widget::WidgetInfo::group_path`] (WID-3).
//!
//! - Top bar (`ve_theme::topbar::TopBar`, CHR-8): the app's name and logo ([`ShellOptions::logo`]), the menus,
//!   the app's slot items, the build badge (the app menu of `ve_basics::AppMenu`, BAS-4: name, description,
//!   build, reset storage to defaults), the theme and settings buttons, window controls where the desktop has
//!   none. Every entry is an action of one registry (`ve_basics::actions`, CHR-1; [`Shell::actions_mut`]): the
//!   shell's *File* (Settings, Quit), *View* (Open widget, the panels, theme, reset layout), *Windows* (Debug,
//!   center), *Help* (About, reset UI memory), and the app's own ([`ShellOptions::actions`]).
//! - Side panels (`ve_theme::panel::SidePanel`, CHR-6): a left and a right one, each docking, floating,
//!   collapsing to its rail, hiding behind an edge tab and resizing; their places and widths are saved.
//! - Bottom bar (`ve_dash::BottomBar`, CHR-5): the app's items, the session's messages ([`Shell::messages`]),
//!   background jobs ([`Shell::jobs`]) and the frame-time readout.
//! - Windows (WID-8): Settings (`ve_theme::settings::SettingsPanel`, CHR-10: appearance, density, the bars, the
//!   app's own [`ShellOptions::settings`]), About, Debug (tile tree, tab bar settings, egui inspection).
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
//! - [`prelude`]: what a widget implementation needs in one `use`.
//!
//! Persistence: with [`ShellOptions::persist`] (default on) the tile tree, side panels, splits, the bars'
//! settings and open windows go to eframe storage. A saved layout is dropped (with a log line) when it no
//! longer deserializes — a widget type was renamed or removed — or when [`ShellOptions::layout_version`]
//! changed.

mod actions;
mod chrome;
mod close_dialog;
mod perf;
pub mod prelude;
mod repainter;
mod slots;
mod state;
mod tiles;
mod widget_menu;
mod windows;

pub use actions::{
    ABOUT, CENTER, DEBUG, LEFT_PANEL, PALETTE_NOT_BUILT, QUIT, RESET_LAYOUT, RESET_UI_MEMORY,
    RIGHT_PANEL, SETTINGS, THEME,
};
pub use perf::{CAUSES_PER_FRAME_MAX, LOGIC_SCOPE};
pub use repainter::Repainter;
pub use slots::{ShellOutput, Slots};
pub use widget_menu::registered_widgets;

use egui::{CentralPanel, Ui};
use ve_basics::actions::{Action, Actions};
use ve_basics::perf::{Readout, Recorder, Shown};
use ve_basics::{AppMenu, BuildInfo};
use ve_dash::{Jobs, Message, Messages};
use ve_frame::{Applied, FrameAction, FrameState, Parcel, Remote, SlotId, ViewportSlot};
use ve_theme::Tone;
use ve_theme::topbar::{Desktop, Logo};
use ve_widget::Widget;
use ve_widget::context::Context;

use crate::close_dialog::CloseDialog;
use crate::slots::Centre;
use crate::state::State;
use crate::tiles::{Behavior, Pass};

/// Draws a part of the shell the app fills in (side panel, app settings).
pub type UiFn = Box<dyn FnMut(&mut Ui, &Context)>;

/// What the shell needs to know about the app. Build with [`ShellOptions::new`] and the setters.
pub struct ShellOptions {
    /// Shown in the top bar, the app menu and the quit dialog.
    pub app_name: String,
    /// One or two sentences for the app menu: what the app is for.
    pub description: String,
    /// The app's build info, `ve_basics::build_info!()` in the app crate: the top bar's badge.
    pub build_info: BuildInfo,
    /// The mark in the top bar's logo slot; `Logo::None` starts the name at the bar's edge.
    pub logo: Logo<'static>,
    /// The app's own actions: their menus join the shell's in the top bar, their keys work everywhere, and
    /// [`ShellOutput::fired`] names them when they run.
    pub actions: Vec<Action>,
    /// Save and restore the layout through eframe storage (needs a persistence-enabled eframe app id).
    pub persist: bool,
    /// Bump when the default layout or the meaning of saved widgets changes: saved layouts with another
    /// number are dropped at startup.
    pub layout_version: u32,
    /// The widgets of a fresh layout (first start, *View → Reset layout*), opened as tabs.
    pub default_widgets: fn() -> Vec<Box<dyn Widget>>,
    /// Which registered widgets the open-widget menus offer, e.g. by [`ve_widget::WidgetInfo::tags`].
    pub widget_filter: fn(&ve_widget::WidgetInfo) -> bool,
    /// Contents of the left side panel (`ve_theme::panel::SidePanel`: docks left or right, floats, collapses to
    /// its rail, hides behind an edge tab, resizes); [`Slots::left`] gives it per frame instead.
    pub side_panel: Option<UiFn>,
    /// The left side panel's title, in its header and on its edge tab.
    pub side_panel_title: String,
    /// Contents of the right side panel; [`Slots::right`] gives it per frame instead.
    pub right_panel: Option<UiFn>,
    /// The right side panel's title.
    pub right_panel_title: String,
    /// The app fills the left and the right panel through [`Slots`] (each `true` adds its *View* entry).
    pub slot_panels: [bool; 2],
    /// The app's part of the Settings window, a category of its own.
    pub settings: Option<UiFn>,
    /// The app's transport to other machines: with it the widgets' menus offer *Send to another machine*;
    /// without it the entry is disabled and says why. The receiving side calls [`Shell::receive`].
    pub remote: Option<Box<dyn Remote>>,
    /// The desktop theme's colours file the shell follows while the colour setting says *Desktop theme*
    /// (THM-18): omarchy's by default ([`ve_theme::omarchy_colors_path`]); `None` for none (tests: the brand
    /// colours whatever the machine's theme).
    pub desktop_theme: Option<std::path::PathBuf>,
    /// The desktop for the top bar's window controls; `None` detects it from the environment (tests set it).
    pub desktop: Option<Desktop>,
    /// Where frames are recorded; `None` for a `ve_basics::perf::RingRecorder` with the default settings,
    /// recording (setting S18; turn it off through the recorder).
    pub recorder: Option<Recorder>,
    /// How the shown performance numbers refresh (settings S15, S16): a `Readout::new(settings)`, which refuses
    /// settings out of range with a typed error.
    pub readout: Readout,
    /// The frame time on the bottom bar's right (on by default).
    pub frame_readout: bool,
}

impl ShellOptions {
    /// Options with a name and build info; persistence on, no default widgets, every widget in the menus.
    pub fn new(app_name: impl Into<String>, build_info: BuildInfo) -> Self {
        Self {
            app_name: app_name.into(),
            description: String::new(),
            build_info,
            logo: Logo::None,
            actions: Vec::new(),
            persist: true,
            layout_version: 0,
            default_widgets: Vec::new,
            widget_filter: |_| true,
            side_panel: None,
            side_panel_title: String::new(),
            right_panel: None,
            right_panel_title: String::new(),
            slot_panels: [false; 2],
            settings: None,
            remote: None,
            desktop_theme: ve_theme::omarchy_colors_path(),
            desktop: None,
            recorder: None,
            readout: Readout::default(),
            frame_readout: true,
        }
    }

    /// See [`Self::description`].
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// See [`Self::logo`].
    pub fn logo(mut self, logo: Logo<'static>) -> Self {
        self.logo = logo;
        self
    }

    /// See [`Self::actions`]; adds to those given before.
    pub fn actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// See [`Self::desktop_theme`].
    pub fn desktop_theme(mut self, path: Option<std::path::PathBuf>) -> Self {
        self.desktop_theme = path;
        self
    }

    /// See [`Self::desktop`].
    pub fn desktop(mut self, desktop: Desktop) -> Self {
        self.desktop = Some(desktop);
        self
    }

    /// See [`Self::persist`].
    pub fn persist(mut self, persist: bool) -> Self {
        self.persist = persist;
        self
    }

    /// See [`Self::layout_version`].
    pub fn layout_version(mut self, version: u32) -> Self {
        self.layout_version = version;
        self
    }

    /// See [`Self::default_widgets`].
    pub fn default_widgets(mut self, widgets: fn() -> Vec<Box<dyn Widget>>) -> Self {
        self.default_widgets = widgets;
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
        self.side_panel_title = title.into();
        self.side_panel = Some(Box::new(ui));
        self
    }

    /// See [`Self::right_panel`]: the right panel titled `title` holding what `ui` draws.
    pub fn right_panel(
        mut self,
        title: impl Into<String>,
        ui: impl FnMut(&mut Ui, &Context) + 'static,
    ) -> Self {
        self.right_panel_title = title.into();
        self.right_panel = Some(Box::new(ui));
        self
    }

    /// See [`Self::slot_panels`].
    pub fn slot_panels(mut self, left: bool, right: bool) -> Self {
        self.slot_panels = [left, right];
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

    /// See [`Self::recorder`].
    pub fn recorder(mut self, recorder: Recorder) -> Self {
        self.recorder = Some(recorder);
        self
    }

    /// See [`Self::readout`].
    pub fn readout(mut self, readout: Readout) -> Self {
        self.readout = readout;
        self
    }

    /// See [`Self::frame_readout`].
    pub fn frame_readout(mut self, on: bool) -> Self {
        self.frame_readout = on;
        self
    }

    /// Whether the app has a left and a right panel.
    fn panels(&self) -> [bool; 2] {
        [
            self.side_panel.is_some() || self.slot_panels[0],
            self.right_panel.is_some() || self.slot_panels[1],
        ]
    }
}

/// The app shell. Implements [`eframe::App`]; apps with more around it call [`Shell::show`] (or [`Shell::ui`])
/// themselves.
pub struct Shell {
    cx: Context,
    options: ShellOptions,
    state: State,
    behavior: Behavior,
    close: CloseDialog,
    repainter: Repainter,
    /// The fonts and styles, following the desktop theme while the setting says so.
    look: ve_theme::Look,
    actions: Actions,
    jobs: Jobs,
    messages: Messages,
    perf: perf::Perf,
}

impl Shell {
    /// Set up theme and labels, restore the saved layout (if [`ShellOptions::persist`]) and init every widget.
    pub fn new(cc: &eframe::CreationContext<'_>, cx: Context, mut options: ShellOptions) -> Self {
        let perf = perf::Perf::new(options.recorder.take(), options.readout.clone());
        ve_basics::perf::install(&cc.egui_ctx, perf.recorder.clone());
        let storage = if options.persist { cc.storage } else { None };
        let state = State::load(storage, &options);
        let look = ve_theme::Look::setup_with_path(
            &cc.egui_ctx,
            state.colors,
            options.desktop_theme.clone(),
        );
        ve_basics::setup_labels(&cc.egui_ctx);
        let [left, right] = options.panels();
        let actions = actions::registry(&options.actions, options.widget_filter, left, right);
        actions.attach(&cc.egui_ctx);
        let mut shell = Self {
            behavior: Behavior::new(cx.clone(), options.widget_filter),
            cx,
            options,
            state,
            close: CloseDialog::default(),
            repainter: Repainter::new(cc.egui_ctx.clone()),
            look,
            actions,
            jobs: Jobs::default(),
            messages: Messages::default(),
            perf,
        };
        shell.init_widgets();
        shell
    }

    /// A handle background tasks use to request a repaint.
    pub fn repainter(&self) -> Repainter {
        self.repainter.clone()
    }

    /// The recorder every frame goes into; also in the egui context (`ve_basics::perf::recorder`).
    pub fn recorder(&self) -> &Recorder {
        &self.perf.recorder
    }

    /// The performance numbers to show, held at the readout's rate ([`ShellOptions::readout`]).
    pub fn readout(&self) -> &Shown {
        self.perf.readout.shown()
    }

    /// The action registry of the menus and keys: the shell's and the app's actions. Set an app action's
    /// enabled state with its reason (`set_enabled`) and its check (`set_checked`) here, each frame or when
    /// they change; `on` runs a handler as it fires.
    pub fn actions_mut(&mut self) -> &mut Actions {
        &mut self.actions
    }

    /// The session's messages on the bottom bar; any thread may push to a clone.
    pub fn messages(&self) -> &Messages {
        &self.messages
    }

    /// The background jobs on the bottom bar; any thread may start one on a clone.
    pub fn jobs(&self) -> &Jobs {
        &self.jobs
    }

    /// Hand eframe's frame info to the recorder: the whole previous frame's CPU time and the monitor's refresh.
    /// [`eframe::App::ui`] does this; an app that calls [`Self::show`] itself calls this first.
    pub fn host_frame(&mut self, frame: &eframe::Frame) {
        self.perf.host(frame);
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

    /// Every open widget, in the order they were opened: tiles, floating windows and other OS windows alike.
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
        self.perf.begin(ui.ctx());
        // A frame that is not recorded (the shell's own idle wake-up) opens no scopes either.
        let rec = self.perf.recording().then(|| self.perf.recorder.clone());
        self.behavior.recorder.clone_from(&rec);
        {
            let _g = rec.as_ref().map(|r| r.scope(perf::LOGIC_SCOPE));
            for slot in self.state.widgets.iter_mut() {
                slot.widget.logic(&self.cx);
            }
        }
        chrome::apply_look(ui.ctx(), &self.state);
        let Slots {
            document,
            top_left,
            top_right,
            bottom_left,
            bottom_right,
            bottom_contents,
            left,
            right,
            centre,
        } = slots;

        self.sync_actions(ui.ctx());
        for refused in self.actions.handle_input(ui.ctx()) {
            self.messages
                .push(Message::new(Tone::Neutral, refused.to_string()));
        }
        let top = chrome::top_bar(self, ui, document, top_left, top_right);
        let bottom = chrome::bottom_bar(self, ui, bottom_left, bottom_right, bottom_contents);
        let (left, right) = chrome::panels(self, ui, left, right);

        windows::show(ui.ctx(), self);

        let moves = self.state.widgets.moves(self.options.remote.as_deref());
        let mut picked = Vec::new();
        let State {
            widgets,
            tree,
            extra,
            splits,
            ..
        } = &mut self.state;
        let (behavior, cx) = (&mut self.behavior, &self.cx);
        tiles::sync(tree, widgets, ViewportSlot::MAIN);
        CentralPanel::default().show(ui, |ui| {
            match centre {
                Some(Centre::One(add)) => add(ui),
                Some(Centre::Split {
                    key,
                    split,
                    first,
                    second,
                }) => {
                    let state = splits.entry(key.to_owned()).or_default();
                    split.show(ui, state, first, second);
                }
                None if tree.is_empty() => empty_hint(ui),
                None => {
                    let mut pass = Pass {
                        behavior: &mut *behavior,
                        widgets: &mut *widgets,
                        moves: &moves,
                        picked: &mut picked,
                        viewport: ViewportSlot::MAIN,
                    };
                    tree.ui(&mut pass, ui);
                }
            }
            let floating = widgets.show_windows(ui, ViewportSlot::MAIN, |ui, slot| {
                tiles::framed(ui, slot, cx, rec.as_ref(), &moves, false)
            });
            picked.extend(floating);
        });

        // The other OS windows: each has tiles of its own and lives while a widget is in it.
        let open = widgets.viewports();
        extra.retain(|n, _| open.contains(&ViewportSlot(*n)));
        widgets.show_viewports(ui.ctx(), &self.options.app_name, |widgets, ui, viewport| {
            let tree = extra
                .entry(viewport.0)
                .or_insert_with(|| egui_tiles::Tree::empty(format!("ve_app_tiles_{}", viewport.0)));
            tiles::sync(tree, widgets, viewport);
            if !tree.is_empty() {
                let mut pass = Pass {
                    behavior: &mut *behavior,
                    widgets: &mut *widgets,
                    moves: &moves,
                    picked: &mut picked,
                    viewport,
                };
                tree.ui(&mut pass, ui);
            }
            let floating = widgets.show_windows(ui, viewport, |ui, slot| {
                tiles::framed(ui, slot, cx, rec.as_ref(), &moves, false)
            });
            picked.extend(floating);
        });

        for (id, action) in picked {
            self.apply(id, action);
        }
        if let Some((info, parent, viewport)) = self.behavior.open_request.take() {
            self.open_registered(info, parent, viewport);
        }

        let fired = self.run_fired(ui.ctx());
        let busy = busy_widgets(&self.state);
        self.close.ui(ui.ctx(), &self.options.app_name, busy);
        self.perf.end(ui.ctx());
        ShellOutput {
            fired,
            top,
            bottom,
            left,
            right,
        }
    }

    /// Open a registered widget in `viewport`, in the tabs container `parent` or next to the others.
    fn open_registered(
        &mut self,
        info: &'static ve_widget::WidgetInfo,
        parent: Option<egui_tiles::TileId>,
        viewport: ViewportSlot,
    ) {
        let mut widget = (info.spawn_fn)();
        widget.init(&self.cx);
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

    /// The toggles' checks follow what they switch: the windows, the theme, the panels.
    fn sync_actions(&mut self, ctx: &egui::Context) {
        use ve_theme::panel::Shown as PanelShown;
        let w = &self.state.windows;
        let a = &mut self.actions;
        a.set_checked(SETTINGS, w.settings);
        a.set_checked(DEBUG, w.debug);
        a.set_checked(ABOUT, w.about);
        a.set_checked(THEME, ctx.theme() == egui::Theme::Dark);
        let [left, right] = self.options.panels();
        if left {
            a.set_checked(
                LEFT_PANEL,
                self.state.side_panel.shown != PanelShown::Hidden,
            );
        }
        if right {
            a.set_checked(
                RIGHT_PANEL,
                self.state.right_panel.shown != PanelShown::Hidden,
            );
        }
    }

    /// Run the shell's own actions that fired this frame; the app's are returned in order.
    fn run_fired(&mut self, ctx: &egui::Context) -> Vec<ve_basics::actions::Fired> {
        let mut app = Vec::new();
        for fired in self.actions.take_fired() {
            match fired.id {
                SETTINGS => self.state.windows.settings ^= true,
                ABOUT => self.state.windows.about ^= true,
                DEBUG => self.state.windows.debug ^= true,
                QUIT => self.close.request(ctx, busy_widgets(&self.state)),
                THEME => ctx.set_theme(match ctx.theme() {
                    egui::Theme::Dark => egui::Theme::Light,
                    egui::Theme::Light => egui::Theme::Dark,
                }),
                LEFT_PANEL => toggle_panel(&mut self.state.side_panel),
                RIGHT_PANEL => toggle_panel(&mut self.state.right_panel),
                RESET_LAYOUT => self.reset_layout(),
                CENTER => {
                    if let Some(cmd) = egui::ViewportCommand::center_on_screen(ctx) {
                        ctx.send_viewport_cmd(cmd);
                    }
                }
                RESET_UI_MEMORY => ve_basics::reset_egui_memory(ctx),
                id => match actions::open_widget_actions().iter().find(|w| w.id == id) {
                    Some(w) => self.open_registered(w.info, None, ViewportSlot::MAIN),
                    None => app.push(fired),
                },
            }
        }
        app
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
                let Some(remote) = self.options.remote.as_deref_mut() else {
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

    fn init_widgets(&mut self) {
        for slot in self.state.widgets.iter_mut() {
            slot.widget.init(&self.cx);
        }
    }

    fn reset_layout(&mut self) {
        let (widgets, tree) = state::default_layout(&self.options);
        self.state.widgets = widgets;
        self.state.tree = tree;
        self.state.extra.clear();
        self.init_widgets();
    }

    /// The app menu (BAS-4) of this app: its name, description and build, the storage reset.
    fn app_menu(&self) -> AppMenu<'_> {
        AppMenu::new(&self.options.build_info)
            .title(&self.options.app_name)
            .description(&self.options.description)
            .resets(RESETS)
    }

    /// The confirmed *Reset storage to defaults*: the default layout and widgets, the windows closed, the
    /// panels, splits and bars as they start, the theme following the system, egui's memory forgotten; the next
    /// save writes these over the stored state.
    fn reset_storage(&mut self, ctx: &egui::Context) {
        self.reset_layout();
        let fresh = State::new(&self.options);
        self.state.side_panel = fresh.side_panel;
        self.state.right_panel = fresh.right_panel;
        self.state.splits = fresh.splits;
        self.state.top_bar = fresh.top_bar;
        self.state.bottom_bar = fresh.bottom_bar;
        self.state.windows = Default::default();
        ve_basics::reset_egui_memory(ctx);
        ctx.set_theme(egui::ThemePreference::System);
    }
}

/// What *Reset storage to defaults* puts back, for its confirm dialog.
const RESETS: &str = "the layout, every widget and its settings, the panels, the bars, the open windows and the theme switch";

/// Show a panel (open, or on its rail as it was) or hide it behind its edge tab.
fn toggle_panel(panel: &mut ve_theme::panel::SidePanelState) {
    if panel.shown == ve_theme::panel::Shown::Hidden {
        panel.unhide();
    } else {
        panel.hide();
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.host_frame(frame);
        Shell::ui(self, ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.options.persist {
            self.state.save(storage);
        }
    }

    fn persist_egui_memory(&self) -> bool {
        self.options.persist
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

/// Titles of the open widgets that say they must not be closed now.
fn busy_widgets(state: &State) -> Vec<String> {
    state
        .widgets
        .iter()
        .filter(|s| !s.widget.is_closeable())
        .map(|s| s.widget.widget_text().text().to_owned())
        .collect()
}

fn empty_hint(ui: &mut Ui) {
    ui.centered_and_justified(|ui| {
        ui.weak("No widgets open. View → Open widget adds one.");
    });
}
