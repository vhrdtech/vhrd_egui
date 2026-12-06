//! The demo of every vhrd_egui crate in one app: the ve_app shell with one tab per crate's demo, each an app view
//! (WID-12) whose state is made the first time its tab shows.
//!
//! Run: `cargo run -p ve_demo`, or `cargo run -p ve_demo -- --page bits` to bring one page forward. The pages are
//! in [`pages`]; the kittests in `tests/it/` drive them one by one.

pub mod pages;

use std::collections::HashMap;
use std::path::PathBuf;

use egui::Ui;
use pages::{Key, Page, Start};
use ve_app::{Layout, Shell, ShellOptions, Slots, Views};

/// The shell's options: every page a view, all in one row of tabs at first.
pub fn options() -> ShellOptions {
    ShellOptions::new("vhrd_egui demo", ve_basics::build_info!())
        .description("Every vhrd_egui crate's demo, one tab each.")
        .views(pages::VIEWS)
        .default_layout(|| Layout::Tabs(Key::ALL.iter().map(|k| Layout::View(k.key())).collect()))
}

/// The pages opened so far, drawn as the shell's views.
pub struct Demo {
    start: Start,
    open: HashMap<Key, Box<dyn Page>>,
}

impl Demo {
    /// No page made yet; each is made from `start` when its tab first shows.
    pub fn new(start: Start) -> Self {
        Self {
            start,
            open: HashMap::new(),
        }
    }

    /// Save what the open pages keep between runs.
    fn save(&self, storage: &mut dyn eframe::Storage) {
        for page in self.open.values() {
            page.save(storage);
        }
    }
}

impl Views for Demo {
    fn ui(&mut self, key: &str, ui: &mut Ui) {
        let Self { start, open } = self;
        match Key::of(key) {
            Some(k) => open.entry(k).or_insert_with(|| k.start(start)).ui(ui),
            None => {
                ui.weak(format!("No page {key} in this build"));
            }
        }
    }
}

/// The app eframe runs: the shell around the pages.
pub struct App {
    shell: Shell,
    demo: Demo,
}

impl App {
    /// The shell with every page, `page` brought forward if given; the SpaceMouse pages read `socket`.
    pub fn new(cc: &eframe::CreationContext<'_>, page: Option<Key>, socket: PathBuf) -> Self {
        let cx = ve_widget::context::Context::new(Box::new(()));
        let mut shell = Shell::new(cc, cx, options());
        if let Some(page) = page {
            shell.open_view(page.key());
        }
        let start = Start::new(cc, socket);
        Self {
            shell,
            demo: Demo::new(start),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.shell.host_frame(frame);
        let _ = self.shell.show_views(ui, Slots::new(), &mut self.demo);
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
