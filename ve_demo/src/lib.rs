//! The demo of every vhrd_egui crate in one app: the ve_app shell with a navigation list of the crates' demos
//! in its left panel (CHR-18) and the picked one in the centre, each page made the first time it shows.
//!
//! Run: `cargo run -p ve_demo`, or `cargo run -p ve_demo -- --page bits` to start at one page. The pages are
//! in [`pages`]; the kittests in `tests/it/` drive them one by one.

pub mod pages;

use std::collections::HashMap;
use std::path::PathBuf;

use egui::Ui;
use pages::{Key, PAGES, Page, Start};
use ve_app::ve_shell::Tab;
use ve_app::{Shell, ShellOptions, Slots};

/// The navigation list's title, in the left panel's header and menus.
pub const NAV_TITLE: &str = "Pages";

/// The shell's options: a left panel the app fills each frame with its pages.
pub fn options() -> ShellOptions {
    ShellOptions::new("vhrd_egui demo", ve_basics::build_info!())
        .description("Every vhrd_egui crate's demo, one page each.")
        .slot_panels(true, false)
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
        let Self { start, open } = self;
        match Key::of(key) {
            Some(k) => open.entry(k).or_insert_with(|| k.start(start)).ui(ui),
            None => {
                ui.weak(format!("No page {key} in this build"));
            }
        }
    }

    /// Save what the open pages keep between runs.
    fn save(&self, storage: &mut dyn eframe::Storage) {
        for page in self.open.values() {
            page.save(storage);
        }
    }
}

/// The pages as places of the navigation list: icon, title, what each shows.
pub fn places() -> Vec<Tab> {
    PAGES
        .iter()
        .map(|p| Tab::new(p.key, p.icon, p.title).summary(p.about))
        .collect()
}

/// The app eframe runs: the shell around the pages.
pub struct App {
    shell: Shell,
    demo: Demo,
}

impl App {
    /// The shell with every page, starting at `page` if given; the SpaceMouse pages read `socket`.
    pub fn new(cc: &eframe::CreationContext<'_>, page: Option<Key>, socket: PathBuf) -> Self {
        Self::with_options(cc, options(), page, socket)
    }

    /// [`Self::new`] on the shell's `options`, such as [`options`] with a fixed build for a test.
    pub fn with_options(
        cc: &eframe::CreationContext<'_>,
        options: ShellOptions,
        page: Option<Key>,
        socket: PathBuf,
    ) -> Self {
        let cx = ve_widget::context::Context::new(Box::new(()));
        let mut shell = Shell::new(cc, cx, options);
        if let Some(page) = page {
            shell.chrome_mut().pick_left_tab(page.key());
        }
        let start = Start::new(cc, socket);
        Self {
            shell,
            demo: Demo::new(start),
        }
    }

    /// The chrome, to read the picked page.
    pub fn chrome(&self) -> &ve_app::ve_shell::Shell {
        self.shell.chrome()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.shell.host_frame(frame);
        let demo = &mut self.demo;
        let slots = Slots::new().nav(NAV_TITLE, places(), |ui, key| demo.ui(key, ui));
        let _ = self.shell.show(ui, slots);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::App::save(&mut self.shell, storage);
        self.demo.save(storage);
    }

    fn persist_egui_memory(&self) -> bool {
        eframe::App::persist_egui_memory(&self.shell)
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        eframe::App::clear_color(&self.shell, visuals)
    }
}
