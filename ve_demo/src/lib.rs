//! The demo of every vhrd_egui crate in one app: the ve_app shell with a navigation list of the crates' demos
//! in its left panel (CHR-18) and the picked one in the centre, each page made the first time it shows. The
//! pages are also a group of the command palette (`@`, CHR-22): picking one there shows it.
//!
//! It runs on `ve_native::run_windows`: a widget sent to another OS window keeps its own frame rate there (WID-24).
//!
//! Run: `cargo run -p ve_demo`, or `cargo run -p ve_demo -- --page bits` to start at one page. The pages are
//! in [`pages`]; the kittests in `tests/it/` drive them one by one.

pub mod pages;

ve_i18n::locales!();

/// Hands ve_i18n the demo's domain: its languages and its name in every crate's messages (I18N-1). Call it once,
/// before the first frame.
///
/// # Errors
///
/// A second call, or one after the first lookup.
pub fn init_i18n() -> Result<(), ve_i18n::InitError> {
    ve_i18n::init(&LOCALES)
}

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use egui::Ui;
use pages::puck::Puck;
use pages::{Bottom, Key, PAGES, Page, Start};
use ve_app::ve_shell::{PaletteItem, RehearsalOutcome, Stall, Tab};
use ve_app::{Shell, ShellOptions, Slots};
use ve_native::{WindowApp, WindowCx, WindowFrame};
use ve_spacemouse::{CalibrateSteps, Config, SettingsPanel};
use ve_theme::Tone;

/// The navigation list's title, in the left panel's header and menus.
pub const NAV_TITLE: &str = "Pages";

/// The command palette's group of pages, which `@` narrows to.
pub const PAGES_GROUP: &str = "Pages";

/// The right panel's title: every state a panel row can be in.
pub const RIGHT_TITLE: &str = "Panel rows";

/// The shell's options: a left panel the app fills each frame with its pages.
pub fn options() -> ShellOptions {
    ShellOptions::new("vhrd_egui demo", ve_basics::build_info!())
        .description("Every vhrd_egui crate's demo, one page each.")
        .slot_panels(true, true)
        .default_layout(pages::tiles::default_layout)
}

/// The pages opened so far.
pub struct Demo {
    start: Start,
    open: HashMap<Key, Box<dyn Page>>,
}

impl Demo {
    /// No page made yet; each is made from `start` when it first shows.
    pub fn new(start: Start) -> Self {
        Self {
            start,
            open: HashMap::new(),
        }
    }

    /// Draw the page `key`, made now if it is new.
    pub fn ui(&mut self, key: &str, ui: &mut Ui) {
        match Key::of(key) {
            Some(k) => self.page(k).ui(ui),
            None => {
                ui.weak(format!("No page {key} in this build"));
            }
        }
    }

    /// The page `key`'s items on the shell's bottom bar.
    pub fn bottom(&mut self, key: &str, bar: &mut Bottom<'_>) {
        if let Some(k) = Key::of(key) {
            self.page(k).bottom(bar);
        }
    }

    /// Whether the page `key` is made: it has shown once.
    pub fn is_made(&self, key: Key) -> bool {
        self.open.contains_key(&key)
    }

    /// The page `key`'s view of the shell's top bar settings.
    pub fn top(&mut self, key: &str, settings: &mut ve_theme::topbar::TopBarSettings) {
        if let Some(k) = Key::of(key) {
            self.page(k).top(settings);
        }
    }

    /// The page `key`, made now if it is new.
    fn page(&mut self, key: Key) -> &mut Box<dyn Page> {
        let Self { start, open } = self;
        open.entry(key).or_insert_with(|| key.start(start))
    }

    /// The page that `key`'s page links to, when its link was clicked.
    fn take_link(&mut self, key: &str) -> Option<Key> {
        self.open.get_mut(&Key::of(key)?)?.take_link()
    }

    /// The SpaceMouse's events of this frame, before the pages.
    fn begin_frame(&self, ctx: &egui::Context) {
        if let Some(puck) = self.start.puck.get() {
            puck.borrow_mut().begin_frame(ctx);
        }
    }

    /// The SpaceMouse's windows after the pages, whichever page shows.
    fn end_frame(&self, ctx: &egui::Context) {
        if let Some(puck) = self.start.puck.get() {
            puck.borrow_mut().end_frame(ctx);
        }
    }

    /// Save what the open pages keep between runs.
    fn save(&self, storage: &mut dyn eframe::Storage) {
        for page in self.open.values() {
            page.save(storage);
        }
    }
}

/// The pages as places of the navigation list: icon, title, what each shows, and a light: on for the pages made
/// already, off for those made the first time they show.
pub fn places(made: impl Fn(Key) -> bool) -> Vec<Tab> {
    Key::ALL
        .iter()
        .zip(PAGES)
        .map(|(&k, p)| {
            let tab = Tab::new(p.key, p.icon, p.title)
                .summary(p.about)
                .group(p.group)
                .light(if made(k) { Tone::Good } else { Tone::Off });
            if k.is_body() { tab.body() } else { tab }
        })
        .collect()
}

/// The pages as entries of the command palette: title, crate, icon, what each shows.
pub fn palette_pages() -> impl Iterator<Item = PaletteItem<'static>> {
    PAGES.iter().map(|p| {
        PaletteItem::new(p.key, p.title)
            .detail(p.group)
            .icon(p.icon)
            .help(p.about)
    })
}

/// Takes a swap rehearsal's outcome: `main` prints it.
pub type Report = Box<dyn FnMut(&RehearsalOutcome)>;

/// Takes each new entry of the shell's stall log (`--stall-log`, CHR-28): `main` prints it.
pub type StallSink = Box<dyn FnMut(&Stall)>;

/// Where new stalls go, and the newest one handed on.
struct StallLog {
    sink: StallSink,
    seen_seq: Option<u64>,
}

/// A swap rehearsal the app runs as it starts (`--rehearse-swap`, OS-3).
struct Rehearse {
    started: bool,
    report: Report,
}

/// The main window's app: the shell around the pages.
pub struct App {
    shell: Shell,
    demo: Demo,
    /// What the bottom bar reported last frame, for the page that put items there.
    bottom: Option<ve_dash::BarOutput>,
    rehearse: Option<Rehearse>,
    stall_log: Option<StallLog>,
    /// The calls page's runtime; the shell's Debug window lists its calls.
    _calls: Option<pages::calls::Session>,
}

impl App {
    /// The shell with every page, starting at `page` if given; the SpaceMouse pages read `socket`.
    pub fn new(window: &WindowCx<'_>, page: Option<Key>, socket: PathBuf) -> Self {
        Self::with_options(window, options(), page, socket)
    }

    /// [`Self::new`] on the shell's `options`, such as [`options`] with a fixed build for a test.
    pub fn with_options(
        window: &WindowCx<'_>,
        mut options: ShellOptions,
        page: Option<Key>,
        socket: PathBuf,
    ) -> Self {
        let calls = pages::calls::Session::start(&window.egui_ctx);
        let runtime = match &calls {
            Ok(session) => {
                options.shell.calls = Some(session.runtime().clone());
                Ok(session.runtime().clone())
            }
            Err(e) => Err(e.to_string()),
        };
        let cx = ve_widget::context::Context::new(Box::new(()));
        let mut shell = Shell::in_window(window, cx, options);
        if let Some(page) = page {
            shell.chrome_mut().pick_place(page.key());
        }
        let start = Start::new(window, socket, shell.chrome(), runtime);
        Self {
            shell,
            demo: Demo::new(start),
            bottom: None,
            rehearse: None,
            stall_log: None,
            _calls: calls.ok(),
        }
    }

    /// Read and save the SpaceMouse's mapping in `config`'s files instead of the current folder's and the user's,
    /// such as a test's own folder.
    #[must_use]
    pub fn spacemouse_files(mut self, config: Config) -> Self {
        let start = &mut self.demo.start;
        let settings = SettingsPanel::new(config, CalibrateSteps::Full);
        start.puck = Puck::start(start.socket.clone(), &start.ctx, settings).into();
        self
    }

    /// Run a swap rehearsal (OS-3) from the first frame, hand its outcome to `report` and close the window.
    pub fn rehearse_swap(mut self, report: Report) -> Self {
        self.rehearse = Some(Rehearse {
            started: false,
            report,
        });
        self
    }

    /// Hand each stall the shell logs (frames of `ProcessSettings::stall_after` or more) to `sink` once, as
    /// it is logged.
    pub fn log_stalls(mut self, sink: StallSink) -> Self {
        self.stall_log = Some(StallLog {
            sink,
            seen_seq: None,
        });
        self
    }

    /// The chrome, to read the picked page.
    pub fn chrome(&self) -> &ve_app::ve_shell::Shell {
        self.shell.chrome()
    }

    /// The chrome, to change its settings as the Settings window does.
    pub fn chrome_mut(&mut self) -> &mut ve_app::ve_shell::Shell {
        self.shell.chrome_mut()
    }
}

impl App {
    fn follow_stalls(&mut self) {
        let Some(log) = &mut self.stall_log else {
            return;
        };
        for s in self.shell.chrome().stalls() {
            // by arrival: a stall of another window comes late, with an older time
            if log.seen_seq.is_none_or(|seen| s.seq > seen) {
                (log.sink)(s);
                log.seen_seq = Some(s.seq);
            }
        }
    }

    fn follow_rehearsal(&mut self, ctx: &egui::Context) {
        let Some(r) = &mut self.rehearse else {
            return;
        };
        let chrome = self.shell.chrome_mut();
        if !r.started {
            r.started = true;
            chrome.rehearse();
            return;
        }
        if let Some(outcome) = chrome.rehearsal_finished() {
            (r.report)(outcome);
            self.rehearse = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl WindowApp for App {
    fn logic(&mut self, ctx: &egui::Context, window: &mut WindowFrame<'_>) {
        WindowApp::logic(&mut self.shell, ctx, window);
        self.follow_stalls();
    }

    fn ui(&mut self, ui: &mut Ui, _window: &mut WindowFrame<'_>) {
        let picked = self.shell.chrome().place().map(str::to_owned);
        let mut bar = Bottom {
            settings: self.shell.chrome_mut().bottom_bar_settings_mut(),
            last: self.bottom.as_ref(),
            left: Vec::new(),
            right: Vec::new(),
        };
        if let Some(key) = &picked {
            self.demo.bottom(key, &mut bar);
        }
        let Bottom { left, right, .. } = bar;
        if let Some(key) = &picked {
            self.demo
                .top(key, self.shell.chrome_mut().top_bar_settings_mut());
        }
        self.demo.begin_frame(ui.ctx());
        let places = places(|k| self.demo.is_made(k));
        let demo = &mut self.demo;
        let mut slots = Slots::new()
            .nav(NAV_TITLE, places, |ui, key| demo.ui(key, ui))
            .right_list(RIGHT_TITLE, ve_theme::panel::row_states)
            .palette_group(PAGES_GROUP, '@', palette_pages());
        for item in left {
            slots = slots.bottom_left(item);
        }
        for item in right {
            slots = slots.bottom_right(item);
        }
        let out = self.shell.show(ui, slots);
        if let Some(pick) = out.palette_picked
            && pick.group == PAGES_GROUP
        {
            self.shell.chrome_mut().pick_place(pick.id);
            // This frame's centre still shows the page left.
            ui.ctx().request_repaint();
        }
        self.demo.end_frame(ui.ctx());
        if let Some(to) = picked.as_deref().and_then(|key| self.demo.take_link(key)) {
            self.shell.chrome_mut().pick_place(to.key());
            ui.ctx().request_repaint();
        }
        self.bottom = Some(out.bottom);
        self.follow_rehearsal(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        WindowApp::save(&mut self.shell, storage);
        self.demo.save(storage);
    }

    fn persist_egui_memory(&self) -> bool {
        WindowApp::persist_egui_memory(&self.shell)
    }

    fn raw_input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        WindowApp::raw_input(&mut self.shell, ctx, input);
    }

    fn on_exit(&mut self) {
        WindowApp::on_exit(&mut self.shell);
    }

    fn auto_save_interval(&self) -> Duration {
        WindowApp::auto_save_interval(&self.shell)
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        WindowApp::clear_color(&self.shell, visuals)
    }
}
