//! ve_terminal's demo: a recorded screen with every kind of text a program draws, and on a click a shell of this PC
//! through ve_pty (TERM-6). The same as a widget that can have an OS window of its own is on the tiles page.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use egui::Ui;
use ve_basics::Repainter;
use ve_pty::{End, Pty, PtySize, Sink, Start};
use ve_terminal::{Access, Chip, Links, Report, SharedTerminal, Size, TerminalView};
use ve_theme::icons::ph;
use ve_theme::props::Segmented;

/// The recorded screen: colours, attributes, a frame of box characters, wide characters, a link of the app.
const RECORDED: &str = concat!(
    "\x1b[1mbold\x1b[0m \x1b[2mdim\x1b[0m \x1b[3mitalic\x1b[0m \x1b[4munderlined\x1b[0m \x1b[9mstruck\x1b[0m ",
    "\x1b[7minverse\x1b[0m\r\n",
    "\x1b[31mred \x1b[32mgreen \x1b[33myellow \x1b[34mblue \x1b[35mpurple \x1b[36mcyan \x1b[38;5;208morange ",
    "\x1b[38;2;120;200;255mexact\x1b[0m\r\n",
    "\x1b[41m 1 \x1b[42m 2 \x1b[43m 3 \x1b[44m 4 \x1b[45m 5 \x1b[46m 6 \x1b[0m\r\n",
    "┌──────┬──────┐ ╭────╮ ░▒▓█ ▁▂▃▄▅▆▇ ⣀⣤⣶⣿\r\n",
    "│ 3.3V │ 12mA │ │ ok │ e\u{301} n\u{303}\r\n",
    "└──────┴──────┘ ╰────╯\r\n",
    "The rail falls at demo:12/the-dip and comes back at demo:13/the-rise.\r\n",
    "See https://example.com/rail\r\n",
    "\x1b[32m>\x1b[0m ",
);

/// How many of the bytes typed on the recorded screen are shown.
const TYPED_MAX: usize = 32;

/// What the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    /// The recorded screen; what is typed is only shown below it.
    #[default]
    Recorded,
    /// A shell of this PC.
    Shell,
}

/// The demo's own links: `demo:12` has a name, `demo:13` is gone.
struct DemoLinks;

impl Links for DemoLinks {
    fn chip(&self, target: &str) -> Option<Chip> {
        let (name, is_gone) = match target {
            "12" => ("The dip", false),
            "13" => ("The rise", true),
            _ => return None,
        };
        Some(Chip {
            name: name.to_owned(),
            icon: Some(ph::CLOCK.into()),
            tooltip: format!("{name} on the rail"),
            is_gone,
            is_lit: false,
        })
    }
}

/// The waker of the window that the page is in now. The shell's thread has a clone, so it wakes the right window also
/// after the page moved to another one.
#[derive(Clone, Debug, Default)]
pub struct Waker(Arc<Mutex<Option<Repainter>>>);

impl Waker {
    /// Wakes the window of `ctx` from now on.
    pub fn turn_to(&self, ctx: &egui::Context) {
        let repainter = Repainter::new(ctx.clone());
        // One assignment: a poisoned waker is still whole.
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(repainter);
    }

    /// Asks the window for a frame.
    pub fn wake(&self) {
        let repainter = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(repainter) = &*repainter {
            repainter.repaint();
        }
    }
}

/// Feeds a program's output into the terminal and wakes the page.
struct Feed {
    terminal: SharedTerminal,
    waker: Waker,
    /// Set once the program ended: its screen then takes no keys from the app.
    has_ended: Arc<AtomicBool>,
}

impl Sink for Feed {
    fn output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let reports = self.terminal.feed(bytes).into_iter();
        let answers = reports.filter_map(|report| match report {
            Report::Answer(bytes) => Some(bytes),
            _ => None,
        });
        let answers = answers.flatten().collect();
        self.waker.wake();
        answers
    }

    fn ended(&mut self, end: End) {
        let text = format!("\r\nThe shell ended: {end:?}\r\n");
        // Text of the page's own asks nothing.
        let _none = self.terminal.feed(text.as_bytes());
        self.has_ended.store(true, Ordering::Relaxed);
        self.waker.wake();
    }
}

/// The page.
#[derive(Debug)]
pub struct Page {
    pub shown: Shown,
    recorded: SharedTerminal,
    /// The last bytes typed on the recorded screen.
    pub typed: Vec<u8>,
    view: TerminalView,
    shell: Option<(SharedTerminal, Result<Pty, String>)>,
    has_shell_ended: Arc<AtomicBool>,
    waker: Waker,
}

impl Default for Page {
    fn default() -> Self {
        Self::new("terminal-demo")
    }
}

impl Page {
    /// A page; `id` tells its terminal from others that are open.
    #[must_use]
    pub fn new(id: impl std::hash::Hash + std::fmt::Debug) -> Self {
        let access = Access {
            app_links: Some(ve_terminal::AppLinks {
                short: "demo",
                scheme: "ve-demo",
            }),
            ..Access::PROGRAM
        };
        let recorded = SharedTerminal::new(Size::CONSOLE, access);
        let _none = recorded.feed(RECORDED.as_bytes());
        Self {
            shown: Shown::default(),
            recorded,
            typed: Vec::new(),
            view: TerminalView::new(id),
            shell: None,
            has_shell_ended: Arc::default(),
            waker: Waker::default(),
        }
    }
}

/// Starts the person's shell.
fn start_shell(waker: Waker, has_ended: Arc<AtomicBool>) -> (SharedTerminal, Result<Pty, String>) {
    let terminal = SharedTerminal::new(Size::CONSOLE, Access::PROGRAM);
    let (name, other) = if cfg!(windows) {
        ("COMSPEC", "cmd.exe")
    } else {
        ("SHELL", "/bin/sh")
    };
    let program = std::env::var(name).unwrap_or_else(|_| other.to_owned());
    let size = PtySize {
        columns: Size::CONSOLE.columns,
        rows: Size::CONSOLE.rows,
    };
    let feed = Feed {
        terminal: terminal.clone(),
        waker,
        has_ended,
    };
    let pty = ve_pty::start(Start::new(program, size), feed).map_err(|e| {
        let cause = std::error::Error::source(&e);
        cause.map_or_else(|| e.to_string(), |cause| format!("{e}: {cause}"))
    });
    (terminal, pty)
}

impl Page {
    /// The page is in the window of `ctx` from now on.
    pub fn moved(&mut self, ctx: &egui::Context) {
        self.view.moved();
        self.waker.turn_to(ctx);
    }

    /// Why there is no shell, when it did not start.
    #[must_use]
    pub fn shell_error(&self) -> Option<&str> {
        match &self.shell {
            Some((_, Err(why))) => Some(why),
            _ => None,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            Segmented::new(&mut self.shown)
                .id_salt("terminal-shown")
                .item(
                    Shown::Recorded,
                    "Recorded",
                    "A recorded screen with every kind of text",
                )
                .item(
                    Shown::Shell,
                    "Shell",
                    "Starts your shell on this PC; leaving the page keeps it running",
                )
                .show(ui);
            if self.shown == Shown::Recorded {
                let typed = String::from_utf8_lossy(&self.typed)
                    .escape_debug()
                    .to_string();
                ui.weak(format!("typed: {typed}"));
            }
        });
        ui.add_space(4.0);
        match self.shown {
            Shown::Recorded => {
                self.view.set_read_only(false);
                let answer = self.view.show(ui, &self.recorded, &DemoLinks);
                if !answer.bytes.is_empty() {
                    self.typed.extend(answer.bytes);
                    let old = self.typed.len().saturating_sub(TYPED_MAX);
                    self.typed.drain(..old);
                }
            }
            Shown::Shell => self.shell(ui),
        }
    }

    fn shell(&mut self, ui: &mut Ui) {
        let (terminal, pty) = self.shell.get_or_insert_with(|| {
            self.waker.turn_to(ui.ctx());
            start_shell(self.waker.clone(), Arc::clone(&self.has_shell_ended))
        });
        let pty = match pty {
            Ok(pty) => pty,
            Err(why) => {
                ui.label(why.as_str());
                return;
            }
        };
        self.view
            .set_read_only(self.has_shell_ended.load(Ordering::Relaxed));
        let answer = self.view.show(ui, terminal, &DemoLinks);
        if let Some(Size { columns, rows }) = answer.resized {
            // An ended shell takes neither a size nor keys; its last line says so.
            pty.resize(PtySize { columns, rows }).ok();
        }
        if !answer.bytes.is_empty() {
            pty.send(&answer.bytes).ok();
        }
    }
}

impl super::Page for Page {
    fn ui(&mut self, ui: &mut Ui) {
        Page::ui(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use ve_basics::RepaintOwner;

    use super::*;

    /// A window's context, its owner, and how often it was asked for a frame.
    fn window() -> (egui::Context, RepaintOwner, Arc<AtomicUsize>) {
        let ctx = egui::Context::default();
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        ctx.set_request_repaint_callback(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let owner = RepaintOwner::new(&ctx);
        (ctx, owner, asked)
    }

    #[test]
    fn output_wakes_the_window_that_the_page_is_in() {
        let (first, _first_owner, first_asked) = window();
        let (second, _second_owner, second_asked) = window();
        let asked = || [&first_asked, &second_asked].map(|asked| asked.swap(0, Ordering::Relaxed));
        let mut page = Page::default();
        page.waker.turn_to(&first);
        // As the shell's thread has it.
        let mut feed = Feed {
            terminal: page.recorded.clone(),
            waker: page.waker.clone(),
            has_ended: Arc::default(),
        };
        asked();
        feed.output(b"one");
        let [in_first, in_second] = asked();
        assert!(in_first > 0, "the first window is woken");
        assert_eq!(in_second, 0, "the second has nothing to do with it yet");

        page.moved(&second);
        asked();
        feed.output(b"two");
        let [in_first, in_second] = asked();
        assert_eq!(in_first, 0, "the window it left sleeps on");
        assert!(in_second > 0, "the window it is in is woken");
    }
}
