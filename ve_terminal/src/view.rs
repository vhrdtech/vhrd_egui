//! The widget: size, focus, input and painter around one terminal.

use egui::{EventFilter, Id, Response, Sense, Ui, Vec2, WidgetInfo, WidgetType};
use ve_i18n::t;

use crate::fonts::Font;
use crate::input::Input;
use crate::links::{LinkUse, Links};
use crate::model::Size;
use crate::paint::{Frame, Paint};
use crate::search::SearchBar;
use crate::shared::SharedTerminal;
use crate::snapshot::{Modes, Snapshot};

/// The least time between two changes of the size, in seconds: a program draws its whole screen again after each.
const RESIZE_SECS: f64 = 0.05;

/// What a frame of the terminal gives back.
#[derive(Debug)]
pub struct TerminalAnswer {
    /// The screen's response; the keyboard goes to the program while it has focus.
    pub response: Response,
    /// Bytes for the program, in order.
    pub bytes: Vec<u8>,
    /// The new size, which the program must be told; the terminal has it already.
    pub resized: Option<Size>,
    /// The link under the pointer.
    pub link: Option<LinkUse>,
}

/// The widget around a [`SharedTerminal`]: keep it with the app's state.
#[derive(Debug)]
pub struct TerminalView {
    id: Id,
    paint: Paint,
    input: Input,
    search: SearchBar,
    /// The last snapshot, drawn again while the reader thread holds the terminal.
    shot: Option<Snapshot>,
    /// When the size last changed, in egui's time.
    resized_at: f64,
}

/// An app may keep a view on another thread, and move it between windows.
const _: () = {
    const fn is_send<T: Send>() {}
    is_send::<TerminalView>();
    is_send::<SharedTerminal>();
};

impl TerminalView {
    /// A view; `id` tells it from the app's other ones.
    #[must_use]
    pub fn new(id: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id: Id::new(("ve_terminal", id)),
            paint: Paint::default(),
            input: Input::default(),
            search: SearchBar::default(),
            shot: None,
            resized_at: f64::NEG_INFINITY,
        }
    }

    /// Gives the terminal the keyboard.
    pub fn focus(&self, ctx: &egui::Context) {
        ctx.memory_mut(|memory| memory.request_focus(self.id));
    }

    /// The modes the program set as of the last frame, for [`crate::paste_bytes`].
    #[must_use]
    pub fn modes(&self) -> Modes {
        self.shot
            .as_ref()
            .map(|shot| shot.modes)
            .unwrap_or_default()
    }

    /// Draws `terminal` into the space left in `ui`, with `links` as the names of the app's own links.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        terminal: &SharedTerminal,
        links: &dyn Links,
    ) -> TerminalAnswer {
        let font = Font::of(ui);
        let (_, rect) = ui.allocate_space(ui.available_size());
        let response = ui.interact(rect, self.id, Sense::click_and_drag());
        let resized = self.resize(ui, terminal, size_in(rect.size(), font.cell));
        let has_focus = self.keep_focus(ui, &response);
        let typed = self.input.take(ui, has_focus, self.modes());
        if typed.wants_copy
            && let Some(text) = terminal.with(|terminal| terminal.selected_text())
        {
            ui.copy_text(text);
        }
        if typed.wants_search {
            self.search.open();
        }
        match terminal.try_snapshot() {
            Some(shot) => self.shot = Some(shot),
            None => ui.request_repaint(),
        }
        if let Some(shot) = &self.shot {
            let frame = Frame {
                origin: rect.min,
                font: &font,
                has_focus,
                composing: &self.input.composing,
                links,
            };
            ui.scope(|ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(rect));
                self.paint.show(ui, shot, &frame);
            });
            response.widget_info(|| described(shot));
        }
        if self.search.is_open() {
            self.search.show(ui, terminal);
        }
        TerminalAnswer {
            response,
            bytes: typed.bytes,
            resized,
            link: None,
        }
    }

    /// Gives `terminal` the size `wanted`, at most once per [`RESIZE_SECS`].
    fn resize(&mut self, ui: &Ui, terminal: &SharedTerminal, wanted: Size) -> Option<Size> {
        let now = ui.input(|input| input.time);
        let rest = self.resized_at + RESIZE_SECS - now;
        if self.shot.as_ref().is_some_and(|shot| shot.size == wanted) {
            return None;
        }
        if rest > 0.0 {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(rest));
            return None;
        }
        self.resized_at = now;
        terminal.with(|terminal| terminal.resize(wanted));
        Some(wanted)
    }

    /// Takes the keyboard on a click and keeps Tab, the arrows and Esc for the program.
    fn keep_focus(&self, ui: &Ui, response: &Response) -> bool {
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        let filter = EventFilter {
            tab: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(self.id, filter));
        response.has_focus() && !self.search.is_open()
    }
}

/// How many cells of `cell` fit into `space`.
fn size_in(space: Vec2, cell: Vec2) -> Size {
    // `as` cuts to the range of u16, which is what a screen can have.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a float cast saturates, and no space is negative"
    )]
    let count = |space: f32, cell: f32| (space / cell).floor() as u16;
    Size {
        columns: count(space.x, cell.x),
        rows: count(space.y, cell.y),
    }
    .at_least_one()
}

/// The screen for a screen reader and for tests: its text as the value.
fn described(shot: &Snapshot) -> WidgetInfo {
    let rows: Vec<String> = shot.rows.iter().map(|row| row.text()).collect();
    WidgetInfo {
        label: Some(t!("screen")),
        current_text_value: Some(rows.join("\n").trim_end().to_owned()),
        ..WidgetInfo::new(WidgetType::Other)
    }
}
