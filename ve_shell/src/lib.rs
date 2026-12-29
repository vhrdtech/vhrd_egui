//! The application shell's chrome on a plain [`egui::Context`]: the top bar, a left and a right side panel, the
//! bottom bar, the centre the app fills, the Settings / About / Debug windows and a state that survives restarts
//! (CHR-11, CHR-14, K10 of the chrome design). It needs no eframe and no winit: the host is whatever runs egui
//! (an eframe app, a headless test harness, a CPU rasteriser), and the state goes through [`Load`] and [`Save`].
//! `ve_app` builds its shell of widget tiles on it and has the eframe adapters.
//!
//! ```ignore
//! let mut shell = ve_shell::Shell::new(ctx, storage, ve_shell::ShellOptions::new("Review", build_info)
//!     .actions(my_actions())
//!     .slot_panels(true, true));
//! // each frame, from the root `Ui`:
//! let out = shell.show(ui, Slots::new()
//!     .left("Broadcasts", |ui| broadcasts(ui))
//!     .centre_split("review", Split::vertical("review"), |ui| frames(ui), |ui| timeline(ui)));
//! for fired in &out.fired { run(fired.id); }
//! // when the host saves:
//! shell.save(storage_mut);
//! ```
//!
//! [`Shell::new`] turns on the VHRD theme (`ve_theme::Look`: the brand colours with the red accent by default, or the desktop
//! theme's, a setting in the Settings window, THM-18) and non-selectable labels (`ve_basics::setup_labels`) and restores the saved
//! state.
//!
//! - Top bar (`ve_theme::topbar::TopBar`, CHR-8): the app's name and logo ([`ShellOptions::logo`]), the menus,
//!   the app's slot items, the open documents as tabs ([`Slots::documents`], CHR-38), the build badge (the app menu of `ve_basics::AppMenu`, BAS-4: name, description,
//!   build, reset storage to defaults), the theme and settings buttons, window controls where the desktop has
//!   none. Every entry is an action of one registry (`ve_basics::actions`, CHR-1; [`Shell::actions_mut`]): the
//!   shell's *File* (Settings, Quit), *View* (the panels, theme, scale), *Windows* (Debug, center), *Help* (About,
//!   reset UI memory), and the app's own ([`ShellOptions::actions`]).
//! - Side panels (`ve_theme::panel::SidePanel`, CHR-6): a left and a right one, each docking, floating,
//!   collapsing to its rail, hiding (its toggle at the top bar's end brings it back) and resizing; their places
//!   and widths are saved.
//! - Bottom bar (`ve_dash::BottomBar`, CHR-5): the app's items, the session's messages ([`Shell::messages`]),
//!   background jobs ([`Shell::jobs`]) and the frame-time readout.
//! - The centre: what the app gives in [`Slots`] (one view, or two with a [`ve_theme::split::Split`] whose
//!   ratio is saved), else what the [`Body`] draws.
//! - Left panel tabs ([`Slots::left_tabs`], CHR-16): a rail of icons beside the picked tab, the rail alone while
//!   collapsed; the picked tab is saved by its id. Given with [`Slots::nav`], the places stand on the same rail
//!   above a divider (CHR-36): a click on one picks it for the centre and leaves the panel as it is.
//! - Command palette (`ve_theme::command_palette`, CHR-22): Ctrl K or a click on the top bar's field opens it
//!   in place of the field over every action; [`Slots::palette_group`] adds the app's own lists, and the entry
//!   picked comes back as [`ShellOutput::palette_picked`].
//! - Windows: Settings (`ve_theme::settings::SettingsPanel`, CHR-10: appearance, density, the bars, the app's
//!   own [`ShellOptions::settings`]), About, Debug (the body's sections, Memory: each part's bytes and
//!   the trim buttons, BAS-13; egui inspection).
//! - Scale and scrolling (CHR-24, CHR-25): *View → Scale* steps egui's zoom factor (Ctrl+Plus, Ctrl+Minus,
//!   Ctrl+0; egui's own zoom keys are off), and a plugin multiplies the trackpad's and the wheel's scroll
//!   ([`ViewSettings`], saved, also in the Settings window).
//! - Quit: closes the window through `egui::ViewportCommand::Close`; while [`Body::busy`] names something, it
//!   asks first.
//! - [`Repainter`]: a cheap handle background tasks use to wake the UI.
//! - Frame recording (WID-11): every frame goes into a `ve_basics::perf` recorder ([`ShellOptions::recorder`],
//!   on by default), one frame across egui's passes, with egui's repaint causes and what the host tells
//!   [`Shell::host_frame`] (its CPU time of the whole frame, the monitor's refresh rate). [`Shell::readout`]
//!   holds the numbers to show (the bottom bar's frame readout); once frames stop, the shell wakes once to show
//!   the readout as idle, and that frame is not recorded.
//!
//! Persistence: with [`ShellOptions::persist`] (default on) the side panels, splits, the bars' settings and open
//! windows are saved under one key. Each part is read by itself ([`saved`], CHR-72): a field that does not read is reset
//! alone, its old value is kept under a second key, and one message on the bottom bar names what was reset. What a
//! newer build saved is carried along and saved again.

mod actions;
mod appearance;
mod calls;
mod chrome;
mod close_dialog;
mod memory;
mod perf;
mod process;
mod rehearse;
pub mod resume;
pub mod saved;
mod scope;
mod shortcuts;
mod slots;
mod state;
mod storage;
mod view;
mod window_frames;
mod windows;

ve_i18n::locales!();

pub use actions::{
    ABOUT, CENTER, DEBUG, LEFT_PANEL, QUIT, RESET_UI_MEMORY, RIGHT_PANEL, SETTINGS, THEME,
};
pub use perf::{CAUSES_PER_FRAME_MAX, LOGIC_SCOPE};
pub use process::{
    MAJOR_FAULTS, MINOR_FAULTS, ProcessSettings, RSS_GAUGE, STALL_SCOPES_MAX, STALLS_KEPT_MAX,
    SWAP_GAUGE, Stall,
};
pub use rehearse::RehearsalOutcome;
pub use resume::{ResumeGuard, ResumeSettings};
pub use scope::{scoped_id, scoped_key};
pub use shortcuts::{Shortcuts, WindowShortcuts};
pub use slots::{PalettePick, ShellOutput, Slots, Tab};
pub use storage::{Load, MemoryStorage, Save};
pub use ve_basics::Repainter;
pub use ve_os::{RehearsalSettings, SwitchBack};
/// An entry of an app's list in the command palette ([`Slots::palette_group`]).
pub use ve_theme::command_palette::Item as PaletteItem;
pub use ve_theme::topbar::{DocMenuEntry, DocMenuPick, DocTab, DocTabs, DocTabsOutput};
pub use view::{
    SCALE_DEFAULT, SCALE_STEPS, SCROLL_SPEED_MAX, SCROLL_SPEED_MIN, ScrollSpeed,
    TRACKPAD_SPEED_DEFAULT, ViewSettings, WHEEL_SPEED_DEFAULT, ZOOM_IN, ZOOM_OUT, ZOOM_RESET,
    scale_label,
};
pub use window_frames::{WindowFrames, WindowRecorder};

use std::time::Duration;

use egui::{CentralPanel, Frame, Ui};
use ve_basics::actions::{Action, Actions, FIRED_MAX, Fired, Source};
use ve_basics::perf::{Readout, Recorder, Shown};
use ve_basics::trim::{self, Owned, PartBytes, TrimLevel, TrimReport};
use ve_basics::{AppMenu, BuildInfo, RepaintOwner};
use ve_dash::{Jobs, Message, Messages};
use ve_theme::Tone;
use ve_theme::command_palette::{Anchor, CommandPalette, Group, PaletteState, Picked};
use ve_theme::topbar::{Desktop, Logo, PALETTE_ACTION};

use crate::close_dialog::CloseDialog;
use crate::saved::Kept;
use crate::slots::{Centre, NavFill};
use crate::state::State;

/// The saved state came from a file cut short ([`ve_native::MENDED_KEY`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// Not told yet.
    New,
    Told,
}

/// Draws a part of the shell the app fills in for the whole run (a side panel, the app's settings).
pub type UiFn = Box<dyn FnMut(&mut Ui)>;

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
    /// What keeps this shell's egui ids and saved state apart from another shell's in the same context
    /// (CHR-39): a second shell drawn in an OS window of its own. `None` for the app's one shell.
    pub scope: Option<String>,
    /// Save and restore the state ([`Shell::new`], [`Shell::save`]).
    pub persist: bool,
    /// The version of the app's layout, for a body that keeps one (`ve_app`'s widgets and tiles). The chrome's own
    /// state does not depend on it.
    pub layout_version: u32,
    /// What *Reset storage to defaults* puts back, in its confirm dialog.
    pub resets: String,
    /// Contents of the left side panel; [`Slots::left`] gives it per frame instead.
    pub side_panel: Option<UiFn>,
    /// The left side panel's title, in its header and its menus.
    pub side_panel_title: String,
    /// The id of the tool ([`Slots::tools`]) a fresh layout opens; a saved layout keeps its own.
    pub first_tool: Option<String>,
    /// How much of the left and the right side panel a fresh layout shows (CHR-62); a saved layout keeps its own.
    /// Both open by default.
    pub panels_shown: [ve_theme::panel::Shown; 2],
    /// Contents of the right side panel; [`Slots::right`] gives it per frame instead.
    pub right_panel: Option<UiFn>,
    /// The right side panel's title.
    pub right_panel_title: String,
    /// The app fills the left and the right panel through [`Slots`] (each `true` adds its *View* entry).
    pub slot_panels: [bool; 2],
    /// The app's part of the Settings window, a category of its own drawn freely; [`Slots::settings`] declares
    /// rows on the window's panel per frame instead, with the app's state at hand.
    pub settings: Option<UiFn>,
    /// The desktop theme's colours file the shell follows while the colour setting says *Desktop theme*
    /// (THM-18): omarchy's by default ([`ve_theme::omarchy_colors_path`]); `None` for none (tests: the brand
    /// colours whatever the machine's theme).
    pub desktop_theme: Option<std::path::PathBuf>,
    /// The colours the app pins (CHR-15): for an app whose content draws in a palette of its own, so the
    /// chrome matches it. The shell takes them whatever the saved setting, and the Settings window shows the
    /// *Colours* row off with the reason. `None` (the default): the setting chooses.
    pub fixed_colors: Option<ve_theme::ColorSource>,
    /// The desktop for the top bar's window controls; `None` detects it from the environment (tests set it).
    pub desktop: Option<Desktop>,
    /// The display server, for what the window can do (*Windows › Center on screen* is off on Wayland);
    /// `None` detects it from the environment (tests set it).
    pub session: Option<ve_native::Session>,
    /// Where frames are recorded; `None` for a `ve_basics::perf::RingRecorder` with the default settings,
    /// recording (setting S18; turn it off through the recorder).
    pub recorder: Option<Recorder>,
    /// How the shown performance numbers refresh (settings S15, S16): a `Readout::new(settings)`, which refuses
    /// settings out of range with a typed error.
    pub readout: Readout,
    /// The frame time on the bottom bar's right (on by default).
    pub frame_readout: bool,
    /// The app's own memory it can rebuild (BAS-13): listed under [`Self::app_name`] in the Debug window's
    /// Memory section and trimmed with the rest ([`Shell::trim`]).
    pub trim: Option<Box<dyn Owned>>,
    /// What the shell watches of the process beside the frames: UI-thread faults, memory, stalls (CHR-28), slow
    /// frames.
    pub process: ProcessSettings,
    /// The runtime the app's calls run on (BAS-17): the Debug window lists its calls in flight, and a slow frame's
    /// log line names the calls started in it.
    pub calls: Option<im_promise::Runtime>,
    /// How the swap rehearsal runs (OS-3): how much it reclaims, how long it waits and holds, the frames it
    /// records and how long it waits for them.
    pub rehearsal: RehearsalSettings,
    /// When the shell trims on its own and draws only its chrome: hidden, memory pressure (CHR-29); how the app
    /// comes back: the frame budget, the longest warming, the prefetch (CHR-32). The Settings window's *Coming
    /// back* category changes the last three over these.
    pub resume: ResumeSettings,
    /// A guard the app made, in place of the one [`Self::resume`] makes; tests give one with a fake probe and
    /// prefetch. The shell reads its frame time on the recorder's clock.
    pub resume_guard: Option<ResumeGuard>,
    /// A pressure watcher made by the app, in place of the one [`ResumeSettings::pressure`] starts; tests give
    /// `ve_os::psi::Watcher::fake`.
    pub pressure_watcher: Option<ve_os::psi::Watcher>,
    /// Which of eframe's and egui's spans the recorder takes as scopes (BAS-14); the shell installs the layer.
    #[cfg(feature = "phase-timing")]
    pub phases: ve_basics::perf::phase::PhaseSettings,
}

impl ShellOptions {
    /// Options with a name and build info; persistence on, no panels, no actions of the app.
    pub fn new(app_name: impl Into<String>, build_info: BuildInfo) -> Self {
        Self {
            app_name: app_name.into(),
            description: String::new(),
            build_info,
            logo: Logo::None,
            actions: Vec::new(),
            scope: None,
            persist: true,
            layout_version: 0,
            resets: RESETS.to_owned(),
            side_panel: None,
            side_panel_title: String::new(),
            first_tool: None,
            panels_shown: [ve_theme::panel::Shown::Open; 2],
            right_panel: None,
            right_panel_title: String::new(),
            slot_panels: [false; 2],
            settings: None,
            desktop_theme: ve_theme::omarchy_colors_path(),
            fixed_colors: None,
            desktop: None,
            session: None,
            recorder: None,
            readout: Readout::default(),
            frame_readout: true,
            trim: None,
            process: ProcessSettings::default(),
            calls: None,
            rehearsal: RehearsalSettings::default(),
            resume: ResumeSettings::default(),
            resume_guard: None,
            pressure_watcher: None,
            #[cfg(feature = "phase-timing")]
            phases: ve_basics::perf::phase::PhaseSettings::default(),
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

    /// See [`Self::scope`]: `key` keeps this shell apart from the others, such as a project's id for the
    /// project's own window.
    pub fn scope(mut self, key: impl Into<String>) -> Self {
        self.scope = Some(key.into());
        self
    }

    /// See [`Self::session`].
    pub fn session(mut self, session: ve_native::Session) -> Self {
        self.session = Some(session);
        self
    }

    /// See [`Self::desktop_theme`].
    pub fn desktop_theme(mut self, path: Option<std::path::PathBuf>) -> Self {
        self.desktop_theme = path;
        self
    }

    /// See [`Self::fixed_colors`].
    pub fn fixed_colors(mut self, source: ve_theme::ColorSource) -> Self {
        self.fixed_colors = Some(source);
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

    /// See [`Self::first_tool`].
    pub fn first_tool(mut self, id: impl Into<String>) -> Self {
        self.first_tool = Some(id.into());
        self
    }

    /// See [`Self::panels_shown`]: such as `(Shown::Rail, Shown::Hidden)` for the left panel as its rail and the
    /// right one hidden.
    pub fn panels_shown(
        mut self,
        left: ve_theme::panel::Shown,
        right: ve_theme::panel::Shown,
    ) -> Self {
        self.panels_shown = [left, right];
        self
    }

    /// See [`Self::resets`].
    pub fn resets(mut self, resets: impl Into<String>) -> Self {
        self.resets = resets.into();
        self
    }

    /// See [`Self::side_panel`]: the left panel titled `title` holding what `ui` draws.
    pub fn side_panel(
        mut self,
        title: impl Into<String>,
        ui: impl FnMut(&mut Ui) + 'static,
    ) -> Self {
        self.side_panel_title = title.into();
        self.side_panel = Some(Box::new(ui));
        self
    }

    /// See [`Self::right_panel`]: the right panel titled `title` holding what `ui` draws.
    pub fn right_panel(
        mut self,
        title: impl Into<String>,
        ui: impl FnMut(&mut Ui) + 'static,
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
    pub fn settings(mut self, ui: impl FnMut(&mut Ui) + 'static) -> Self {
        self.settings = Some(Box::new(ui));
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

    /// See [`Self::trim`].
    pub fn trim(mut self, part: impl Owned + 'static) -> Self {
        self.trim = Some(Box::new(part));
        self
    }

    /// See [`Self::process`].
    pub fn process(mut self, settings: ProcessSettings) -> Self {
        self.process = settings;
        self
    }

    /// See [`Self::calls`].
    pub fn calls(mut self, runtime: im_promise::Runtime) -> Self {
        self.calls = Some(runtime);
        self
    }

    /// See [`Self::rehearsal`].
    pub fn rehearsal(mut self, settings: RehearsalSettings) -> Self {
        self.rehearsal = settings;
        self
    }

    /// See [`Self::resume`].
    pub fn resume(mut self, settings: ResumeSettings) -> Self {
        self.resume = settings;
        self
    }

    /// See [`Self::resume_guard`].
    pub fn resume_guard(mut self, guard: ResumeGuard) -> Self {
        self.resume_guard = Some(guard);
        self
    }

    /// See [`Self::pressure_watcher`].
    pub fn pressure_watcher(mut self, pressure: ve_os::psi::Watcher) -> Self {
        self.pressure_watcher = Some(pressure);
        self
    }

    /// See [`Self::phases`].
    #[cfg(feature = "phase-timing")]
    pub fn phases(mut self, settings: ve_basics::perf::phase::PhaseSettings) -> Self {
        self.phases = settings;
        self
    }

    /// Whether the app has a left and a right panel.
    pub(crate) fn panels(&self) -> [bool; 2] {
        [
            self.side_panel.is_some() || self.slot_panels[0],
            self.right_panel.is_some() || self.slot_panels[1],
        ]
    }
}

/// What fills the shell besides the app's [`Slots`], called at fixed points of [`Shell::show_with`]: `ve_app`'s
/// tiles of widgets. Every method has a default that does nothing; an app on slots alone needs no body.
/// `rec` is the recorder while the frame is recorded.
pub trait Body {
    /// Every frame's logic, also while the app is hidden and nothing is drawn ([`Shell::logic_with`]); inside the
    /// frame's recording when it is drawn.
    fn logic(&mut self, _rec: Option<&Recorder>) {}

    /// The start of a drawn frame, inside its recording, before the chrome.
    fn begin(&mut self, _rec: Option<&Recorder>) {}

    /// The place of the navigation list shown this frame, its id and title; `None` without [`Slots::nav`]. Called
    /// once the left panel is drawn, before [`Self::centre`] and the fired actions: a body that keeps a part per
    /// place (`ve_app`'s tiles per page) switches to it. Not called in a frame drawn while the app is hidden.
    fn place(&mut self, _place: Option<(&str, &str)>) {}

    /// In the central panel, after the app's centre when [`Slots`] gave one; `free` says it gave none and the
    /// centre is the body's to fill.
    fn centre(&mut self, _ui: &mut Ui, _rec: Option<&Recorder>, _free: bool) {}

    /// After the central panel, before the fired actions run.
    fn end(&mut self, _ui: &mut Ui, _rec: Option<&Recorder>) {}

    /// Sections of the Debug window, above egui's own.
    fn debug(&mut self, _ui: &mut Ui) {}

    /// Run a fired action that is not the shell's; `false` hands it on to the app in [`ShellOutput::fired`]. `_ctx`
    /// draws the shell.
    fn action(&mut self, _ctx: &egui::Context, _id: &str) -> bool {
        false
    }

    /// What must not be closed now, by name: quitting asks first and lists them.
    fn busy(&self) -> Vec<String> {
        Vec::new()
    }

    /// *Reset storage to defaults* was confirmed: back to the state of a first start.
    fn reset(&mut self) {}

    /// Its parts' bytes a trim could drop, for the Debug window's Memory section (BAS-13).
    fn memory(&self, _parts: &mut Vec<PartBytes>) {}

    /// Drops what `level` allows, adding a part to `report` per piece trimmed ([`Shell::trim_with`]).
    fn trim(&mut self, _level: TrimLevel, _report: &mut TrimReport) {}

    /// Adds to `report`, the last trim's, what answered it since: the parts of windows that trim by themselves. Called
    /// each frame before [`Self::logic`], so nothing waits for them.
    fn trimmed_late(&mut self, _report: &mut TrimReport) {}
}

/// What a scoped shell found in the context as it began a frame ([`Shell::enter`]).
struct Entered {
    recorder: Option<Recorder>,
    gate: Option<resume::Gate>,
}

/// The body of an app on slots alone.
struct NoBody;

impl Body for NoBody {}

/// The shell. Draw it each frame with [`Shell::show`] (or [`Shell::ui`]) from the root `Ui`.
pub struct Shell {
    options: ShellOptions,
    state: State,
    close: CloseDialog,
    /// The fonts and styles, following the desktop theme while the setting says so.
    look: ve_theme::Look,
    actions: Actions,
    jobs: Jobs,
    messages: Messages,
    perf: perf::Perf,
    /// The swap rehearsal running, and the last one's outcome (OS-3).
    rehearsal: rehearse::Rehearsing,
    /// The command palette: open or closed, its query and selection.
    palette: PaletteState,
    /// Where the palette opens, as of the last drawn frame.
    palette_at: Option<Anchor>,
    /// The keys of the app's other OS windows (WID-24).
    shortcuts: Shortcuts,
    /// The frames of the app's other OS windows (PLT-21).
    frames: WindowFrames,
    /// The app's actions fired outside [`Self::show_with`], for [`Self::take_fired`] or the next frame's output.
    fired_apart: Vec<Fired>,
    /// The Debug window's Memory section: a trim asked for, the last report.
    memory: memory::Memory,
    /// Presence and pressure, and the trims they call for (CHR-29).
    resume: resume::Resume,
    /// [`Self::logic_with`] ran for this frame: `Some(began)`, `began` when it also began the frame's recording.
    logic_ran: Option<bool>,
    /// The appearance as this shell last shared it with the others in the context.
    shared: appearance::Shared,
    /// What of the saved state did not read (CHR-72).
    kept: Kept,
    /// The file with the saved state was cut short.
    cut: Option<Cut>,
    /// Owns the context for every [`Repainter`] of the app. Last, so it goes after the threads above were ended.
    repaint: RepaintOwner,
}

impl Shell {
    /// Set up theme and labels on `ctx` and restore the saved state from `storage` (if
    /// [`ShellOptions::persist`]).
    pub fn new(ctx: &egui::Context, storage: Option<&dyn Load>, mut options: ShellOptions) -> Self {
        let mut perf = perf::Perf::new(
            options.recorder.take(),
            options.readout.clone(),
            options.process.clone(),
        );
        perf.process.calls.clone_from(&options.calls);
        // A scoped shell beside another leaves the context's recorder to the first; it puts its own in only
        // while it draws.
        let first = options.scope.is_none() || ve_basics::perf::recorder(ctx).is_none();
        if first {
            ve_basics::perf::install(ctx, perf.recorder.clone());
        }
        #[cfg(feature = "phase-timing")]
        if first
            && let Err(e) =
                ve_basics::perf::phase::install(perf.recorder.clone(), options.phases.clone())
        {
            log::warn!("ve_shell: phase timing off, the process has a tracing subscriber: {e}");
        }
        let storage = if options.persist { storage } else { None };
        let (mut state, unread) = State::load(storage, &options);
        let mut kept = Kept::load(storage, options.scope.as_deref());
        kept.add(&state::saved_key(options.scope.as_deref()), unread);
        // a scoped shell beside the app's one leaves the news to that
        let is_cut = options.scope.is_none()
            && storage
                .and_then(|s| s.get_string(ve_native::MENDED_KEY))
                .is_some_and(|mended| !mended.is_empty());
        let shared = appearance::Shared::join(ctx, &mut state);
        let colors = options.fixed_colors.unwrap_or(state.colors);
        let look = ve_theme::Look::setup_with_path(ctx, colors, options.desktop_theme.clone());
        ve_basics::setup_labels(ctx);
        view::apply_scale(ctx, state.view.scale);
        view::set_scroll_speed(ctx, state.view.scroll);
        let [left, right] = options.panels();
        let actions = actions::registry(&options.actions, left, right);
        actions.attach(ctx);
        let guard = options
            .resume_guard
            .take()
            .unwrap_or_else(|| ResumeGuard::new(options.resume))
            .with_clock(std::sync::Arc::new(perf::RecorderClock(
                perf.recorder.clone(),
            )));
        let mut resume = resume::Resume::new(guard);
        if let Some(pressure) = options.pressure_watcher.take() {
            resume.give_pressure(pressure, ctx);
        }
        let repaint = RepaintOwner::new(ctx);
        let frames = WindowFrames::new(&perf, options.process.clone(), repaint.repainter());
        let session = options.session.unwrap_or_else(ve_native::Session::detect);
        Self {
            options,
            state,
            close: CloseDialog::default(),
            look,
            actions,
            jobs: Jobs::default(),
            messages: Messages::default(),
            perf,
            rehearsal: rehearse::Rehearsing::default(),
            palette: PaletteState::default(),
            palette_at: None,
            shortcuts: Shortcuts::new(repaint.repainter(), session),
            frames,
            fired_apart: Vec::new(),
            memory: memory::Memory::default(),
            resume,
            logic_ran: None,
            shared,
            kept,
            cut: is_cut.then_some(Cut::New),
            repaint,
        }
    }

    /// Keeps the values of a state saved under `key` that did not read ([`saved::Reading::unread`]) under a key of
    /// their own, the newest [`saved::KEPT_MAX`] and [`saved::KEPT_BYTES_MAX`] at most, and names them in the next
    /// frame's message. For the app's own state, before the first frame.
    pub fn keep_unread(&mut self, key: &str, unread: Vec<saved::Unread>) {
        self.kept.add(key, unread);
    }

    /// Tells the person what of the saved state was lost, once.
    fn tell_unread(&mut self) {
        if let Some(cut @ Cut::New) = &mut self.cut {
            *cut = Cut::Told;
            self.messages
                .push(Message::new(Tone::Warn, ve_i18n::t!("saved-cut")));
        }
        if let Some(line) = self.kept.take_line() {
            self.messages.push(Message::new(Tone::Warn, line));
        }
    }

    /// The scope keeping this shell apart from another in the same context ([`ShellOptions::scope`]).
    pub fn scope(&self) -> Option<&str> {
        self.options.scope.as_deref()
    }

    /// `base` kept apart for this shell ([`scoped_id`]): for the ids of what the app draws in it that another
    /// shell may draw too, such as its splits. `base` itself in an unscoped shell.
    pub fn scoped_id(&self, base: impl Into<egui::Id>) -> egui::Id {
        scoped_id(base.into(), self.scope())
    }

    /// The salt of a part of the chrome named `base`, with this shell's scope.
    pub(crate) fn salt<'a>(&'a self, base: &'a str) -> scope::Salt<'a> {
        scope::Salt::new(base, self.scope())
    }

    /// The frame's logic without a body: [`Self::logic_with`].
    pub fn logic(&mut self, ctx: &egui::Context) {
        self.logic_with(ctx, &mut NoBody);
    }

    /// The frame's logic, for every frame, also one eframe runs without drawing because the window is minimized
    /// or occluded (`eframe::App::logic`): presence and memory pressure, the trims they call for (CHR-29), then
    /// `body`'s logic ([`Body::logic`]). [`Self::show_with`] calls it when the host did not.
    pub fn logic_with(&mut self, ctx: &egui::Context, body: &mut dyn Body) {
        let viewport = ctx.viewport_id();
        let drawn = ctx.input(|i| {
            i.raw
                .viewports
                .get(&viewport)
                .is_none_or(|v| v.visible() != Some(false))
        });
        let entered = self.enter(ctx);
        self.logic_frame(ctx, body, drawn);
        if let Some(entered) = entered {
            self.leave(ctx, entered);
        }
        self.logic_ran = Some(drawn);
    }

    /// The logic; `drawn`: a ui pass follows, so the frame's recording begins here.
    fn logic_frame(&mut self, ctx: &egui::Context, body: &mut dyn Body, drawn: bool) {
        self.tell_unread();
        if drawn {
            self.perf.begin(ctx);
        } else {
            ve_basics::hide_hover_links(ctx, ctx.viewport_id());
        }
        let fresh_input = drawn && ctx.current_pass_index() == 0;
        if fresh_input && let Some(ended) = self.perf.ended() {
            self.resume.guard.frame_took(ended.cpu);
        }
        let settings = self.state.coming_back.apply(self.options.resume);
        for level in self
            .resume
            .frame(ctx, settings, fresh_input)
            .into_iter()
            .flatten()
        {
            self.trim_with(ctx, level, body);
        }
        let rec = (drawn && self.perf.recording()).then(|| self.perf.recorder.clone());
        if let Some(report) = &mut self.memory.last {
            body.trimmed_late(report);
        }
        body.logic(rec.as_ref());
        self.frames.drain(&mut self.perf.process);
        self.run_pressed(ctx, body);
        self.shortcuts.publish(&self.actions);
    }

    /// Runs the actions whose keys were pressed in the app's other windows. The windows they open do so here, and this
    /// one comes to the front for them; one that is open stays open, as the person did not see it.
    fn run_pressed(&mut self, ctx: &egui::Context, body: &mut dyn Body) {
        let pressed = self.shortcuts.take_pressed();
        if pressed.is_empty() {
            return;
        }
        let anchor = self.palette_at.unwrap_or_else(|| Anchor::window(ctx));
        let mut is_wanted = false;
        for (id, source) in pressed {
            let is_open = match id {
                SETTINGS => self.state.windows.settings,
                ABOUT => self.state.windows.about,
                DEBUG => self.state.windows.debug,
                _ => false,
            };
            if is_open {
                is_wanted = true;
                continue;
            }
            if let Err(refused) = self.actions.trigger(id, source) {
                self.messages
                    .push(Message::new(Tone::Neutral, refused.to_string()));
                continue;
            }
            // Each before the next, which may be the same key again.
            let fired = self.run_fired(ctx, body, anchor);
            self.keep_fired(fired);
            is_wanted |=
                matches!(id, SETTINGS | ABOUT | DEBUG) || (id == QUIT && self.close.is_asking());
        }
        // What they switched is checked in the other windows' palettes, also while this one draws nothing.
        self.sync_actions(ctx);
        if is_wanted {
            if ctx.input(|i| i.viewport().minimized == Some(true)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if self.session() == ve_native::Session::Wayland {
                // Focus does nothing there. This goes through xdg-activation, without an input serial, which winit
                // does not give: some compositors focus the window for it, others mark it as urgent.
                let attention = egui::UserAttentionType::Critical;
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(attention));
            }
            ctx.request_repaint();
        }
    }

    /// Keeps the app's actions until it takes them, the newest [`FIRED_MAX`].
    fn keep_fired(&mut self, fired: Vec<Fired>) {
        self.fired_apart.extend(fired);
        let over = self.fired_apart.len().saturating_sub(FIRED_MAX);
        if over > 0 {
            log::warn!("ve_shell: {over} fired actions are lost, the app takes none");
            self.fired_apart.drain(..over);
        }
    }

    /// The keys of the shell's actions for another OS window of the app with an egui context of its own: it makes a
    /// [`WindowShortcuts`] of it on its thread.
    pub fn shortcuts(&self) -> Shortcuts {
        self.shortcuts.clone()
    }

    /// What the recorder of another OS window of the app follows and where it reports: the window makes a
    /// [`WindowRecorder`] of it on its thread.
    pub fn window_frames(&self) -> WindowFrames {
        self.frames.clone()
    }

    /// The app's actions fired since the last frame by keys pressed in its other windows. They are in the next
    /// [`ShellOutput::fired`] too, unless taken here: for an app that acts on them while its main window is hidden,
    /// after [`Self::logic_with`].
    pub fn take_fired(&mut self) -> Vec<Fired> {
        std::mem::take(&mut self.fired_apart)
    }

    /// The return's guard (CHR-32): the stage, the prefetch, the frames over the budget.
    pub fn resume_guard(&self) -> &ResumeGuard {
        &self.resume.guard
    }

    /// The presence the shell keeps (OS-5), `None` before the first frame.
    pub fn presence(&self) -> Option<ve_os::Presence> {
        self.resume.presence()
    }

    /// Trims the memory the app can rebuild at `level` (BAS-13): every part in the context's trim registry, the
    /// app's own ([`ShellOptions::trim`]), then the heap. The report is also the Debug window's.
    pub fn trim(&mut self, ctx: &egui::Context, level: TrimLevel) -> &TrimReport {
        self.trim_with(ctx, level, &mut NoBody)
    }

    /// [`Self::trim`] with `body`'s parts ([`Body::trim`]) after the registry's.
    pub fn trim_with(
        &mut self,
        ctx: &egui::Context,
        level: TrimLevel,
        body: &mut dyn Body,
    ) -> &TrimReport {
        let mut report = trim::trim_parts(ctx, level);
        body.trim(level, &mut report);
        if let Some(app) = self.options.trim.as_deref_mut() {
            report.trim_owned(self.options.app_name.clone(), app);
        }
        report.finish();
        self.memory.last.insert(report)
    }

    /// What the last trim did, `None` before the first. The body's other windows add their parts as they answer
    /// ([`Body::trimmed_late`]).
    pub fn last_trim(&self) -> Option<&TrimReport> {
        self.memory.last.as_ref()
    }

    /// Save the state into `storage` (if [`ShellOptions::persist`]).
    pub fn save(&self, storage: &mut dyn Save) {
        if self.options.persist {
            self.state.save(storage, self.scope());
            if let Some(text) = self.kept.text() {
                storage.set_string(&Kept::key(self.scope()), text.to_owned());
            }
            if self.cut == Some(Cut::Told) {
                storage.set_string(ve_native::MENDED_KEY, String::new());
            }
        }
    }

    /// The options the shell runs with.
    pub fn options(&self) -> &ShellOptions {
        &self.options
    }

    /// A handle background tasks use to request a repaint; it never keeps the egui context alive.
    pub fn repainter(&self) -> Repainter {
        self.repaint.repainter()
    }

    /// The recorder every frame goes into; also in the egui context (`ve_basics::perf::recorder`).
    pub fn recorder(&self) -> &Recorder {
        &self.perf.recorder
    }

    /// The frames that took [`ProcessSettings::stall_after`] or longer, oldest first (CHR-28), those of the app's other
    /// OS windows with their titles.
    pub fn stalls(&self) -> impl Iterator<Item = &Stall> {
        self.perf.process.stalls().iter()
    }

    /// Start a swap rehearsal (OS-3) with [`ShellOptions::rehearsal`], unless one runs: the app's memory goes
    /// to swap through its own cgroup, then the shell records the frames that bring it back.
    /// [`Self::rehearsal_finished`] gives the outcome; the Debug window shows it too.
    pub fn rehearse(&mut self) {
        self.rehearsal
            .start(self.options.rehearsal, self.repaint.repainter());
    }

    /// What the running rehearsal is doing; `None` while none runs.
    pub fn rehearsal_running(&self) -> Option<&'static str> {
        self.rehearsal.running()
    }

    /// The rehearsal's outcome, once: in the frame it ends.
    pub fn rehearsal_finished(&mut self) -> Option<&RehearsalOutcome> {
        self.rehearsal.take_finished()
    }

    /// The performance numbers of the main window to show, held at the readout's rate ([`ShellOptions::readout`]).
    pub fn readout(&self) -> &Shown {
        self.perf.readout.shown()
    }

    /// The action registry of the menus and keys: the shell's and the app's actions. Set an app action's
    /// enabled state with its reason (`set_enabled`) and its check (`set_checked`) here, each frame or when
    /// they change; `on` runs a handler as it fires.
    pub fn actions_mut(&mut self) -> &mut Actions {
        &mut self.actions
    }

    /// The id of the tab picked in a left panel of tabs ([`Slots::left_tabs`]); `None` until one was picked or
    /// restored, when the first shows.
    pub fn left_tab(&self) -> Option<&str> {
        self.state.left_tab.as_deref()
    }

    /// Picks the left panel's tab `id` and leaves the panel as it shows.
    pub fn pick_left_tab(&mut self, id: impl Into<String>) {
        self.state.left_tab = Some(id.into());
    }

    /// Picks the left panel's tab `id` and opens the panel, also from its rail or hidden: for the host to
    /// show something there that waits on the person.
    pub fn open_left_tab(&mut self, id: impl Into<String>) {
        self.state.left_tab = Some(id.into());
        self.state.side_panel.shown = ve_theme::panel::Shown::Open;
    }

    /// The id of the place picked in the navigation list ([`Slots::nav`]); `None` until one was picked or
    /// restored, when the first shows. A `ve_app` shell keeps a tile tree per place.
    pub fn place(&self) -> Option<&str> {
        self.state.place.as_deref()
    }

    /// Picks the place `id` of the navigation list and leaves the panel as it shows: for the host to start at
    /// a place it was asked for, or to go to one from a command.
    pub fn pick_place(&mut self, id: impl Into<String>) {
        self.state.place = Some(id.into());
    }

    /// The id of the tool panel open in the left panel's lower split ([`Slots::tools`]); `None` while none is.
    pub fn tool(&self) -> Option<&str> {
        self.state.tool.as_deref()
    }

    /// Opens the tool panel `id` in the left panel's lower split, closing another one, and opens the panel,
    /// also from its rail or hidden: for the host to show something there that waits on the person.
    pub fn open_tool(&mut self, id: impl Into<String>) {
        self.state.tool = Some(id.into());
        self.state.side_panel.shown = ve_theme::panel::Shown::Open;
    }

    /// Closes the open tool panel; the left panel stays as it shows.
    pub fn close_tool(&mut self) {
        self.state.tool = None;
    }

    /// The left side panel's state: open, rail or hidden, docked or floating, its width.
    pub fn left_panel_state(&self) -> &ve_theme::panel::SidePanelState {
        &self.state.side_panel
    }

    /// The right side panel's state.
    pub fn right_panel_state(&self) -> &ve_theme::panel::SidePanelState {
        &self.state.right_panel
    }

    /// Opens the Settings window, at the category `key` when given (one of the shell's, such as `"input"`, or
    /// one the app declares through [`Slots::settings`]); the search is cleared.
    pub fn open_settings(&mut self, key: Option<&str>) {
        self.state.windows.settings = true;
        if let Some(key) = key {
            self.state.settings_page.open(key);
        }
    }

    /// Whether the Settings window is open.
    pub fn settings_open(&self) -> bool {
        self.state.windows.settings
    }

    /// The session's messages on the bottom bar; any thread may push to a clone.
    pub fn messages(&self) -> &Messages {
        &self.messages
    }

    /// The background jobs on the bottom bar; any thread may start one on a clone.
    pub fn jobs(&self) -> &Jobs {
        &self.jobs
    }

    /// The bottom bar's settings (strip, readouts).
    pub fn bottom_bar_settings(&self) -> &ve_dash::BarSettings {
        &self.state.bottom_bar
    }

    /// The top bar's settings: menus, field, badge, collapsed menu, window controls.
    pub fn top_bar_settings(&self) -> &ve_theme::topbar::TopBarSettings {
        &self.state.top_bar
    }

    /// The top bar's settings to change, as the Settings window does.
    pub fn top_bar_settings_mut(&mut self) -> &mut ve_theme::topbar::TopBarSettings {
        &mut self.state.top_bar
    }

    /// The bottom bar's settings to change, as its context menu and the Settings window do.
    pub fn bottom_bar_settings_mut(&mut self) -> &mut ve_dash::BarSettings {
        &mut self.state.bottom_bar
    }

    /// What the host knows of the frame, before [`Self::show`]: the previous frame's whole CPU time, and a way
    /// to read the display's refresh rate in Hz (the shell reads it every two seconds; `None` without a window).
    pub fn host_frame(
        &mut self,
        cpu: Option<Duration>,
        refresh_hz: Option<&dyn Fn() -> Option<f32>>,
    ) {
        self.perf.host(cpu, refresh_hz);
    }

    /// Draw the whole shell into the root `ui` with nothing from the app this frame: [`Self::show`] with
    /// empty [`Slots`].
    pub fn ui(&mut self, ui: &mut Ui) {
        let _ = self.show(ui, Slots::new());
    }

    /// Draw the whole shell into the root `ui` with what the app puts into it this frame: top bar, bottom bar,
    /// side panels, windows, the centre, the quit dialog. Returns the app's actions that fired and what the bars
    /// and panels reported.
    pub fn show(&mut self, ui: &mut Ui, slots: Slots<'_>) -> ShellOutput {
        self.show_with(ui, slots, &mut NoBody)
    }

    /// [`Self::show`] with a [`Body`] that fills the rest.
    pub fn show_with(&mut self, ui: &mut Ui, slots: Slots<'_>, body: &mut dyn Body) -> ShellOutput {
        let entered = self.enter(ui.ctx());
        let fixed = self.options.fixed_colors.is_some();
        self.shared
            .follow(ui.ctx(), &mut self.state, &self.look, fixed);
        match self.logic_ran.take() {
            None => self.logic_frame(ui.ctx(), body, true),
            // The host thought the window hidden and drew all the same.
            Some(false) => self.perf.begin(ui.ctx()),
            Some(true) => {}
        }
        // Surely hidden: the chrome alone, no app slots and no widgets (CHR-29).
        let hidden = self.resume.surely_hidden();
        let slots = if hidden { Slots::new() } else { slots };
        self.rehearsal.frame(ui.ctx(), &mut self.perf);
        // A frame that is not recorded (the shell's own idle wake-up) opens no scopes either.
        let rec = self.perf.recording().then(|| self.perf.recorder.clone());
        body.begin(rec.as_ref());
        chrome::apply_look(ui.ctx(), &self.state);
        self.apply_view(ui.ctx());
        let Slots {
            document,
            documents,
            top_left,
            top_right,
            badge,
            bottom_left,
            bottom_right,
            bottom_contents,
            left,
            left_tabs,
            nav,
            place_panel,
            tools,
            right,
            right_list,
            centre,
            palette,
            settings,
        } = slots;

        self.sync_actions(ui.ctx());
        for refused in self.actions.handle_input(ui.ctx()) {
            self.messages
                .push(Message::new(Tone::Neutral, refused.to_string()));
        }
        let top = chrome::top_bar(
            self,
            ui,
            body,
            (document, documents),
            (top_left, top_right),
            badge,
        );
        let bottom = chrome::bottom_bar(self, ui, bottom_left, bottom_right, bottom_contents);
        let nav = nav.filter(|n| !n.places.is_empty());
        let mut left_tabs = left_tabs.filter(|t| !t.tabs.is_empty());
        let mut tools = tools.filter(|t| !t.tools.is_empty());
        let (navigated, centre) = match nav {
            Some(NavFill {
                title,
                places,
                centre: draw,
            }) => {
                // The place's own panel, of the place shown before a pick this frame.
                let own = chrome::place_at(self.state.place.as_deref(), &places)
                    .and_then(|id| places.iter().find(|p| p.id == id))
                    .and_then(|p| Some((p.id.clone(), p.panel.as_deref()?)));
                let railed = left_tabs.is_some()
                    || tools.is_some()
                    || places.iter().any(|p| p.panel.is_some());
                let upper = match (left_tabs.take(), own, place_panel) {
                    (Some(fill), _, _) => chrome::Upper::Tabs(fill),
                    (None, Some((id, panel_title)), Some(add)) => {
                        chrome::Upper::Fill(slots::PanelFill {
                            title: panel_title,
                            add: Box::new(move |ui: &mut Ui| add(ui, &id)),
                        })
                    }
                    _ => chrome::Upper::None,
                };
                let (response, picked) = if railed {
                    let fill = chrome::RailFill {
                        title,
                        upper,
                        places: &places,
                        tools: tools.take(),
                    };
                    chrome::rail_panel(ui, fill, &mut self.state, self.options.scope.as_deref())
                } else {
                    chrome::nav_panel(self, ui, title, &places)
                };
                let shown = picked
                    .as_deref()
                    .and_then(|id| places.iter().find(|p| p.id == id));
                if !hidden {
                    body.place(shown.map(|p| (p.id.as_str(), p.name.as_str())));
                }
                let body_place = shown.is_some_and(|p| p.body);
                // a body place leaves the centre free for the body
                let centre = (!body_place).then(|| {
                    Centre::One(Box::new(move |ui: &mut Ui| {
                        if let Some(id) = picked {
                            draw(ui, &id);
                        }
                    }))
                });
                (Some(response), centre)
            }
            None => {
                if !hidden {
                    body.place(None);
                }
                (None, centre)
            }
        };
        let has_nav = navigated.is_some();
        let (left, right, right_clicked) =
            chrome::panels(self, ui, left, left_tabs, tools, right, right_list, has_nav);
        let left = navigated.or(left);

        windows::show(ui.ctx(), self, body, settings);
        if let Some(level) = self.memory.request.take() {
            self.trim_with(ui.ctx(), level, body);
        }

        let splits = &mut self.state.splits;
        // The body's dock meets the panels, the bars and the window's edges (CHR-43); the app's own centre
        // keeps the theme's margin.
        let margin = ve_theme::Tokens::of_ui(ui).space.m;
        let panel = Frame::central_panel(ui.style()).inner_margin(0.0);
        CentralPanel::default().frame(panel).show(ui, |ui| {
            let free = centre.is_none();
            // The app's centre is a part of the return's warming (CHR-32), each side of a split one.
            let part = |ui: &mut Ui, salt: &str, add: slots::DrawOnce<'_>| {
                resume::part(ui, egui::Id::unique(("ve_shell.centre", salt)), add);
            };
            if let Some(centre) = centre {
                Frame::NONE
                    .inner_margin(margin)
                    .show(ui, |ui| match centre {
                        Centre::One(add) => part(ui, "one", add),
                        Centre::Split {
                            key,
                            split,
                            first,
                            second,
                        } => {
                            let state = splits.entry(key.to_owned()).or_default();
                            split.show(
                                ui,
                                state,
                                Box::new(move |ui: &mut Ui| part(ui, "first", first)),
                                Box::new(move |ui: &mut Ui| part(ui, "second", second)),
                            );
                        }
                    });
            }
            if !hidden {
                body.centre(ui, rec.as_ref(), free);
            }
        });
        body.end(ui, rec.as_ref());

        let anchor = top.palette_anchor();
        self.palette_at = Some(anchor);
        let mut fired = self.take_fired();
        fired.extend(self.run_fired(ui.ctx(), body, anchor));
        let palette_picked = self.palette(ui.ctx(), palette);
        // What the palette ran.
        fired.extend(self.run_fired(ui.ctx(), body, anchor));
        let close_id = self.salt("ve_shell_close_dialog").id();
        let close = self
            .close
            .ui(ui.ctx(), close_id, &self.options.app_name, body.busy());
        self.shared.publish(ui.ctx(), &self.state);
        self.perf.end(ui.ctx());
        if let Some(entered) = entered {
            self.leave(ui.ctx(), entered);
        }
        ShellOutput {
            fired,
            documents: top.documents.clone(),
            top,
            bottom,
            left,
            right,
            right_clicked,
            palette_picked,
            closing: close.closing,
            quit_cancelled: close.cancelled,
        }
    }

    /// A scoped shell puts its recorder and its warm gate into the context while it runs a frame, for the
    /// widgets drawn in it; the ones it found there come back after ([`Self::leave`]). `None` for an unscoped
    /// shell, whose are there all along.
    fn enter(&self, ctx: &egui::Context) -> Option<Entered> {
        self.scope()?;
        let recorder = ve_basics::perf::recorder(ctx);
        ve_basics::perf::install(ctx, self.perf.recorder.clone());
        let gate = self.resume.guard.swap_gate(ctx);
        Some(Entered { recorder, gate })
    }

    /// Puts back what [`Self::enter`] found.
    fn leave(&self, ctx: &egui::Context, entered: Entered) {
        if let Some(recorder) = entered.recorder {
            ve_basics::perf::install(ctx, recorder);
        }
        self.resume.guard.restore_gate(ctx, entered.gate);
    }

    /// Whether the command palette is open.
    pub fn palette_open(&self) -> bool {
        self.palette.is_open()
    }

    /// The command palette over the shell's and the app's actions and the app's groups, while it is open; refused
    /// commands are also said on the bottom bar. Returns the app's entry picked.
    fn palette(&mut self, ctx: &egui::Context, groups: Vec<Group<'_>>) -> Option<PalettePick> {
        let out = CommandPalette::new()
            .id_salt(scope::Salt::new("ve_shell", self.options.scope.as_deref()))
            .actions(&mut self.actions)
            .groups(groups)
            .show(ctx, &mut self.palette);
        for refused in out.refused {
            self.messages
                .push(Message::new(Tone::Neutral, refused.to_string()));
        }
        match out.picked {
            Some(Picked::Item { group, id }) => Some(PalettePick { group, id }),
            Some(Picked::Action(_)) | None => None,
        }
    }

    fn session(&self) -> ve_native::Session {
        self.options
            .session
            .unwrap_or_else(ve_native::Session::detect)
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
        view::sync_actions(a, self.state.view.scale);
        let center = actions::center_reason(self.session());
        let a = &mut self.actions;
        a.set_enabled(CENTER, center.map_err(Into::into));
    }

    /// The view settings: the scale and the scroll speeds.
    pub fn view_settings(&self) -> &ViewSettings {
        &self.state.view
    }

    /// The view settings to change, as the Settings window and *View → Scale* do; applied from the next
    /// [`Self::show`] on.
    pub fn view_settings_mut(&mut self) -> &mut ViewSettings {
        &mut self.state.view
    }

    /// The scale as egui's zoom factor and the scroll speeds in the input plugin, where they changed.
    fn apply_view(&self, ctx: &egui::Context) {
        view::apply_scale(ctx, self.state.view.scale);
        view::set_scroll_speed(ctx, self.state.view.scroll);
    }

    /// Run the shell's own actions that fired this frame, then the body's; the app's are returned in order.
    /// `anchor` is where the command palette opens: the top bar's field this frame.
    fn run_fired(
        &mut self,
        ctx: &egui::Context,
        body: &mut dyn Body,
        anchor: Anchor,
    ) -> Vec<Fired> {
        let mut app = Vec::new();
        for fired in self.actions.take_fired() {
            // *View → Scale*'s step entries.
            if let Some(scale) = view::step_action(fired.id) {
                self.state.view.scale = scale;
                self.apply_view(ctx);
                continue;
            }
            match fired.id {
                SETTINGS => self.state.windows.settings ^= true,
                ABOUT => self.state.windows.about ^= true,
                DEBUG => self.state.windows.debug ^= true,
                QUIT => self.close.request(ctx, body.busy()),
                THEME => ctx.set_theme(match ctx.theme() {
                    egui::Theme::Dark => egui::Theme::Light,
                    egui::Theme::Light => egui::Theme::Dark,
                }),
                LEFT_PANEL => toggle_panel(&mut self.state.side_panel),
                RIGHT_PANEL => toggle_panel(&mut self.state.right_panel),
                CENTER => {
                    if let Some(cmd) = egui::ViewportCommand::center_on_screen(ctx) {
                        ctx.send_viewport_cmd(cmd);
                    }
                }
                RESET_UI_MEMORY => ve_basics::reset_egui_memory(ctx),
                ZOOM_IN | ZOOM_OUT => {
                    if let Some(s) = view::next_step(self.state.view.scale, fired.id == ZOOM_IN) {
                        self.state.view.scale = s;
                    }
                    self.apply_view(ctx);
                }
                ZOOM_RESET => {
                    self.state.view.scale = SCALE_DEFAULT;
                    self.apply_view(ctx);
                }
                // Picked in the palette itself, which closed on the pick.
                PALETTE_ACTION if fired.source == Source::Palette => {}
                PALETTE_ACTION => self.palette.toggle(anchor),
                id if body.action(ctx, id) => {}
                _ => app.push(fired),
            }
        }
        app
    }

    /// The app menu (BAS-4) of this app: its name, description and build, the storage reset.
    fn app_menu(&self) -> AppMenu<'_> {
        AppMenu::new(&self.options.build_info)
            .title(&self.options.app_name)
            .description(&self.options.description)
            .resets(&self.options.resets)
    }

    /// The confirmed *Reset storage to defaults*: the body as at a first start, the windows closed, the panels,
    /// splits and bars as they start, the theme following the system, egui's memory forgotten; the next save
    /// writes these over the stored state.
    fn reset_storage(&mut self, ctx: &egui::Context, body: &mut dyn Body) {
        body.reset();
        let fresh = State::new(&self.options);
        self.state.side_panel = fresh.side_panel;
        self.state.left_tab = fresh.left_tab;
        self.state.right_panel = fresh.right_panel;
        self.state.splits = fresh.splits;
        self.state.top_bar = fresh.top_bar;
        self.state.bottom_bar = fresh.bottom_bar;
        self.state.windows = fresh.windows;
        ve_basics::reset_egui_memory(ctx);
        ctx.set_theme(egui::ThemePreference::System);
    }
}

/// What *Reset storage to defaults* puts back of the shell, for its confirm dialog ([`ShellOptions::resets`]).
pub const RESETS: &str = "the panels, the splits, the bars, the open windows and the theme switch";

/// Show a panel (open, or on its rail as it was) or hide it; its toggle in the top bar stays.
fn toggle_panel(panel: &mut ve_theme::panel::SidePanelState) {
    panel.cycle();
}
