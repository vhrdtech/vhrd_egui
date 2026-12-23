//! A main window and windows drawn inside its frame, all moving, that count their frames (PLT-24).
//!
//! `two_windows [--eframe] [--immediate] [--windows N] [--main-rests]`: `--eframe` runs on `eframe::run_native`
//! instead of `ve_native::run_native`; `--immediate` shows the other windows with egui's own
//! `show_viewport_immediate`, as a library without `ve_native` does; with `--main-rests` only the other windows ask
//! for frames and no thread sends. A line on stdin pops out one more window. A window told to close goes. Every 100 ms
//! a line on stdout with the totals since the start: `ms` of time, passes of the main window's `ui` and of `logic`,
//! passes of the `other` windows together, items a thread `sent` and the logic `took`, `keys` pressed in the other
//! windows, `cpu_ms` of the event loop's thread.
//! `tests/it/main.rs` moves the windows to hidden workspaces and reads the lines.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};

use eframe::egui;

#[derive(Default)]
struct Counts {
    main: AtomicU64,
    logic: AtomicU64,
    other: AtomicU64,
    sent: AtomicU64,
    took: AtomicU64,
    keys: AtomicU64,
}

struct App {
    counts: Arc<Counts>,
    items: Receiver<u64>,
    /// The numbers of the open windows next to the main one.
    windows: Vec<usize>,
    /// The number of the window opened last.
    popped: usize,
    /// Each message pops out one more window.
    pops: Receiver<()>,
    /// Nothing asks for a frame of the main window.
    main_rests: bool,
    /// Through `ve_native::show_window`; else as an app on plain eframe does it.
    hides: bool,
}

impl eframe::App for App {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.counts.logic.fetch_add(1, Relaxed);
        let took = self.items.try_iter().count() as u64;
        self.counts.took.fetch_add(took, Relaxed);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let passes = self.counts.main.fetch_add(1, Relaxed);
        ui.label(format!("main {passes}"));
        if !self.main_rests {
            ui.ctx().request_repaint();
        }
        for () in self.pops.try_iter() {
            self.popped += 1;
            self.windows.push(self.popped);
        }
        let mut closed = Vec::new();
        for &n in &self.windows {
            let id = egui::ViewportId::from_hash_of(n);
            let builder = egui::ViewportBuilder::default().with_title(format!("other {n}"));
            let counts = &self.counts;
            let draw = |ui: &mut egui::Ui, _: egui::ViewportClass| {
                let passes = counts.other.fetch_add(1, Relaxed);
                let pressed = |e: &egui::Event| matches!(e, egui::Event::Key { pressed: true, .. });
                let keys = ui.input(|i| i.events.iter().filter(|e| pressed(e)).count());
                counts.keys.fetch_add(keys as u64, Relaxed);
                ui.label(format!("other {n}: {passes}"));
                if ui.input(|i| i.viewport().close_requested()) {
                    closed.push(n);
                }
                ui.ctx().request_repaint();
            };
            if self.hides {
                ve_native::show_window(ui.ctx(), id, builder, draw);
            } else {
                ui.ctx().show_viewport_immediate(id, builder, draw);
            }
        }
        self.windows.retain(|n| !closed.contains(n));
    }
}

/// CPU time of the process's first thread, the event loop's.
fn cpu_ms() -> u64 {
    let stat = std::fs::read_to_string("/proc/self/schedstat").unwrap_or_default();
    let nanos = stat.split(' ').next().and_then(|n| n.parse::<u64>().ok());
    nanos.unwrap_or(0) / 1_000_000
}

fn report(counts: &Counts, start: Instant) {
    println!(
        "ms={} main={} logic={} other={} sent={} took={} keys={} cpu_ms={}",
        start.elapsed().as_millis(),
        counts.main.load(Relaxed),
        counts.logic.load(Relaxed),
        counts.other.load(Relaxed),
        counts.sent.load(Relaxed),
        counts.took.load(Relaxed),
        counts.keys.load(Relaxed),
        cpu_ms(),
    );
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let on_eframe = args.iter().any(|a| a == "--eframe");
    let windows = args.iter().position(|a| a == "--windows");
    let windows = windows.and_then(|at| args.get(at + 1)?.parse().ok());
    let windows = windows.unwrap_or(1);
    let main_rests = args.iter().any(|a| a == "--main-rests");
    let immediate = args.iter().any(|a| a == "--immediate");

    let counts = Arc::new(Counts::default());
    let start = Instant::now();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("main"),
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        ..ve_native::native_options()
    };
    let creator: eframe::AppCreator<'_> = Box::new(move |cc| {
        let (send, items) = sync_channel(1024);
        let (ctx, sent) = (cc.egui_ctx.clone(), Arc::clone(&counts));
        let send_items = move || {
            while send.send(sent.sent.load(Relaxed)).is_ok() {
                sent.sent.fetch_add(1, Relaxed);
                ctx.request_repaint(); // as a recording or an agent's command wakes the app
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        if !main_rests {
            std::thread::spawn(send_items);
        }
        let (pop, pops) = sync_channel(16);
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            for _ in std::io::stdin().lines().map_while(Result::ok) {
                if pop.send(()).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        let reported = Arc::clone(&counts);
        std::thread::spawn(move || {
            loop {
                report(&reported, start);
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        Ok(Box::new(App {
            counts,
            items,
            windows: (1..=windows).collect(),
            popped: windows,
            pops,
            main_rests,
            hides: !on_eframe && !immediate,
        }))
    });
    if on_eframe {
        eframe::run_native("two_windows", options, creator)
    } else {
        ve_native::run_native("two_windows", options, creator)
    }
}
