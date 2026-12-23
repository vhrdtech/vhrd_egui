//! `--shell`: a `ve_app::Shell` with a pad in the main window and a slow one in another OS window (WID-24).
//!
//! In the lines on stdout `main` counts the passes of the pad in the main window, `other` those of the slow one, `typed`
//! those of the pads opened beside it, and `keys` is how many pads the shell knows. A line on stdin opens a pad beside
//! the slow one.

use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ve_app::prelude::*;
use ve_app::{At, Layout, Side};
use ve_native::{WindowApp, WindowCx, WindowFrame, WindowKey};

use crate::Counts;

/// The pads are made from their saved form too, which has no counts.
static COUNTS: OnceLock<Arc<Counts>> = OnceLock::new();

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Role {
    Near,
    Slow { millis: u64 },
    New,
}

#[derive(Serialize, Deserialize)]
struct Pad(Role);

#[typetag::serde]
impl Widget for Pad {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Pad"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, _id: Id) {
        if let Some(counts) = COUNTS.get() {
            let passes = match self.0 {
                Role::Near => &counts.main,
                Role::Slow { .. } => &counts.other,
                Role::New => &counts.typed,
            };
            passes.fetch_add(1, Relaxed);
        }
        if let Role::Slow { millis } = self.0 {
            std::thread::sleep(Duration::from_millis(millis));
        }
        ui.label("a pad");
        ui.ctx().request_repaint();
    }
}

struct Main {
    shell: Shell,
    counts: Arc<Counts>,
    asks: Receiver<()>,
    /// The slow pad is in the second window.
    is_apart: bool,
}

impl Main {
    /// Moves the slow pad into the second window, once the first frame has made the page.
    fn send_away(&mut self) -> Result<(), ve_app::ArrangementError> {
        let mut arrangement = self.shell.arrangement()?;
        let slot = "/desks///widgets/slots/1/frame/placement/viewport";
        if let Some(viewport) = arrangement.pointer_mut(slot) {
            *viewport = 1.into();
            self.shell.arrange(arrangement)?;
            self.is_apart = true;
        }
        Ok(())
    }
}

fn is_slow(widget: &dyn Widget) -> bool {
    let slow = |v: serde_json::Value| v.to_string().contains("Slow");
    serde_json::to_value(widget).is_ok_and(slow)
}

impl WindowApp for Main {
    fn logic(&mut self, ctx: &egui::Context, window: &mut WindowFrame<'_>) {
        WindowApp::logic(&mut self.shell, ctx, window);
        if !self.is_apart && self.send_away().is_err() {
            eprintln!("the slow pad stays in the main window");
        }
        for () in self.asks.try_iter() {
            let at = At::Side(Side::Right, 0.5);
            let opened = self
                .shell
                .open_widget_at(Box::new(Pad(Role::New)), is_slow, at);
            if opened.is_err() {
                eprintln!("no tile of the slow pad");
            }
        }
        let known = self.shell.widgets().count() as u64;
        self.counts.keys.store(known, Relaxed);
        self.counts.logic.fetch_add(1, Relaxed);
    }

    fn ui(&mut self, ui: &mut Ui, window: &mut WindowFrame<'_>) {
        WindowApp::ui(&mut self.shell, ui, window);
    }
}

/// Makes the main window's app; the slow pad's ui takes `slow`.
pub(crate) fn make(
    cx: &WindowCx<'_>,
    slow: Duration,
    counts: Arc<Counts>,
) -> Result<Box<dyn WindowApp>, Box<dyn std::error::Error + Send + Sync>> {
    COUNTS.get_or_init(|| Arc::clone(&counts));
    let millis = u64::try_from(slow.as_millis())?;
    let options = ShellOptions::new("main", ve_basics::build_info!()).default_layout(move || {
        let pads = [Role::Near, Role::Slow { millis }];
        Layout::Horizontal(pads.map(|r| (1.0, Layout::Widget(Box::new(Pad(r))))).into())
    });
    let shell = Shell::in_window(cx, Context::new(Box::new(())), options);
    let (ask, asks) = sync_channel(16);
    let main = cx.windows.handle(WindowKey::MAIN);
    std::thread::spawn(move || {
        for _ in std::io::stdin().lines().map_while(Result::ok) {
            if ask.send(()).is_err() {
                return;
            }
            main.wake();
        }
    });
    Ok(Box::new(Main {
        shell,
        counts,
        asks,
        is_apart: false,
    }))
}
