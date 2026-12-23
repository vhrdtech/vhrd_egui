//! The widget: size, focus, input and painter around one terminal.

use egui::{
    Color32, CursorIcon, Event, EventFilter, Id, Response, Sense, Stroke, Tooltip, Ui, Vec2,
    WidgetInfo, WidgetType,
};
use ve_i18n::t;
use ve_theme::{Tip, Tokens, UiExt as _};

use crate::fonts::Font;
use crate::input::Input;
use crate::links::{Chip, LinkSpan, LinkUse, Links, Target};
use crate::model::{Size, ViewFacts};
use crate::paint::{self, Frame, Paint};
use crate::pointer::{Act, Area, Pointer};
use crate::search::SearchBar;
use crate::shared::SharedTerminal;
use crate::snapshot::{At, Ink, Modes, Snapshot};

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
    pointer: Pointer,
    /// What the terminal was last told about its look.
    facts: Option<ViewFacts>,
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
            pointer: Pointer::default(),
            facts: None,
            shot: None,
            resized_at: f64::NEG_INFINITY,
        }
    }

    /// Gives the terminal the keyboard.
    pub fn focus(&self, ctx: &egui::Context) {
        ctx.memory_mut(|memory| memory.request_focus(self.id));
    }

    /// Opens the search bar, as Ctrl+Shift+F does: for a button of the app.
    pub fn open_search(&mut self) {
        self.search.open();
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
        let area = Area {
            rect,
            cell: font.cell,
            size: size_in(rect.size(), font.cell),
        };
        self.tell_facts(ui, terminal, font.cell);
        let resized = self.resize(ui, terminal, area.size);
        let has_focus = keep_focus(ui, &response);
        let mut bytes = self.keyboard(ui, terminal, has_focus);
        let acts = self.pointer.take(ui, &response, area, self.modes());
        let clicked = apply(acts, terminal, &mut bytes);
        match terminal.try_snapshot() {
            Some(shot) => self.shot = Some(shot),
            None => ui.request_repaint(),
        }
        if terminal.is_updating() {
            ui.request_repaint();
        }
        let at = match clicked {
            Some(at) => Some(at),
            None if self.pointer.is_selecting() => None,
            None => response.hover_pos().map(|pos| area.cell(pos).0),
        };
        let frame = Frame {
            origin: rect.min,
            font: &font,
            has_focus,
            composing: &self.input.composing,
            links,
        };
        let mut link = None;
        if let Some(shot) = &self.shot {
            link = at.and_then(|at| link_at(shot, at, links));
            ui.scope(|ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(rect));
                self.paint.show(ui, shot, &frame);
                if let Some((target, _)) = &link {
                    underline(ui, shot, &frame, target);
                }
            });
            if let Some((target, chip)) = &link {
                card(&response, target, chip.as_ref(), shot.modes);
            }
            point(ui, shot.modes, link.is_some(), &response);
            response.widget_info(|| described(shot));
        }
        if self.search.is_open() {
            self.search.show(ui, terminal, (rect, self.id));
        }
        TerminalAnswer {
            response,
            bytes,
            resized,
            link: link.map(|(target, chip)| LinkUse {
                target,
                is_clicked: clicked.is_some() && !chip.is_some_and(|chip| chip.is_gone),
            }),
        }
    }

    /// Takes the keyboard: the bytes for the program, a copy, the search bar. Typing goes back to the newest rows.
    fn keyboard(&mut self, ui: &Ui, terminal: &SharedTerminal, has_focus: bool) -> Vec<u8> {
        let typed = self.input.take(ui, has_focus, self.modes());
        if typed.wants_copy
            && let Some(text) = terminal.with(|terminal| terminal.selected_text())
        {
            ui.copy_text(text);
        }
        if typed.wants_search {
            self.search.open();
        }
        // Bytes also come without a key: the program may hear that the keyboard came or went.
        if self.is_scrolled() && !typed.bytes.is_empty() && has_typed(ui) {
            terminal.with(|terminal| terminal.scroll_to_end());
        }
        typed.bytes
    }

    /// Whether the view is up in the scrollback.
    fn is_scrolled(&self) -> bool {
        self.shot
            .as_ref()
            .is_some_and(|shot| shot.scrolled.back > 0)
    }

    /// Tells `terminal` its colours and the size of a `cell` when they changed, for programs that ask.
    fn tell_facts(&mut self, ui: &mut Ui, terminal: &SharedTerminal, cell: Vec2) {
        let facts = facts(&ui.tokens(), cell * ui.pixels_per_point());
        if self.facts != Some(facts) {
            self.facts = Some(facts);
            terminal.with(|terminal| terminal.set_view_facts(facts));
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
        let facts = self.facts;
        terminal.with(|terminal| {
            terminal.resize(wanted);
            // An app may show another terminal in this view: that one comes with a size of its own.
            if let Some(facts) = facts {
                terminal.set_view_facts(facts);
            }
        });
        Some(wanted)
    }
}

/// Takes the keyboard on a click and keeps Tab, the arrows and Esc for the program.
fn keep_focus(ui: &Ui, response: &Response) -> bool {
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let filter = EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
    response.has_focus()
}

/// Whether the person pressed a key or pasted in this frame.
fn has_typed(ui: &Ui) -> bool {
    let is_typed = |event: &Event| {
        matches!(
            event,
            Event::Text(_) | Event::Paste(_) | Event::Ime(_) | Event::Key { pressed: true, .. }
        )
    };
    ui.input(|input| input.events.iter().any(is_typed))
}

/// Does `acts`: bytes go to `bytes`, the rest to `terminal`. Gives the cell of a click.
fn apply(acts: Vec<Act>, terminal: &SharedTerminal, bytes: &mut Vec<u8>) -> Option<At> {
    let mut clicked = None;
    for act in acts {
        match act {
            Act::Send(more) => bytes.extend(more),
            Act::Select(step) => terminal.with(|terminal| terminal.select(step)),
            Act::Scroll(rows) => terminal.with(|terminal| terminal.scroll(rows)),
            Act::Click(at) => clicked = Some(at),
        }
    }
    clicked
}

/// The link at the cell `at` and, for one of the app's own, its chip; one the app has no chip for is plain text.
fn link_at(shot: &Snapshot, at: At, links: &dyn Links) -> Option<(Target, Option<Chip>)> {
    let row = shot.rows.get(usize::from(at.row))?;
    let is_under = |link: &&LinkSpan| link.columns.contains(&at.column);
    let target = row.links.iter().find(is_under)?.target.clone();
    let chip = match &target {
        Target::Web(_) => None,
        Target::App(app) => Some(links.chip(app)?),
    };
    Some((target, chip))
}

/// The pointer's shape over the screen.
fn point(ui: &Ui, modes: Modes, has_link: bool, response: &Response) {
    if !response.hovered() {
        return;
    }
    if has_link {
        ui.set_cursor_icon(CursorIcon::PointingHand);
    } else if !modes.takes_mouse() {
        ui.set_cursor_icon(CursorIcon::Text);
    }
}

/// A line under every place on the screen that leads to `target`: all rows of a wrapped address.
fn underline(ui: &mut Ui, shot: &Snapshot, frame: &Frame<'_>, target: &Target) {
    let tokens = ui.tokens();
    let line = Stroke::new(1.0, tokens.colors.accent);
    for (row, cells) in (0u16..).zip(&shot.rows) {
        for link in cells.links.iter().filter(|link| link.target == *target) {
            let last = link.columns.end.saturating_sub(1);
            let [first, last] =
                [link.columns.start, last].map(|column| frame.cell(At { row, column }, 1));
            ui.painter()
                .line_segment([first.left_bottom(), last.right_bottom()], line);
        }
    }
}

/// The card of the link under the pointer: a web address whole, one of the app's by its `chip`.
fn card(response: &Response, target: &Target, chip: Option<&Chip>, modes: Modes) {
    let how = if chip.is_some_and(|chip| chip.is_gone) {
        t!("link-gone")
    } else if modes.takes_mouse() {
        t!("link-shift")
    } else {
        t!("link-click")
    };
    let tip = match (target, chip) {
        (_, Some(chip)) => Tip::new(chip.name.as_str()).text(chip.tooltip.as_str()),
        (Target::Web(address) | Target::App(address), None) => {
            Tip::new(t!("link-web")).text(address.as_str())
        }
    };
    Tooltip::for_enabled(response)
        .at_pointer()
        .show(|ui| tip.foot(Some(how)).ui(ui));
}

/// The look of the screen in the theme of `tokens`, with a `cell` in physical pixels.
fn facts(tokens: &Tokens, cell: Vec2) -> ViewFacts {
    let rgb = |color: Color32| [color.r(), color.g(), color.b()];
    let ansi = |index: u8| paint::color(Ink::Ansi(index), tokens).unwrap_or(tokens.colors.text);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a float cast saturates, and no cell is negative"
    )]
    let pixels = |points: f32| points.round() as u16;
    ViewFacts {
        text: rgb(tokens.colors.text),
        ground: rgb(tokens.colors.bg),
        cursor: rgb(tokens.colors.accent),
        ansi: std::array::from_fn(|index| {
            u8::try_from(index).map_or([0; 3], |index| rgb(ansi(index)))
        }),
        cell_px: [pixels(cell.x), pixels(cell.y)],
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
