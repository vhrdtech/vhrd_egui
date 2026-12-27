//! The same app on `ve_native::run_windows`: each window with its own thread and context (PLT-25), or, hosted, drawn
//! by eframe.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;

use eframe::egui;
use ve_native::{WindowApp, WindowCx, WindowFrame, WindowKey, Windows};

use crate::Counts;

/// What the app is started with.
#[derive(Clone, Copy)]
pub(crate) struct Args {
    /// The other windows open from the start.
    pub(crate) windows: usize,
    pub(crate) main_rests: bool,
    /// Whether each other window films itself.
    pub(crate) is_filmed: bool,
    /// How long the ui of each other window takes.
    pub(crate) slow: Duration,
}

struct Main {
    counts: Arc<Counts>,
    items: Receiver<u64>,
    rests: bool,
}

impl WindowApp for Main {
    fn logic(&mut self, _ctx: &egui::Context, _window: &mut WindowFrame<'_>) {
        self.counts.logic.fetch_add(1, Relaxed);
        let took = self.items.try_iter().count() as u64;
        self.counts.took.fetch_add(took, Relaxed);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _window: &mut WindowFrame<'_>) {
        let passes = self.counts.main.fetch_add(1, Relaxed);
        ui.label(format!("main {passes}"));
        if !self.rests {
            ui.ctx().request_repaint();
        }
    }

    fn save(&mut self, store: &mut dyn eframe::Storage) {
        store.set_string("main", "saved".to_owned());
    }
}

struct Other {
    n: usize,
    counts: Arc<Counts>,
    slow: Duration,
    text: String,
    /// A film of the window that has not begun.
    films: bool,
}

impl WindowApp for Other {
    fn ui(&mut self, ui: &mut egui::Ui, _window: &mut WindowFrame<'_>) {
        let gpu = ve_native::render_state(ui.ctx());
        assert!(gpu.is_some(), "a context leads to its window's GPU");
        if std::mem::take(&mut self.films) {
            crate::film::start(ui.ctx(), &self.counts);
        }
        crate::film::paint(ui.ctx());
        let passes = self.counts.other.fetch_add(1, Relaxed);
        let pressed = |e: &egui::Event| matches!(e, egui::Event::Key { pressed: true, .. });
        let keys = ui.input(|i| i.events.iter().filter(|e| pressed(e)).count());
        self.counts.keys.fetch_add(keys as u64, Relaxed);
        ui.label(format!("other {}: {passes}", self.n));
        ui.text_edit_singleline(&mut self.text).request_focus();
        let typed = self.text.chars().count() as u64;
        self.counts.typed.fetch_max(typed, Relaxed);
        std::thread::sleep(self.slow);
        ui.ctx().request_repaint();
    }

    fn save(&mut self, store: &mut dyn eframe::Storage) {
        store.set_string(&format!("other {}", self.n), self.text.clone());
    }
}

fn open(windows: &Windows, n: usize, counts: &Arc<Counts>, args: Args) {
    let builder = egui::ViewportBuilder::default().with_title(format!("other {n}"));
    let counts = Arc::clone(counts);
    windows.open(WindowKey::new(("other", n)), builder, move |_| {
        Box::new(Other {
            n,
            counts,
            slow: args.slow,
            text: String::new(),
            films: args.is_filmed,
        })
    });
}

/// Makes the main window's app and opens the others.
pub(crate) fn make(cx: &WindowCx<'_>, args: Args, counts: Arc<Counts>) -> Box<dyn WindowApp> {
    let main = cx.windows.handle(WindowKey::MAIN);
    let (send, items) = sync_channel(1024);
    if !args.main_rests {
        let sent = Arc::clone(&counts);
        std::thread::spawn(move || {
            while send.send(sent.sent.load(Relaxed)).is_ok() {
                sent.sent.fetch_add(1, Relaxed);
                main.wake();
                std::thread::sleep(Duration::from_millis(10));
            }
        });
    }
    for n in 1..=args.windows {
        open(&cx.windows, n, &counts, args);
    }
    let (windows, opened) = (cx.windows.clone(), Arc::clone(&counts));
    std::thread::spawn(move || {
        let mut last = args.windows;
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let n = line.parse().unwrap_or(last + 1);
            last = last.max(n);
            open(&windows, n, &opened, args);
        }
    });
    Box::new(Main {
        counts,
        items,
        rests: args.main_rests,
    })
}
