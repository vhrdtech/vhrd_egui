//! The widget: size, focus, input and painter around one terminal.

use egui::{
    Color32, CursorIcon, EventFilter, Id, Key, Response, Sense, Stroke, Tooltip, Ui, UiBuilder,
    Vec2, WidgetInfo, WidgetType, vec2,
};
use ve_basics::actions::{Chord, KeyGrab, Platform, is_covered};
use ve_i18n::t;
use ve_theme::{Tip, Tokens, UiExt as _};

use crate::fonts::Font;
use crate::input::Input;
use crate::links::{Chip, LinkSpan, LinkUse, Links, Target};
use crate::model::{Report, Size, ViewFacts};
use crate::paint::{self, Frame, Paint};
use crate::pointer::{Act, Area, ChipCells, Pointer};
use crate::search::SearchBar;
use crate::select::SelectStep;
use crate::shared::SharedTerminal;
use crate::snapshot::{At, Ink, Modes, Snapshot};

/// The least time between two changes of the size, in seconds: a program draws its whole screen again after each.
const RESIZE_SECS: f64 = 0.05;
/// The least columns and rows a program is given. In less space the terminal keeps the size it has: a reflow to a few
/// columns pushes most of the scrollback out.
const LEAST: Size = Size {
    columns: 10,
    rows: 2,
};
/// The most columns and rows, for a parent that gives endless space.
const COLUMNS_MAX: u16 = 1000;
/// See [`COLUMNS_MAX`].
const ROWS_MAX: u16 = 500;

/// Ctrl+Shift with a letter, or ⌘ and Shift.
const fn shifted(key: Key) -> Chord {
    Chord {
        shift: true,
        ..Chord::command(key)
    }
}
/// The keys that stay from the app's actions while the terminal has the keyboard: all but Ctrl+Shift, and of those
/// copy, paste and search.
const GRAB: KeyGrab = KeyGrab::new(&[shifted(Key::C), shifted(Key::V), shifted(Key::F)]);
/// The same on macOS: all but ⌘, and of those copy, paste and search.
const GRAB_MAC: KeyGrab = KeyGrab::new(&[
    Chord::command(Key::C),
    shifted(Key::C),
    Chord::command(Key::V),
    shifted(Key::V),
    Chord::command(Key::F),
]);

/// What a frame of the terminal gives back.
#[derive(Debug)]
pub struct TerminalAnswer {
    /// The screen's response; the keyboard goes to the program while it has focus.
    pub response: Response,
    /// Bytes for the program, in order.
    pub bytes: Vec<u8>,
    /// The new size, which the program must be told; the terminal has it already.
    pub resized: Option<Size>,
    /// What the program said that no [`SharedTerminal::feed`] gave back, for the app; its answers are in `bytes`.
    pub reports: Vec<Report>,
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
    is_read_only: bool,
    /// The link that the button went down on: a click opens it, also when output has moved the text since.
    aimed: Option<Link>,
    /// The terminal that the fields below are about.
    shown: Option<SharedTerminal>,
    /// What the terminal was last told about its look.
    facts: Option<ViewFacts>,
    /// The last snapshot, drawn again while the reader thread holds the terminal.
    shot: Option<Snapshot>,
    /// When the size last changed, in egui's time.
    resized_at: f64,
}

/// Where a link leads and, for one of the app's own, its chip.
type Link = (Target, Option<Chip>);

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
            is_read_only: false,
            aimed: None,
            shown: None,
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

    /// Whether nothing goes to the program, such as after it ended: the screen still scrolls, selects, copies and
    /// searches, and the keys are the app's.
    pub fn set_read_only(&mut self, is_read_only: bool) {
        self.is_read_only = is_read_only;
    }

    /// The modes the program set as of the last frame, for [`crate::paste_bytes`].
    #[must_use]
    pub fn modes(&self) -> Modes {
        self.shot
            .as_ref()
            .map(|shot| shot.modes)
            .unwrap_or_default()
    }

    /// The bytes for the program when this view is not drawn in a frame, such as in a hidden tab: it hears that the
    /// keyboard went. Call it for each such frame.
    #[must_use]
    pub fn hidden(&mut self) -> Vec<u8> {
        let modes = self.modes();
        self.input.hide(modes)
    }

    /// The view is drawn in another egui context from now on, such as in another OS window with a thread of its own.
    /// Call it before the first frame there (`ve_widget::Widget::moved`).
    ///
    /// The pictures of the letters go, as they point into the last context's font atlas. So does what was timed by its
    /// clock and what was held on its keyboard and mouse; the program hears of the release and of the lost keyboard
    /// with the next frame. The place in the scrollback, the selection and the search stay.
    ///
    /// A thread that feeds the terminal wakes the last window still: the app gives it a waker of the new one.
    pub fn moved(&mut self) {
        self.paint.forget();
        self.input.moved();
        self.pointer.changed_window();
        self.aimed = None;
        self.resized_at = f64::NEG_INFINITY;
    }

    /// Draws `terminal` into the space left in `ui`, with `links` as the names of the app's own links.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        terminal: &SharedTerminal,
        links: &dyn Links,
    ) -> TerminalAnswer {
        self.turn_to(terminal);
        let font = Font::of(ui);
        let most = font.cell * vec2(f32::from(COLUMNS_MAX), f32::from(ROWS_MAX));
        let (_, rect) = ui.allocate_space(ui.available_size().min(most));
        let response = ui.interact(rect, self.id, Sense::click_and_drag());
        // What lies under a terminal differs from place to place; its text is picked to read on this ground, and
        // programs are told of it. Also under the space left beside the last whole cell.
        let ground = ui.tokens().colors.bg;
        ui.painter().rect_filled(rect, 0.0, ground);
        self.tell_facts(ui, terminal, font.cell);
        let fitting = size_in(rect.size(), font.cell);
        let resized = fitting.and_then(|size| self.resize(ui, terminal, size));
        let kept = self.shot.as_ref().map(|shot| shot.size);
        let area = Area {
            rect,
            cell: font.cell,
            size: fitting.or(kept).unwrap_or(Size::CONSOLE),
        };
        let has_focus = keep_focus(ui, &response, self.is_read_only);
        let has_keys = has_focus && !is_covered(&response);
        let mut bytes = self.keyboard(ui, terminal, has_keys);
        let (shot, now) = (self.shot.as_ref(), (area, self.modes()));
        // The snapshot is still the one that the person sees.
        let chip_at = |at| chip_at(shot?, at, links);
        let acts = self.pointer.take(ui, &response, now, chip_at);
        let clicked = self.act(acts, terminal, links, &mut bytes);
        if self.is_read_only {
            bytes.clear();
        }
        match terminal.try_snapshot() {
            Some(shot) => self.shot = Some(shot),
            None => ui.request_repaint(),
        }
        if terminal.is_updating() {
            ui.request_repaint();
        }
        let reports = late(terminal, &mut bytes);
        let is_clicked = clicked.is_some();
        let under = response
            .hover_pos()
            .filter(|_| !self.pointer.is_selecting())
            .map(|pos| area.cell(pos).0);
        let mut link = clicked;
        if let Some(shot) = &self.shot {
            link = link.or_else(|| link_at(shot, under?, links));
            let pointed = match &link {
                Some((Target::App(number), _)) => Some(number.as_str()),
                _ => None,
            };
            let frame = Frame {
                origin: rect.min,
                font: &font,
                has_focus,
                composing: &self.input.composing,
                links,
                pointed,
            };
            // Not `Ui::scope`: that takes a place under the screen, and a terminal that fills its tile overflows it.
            let mut screen = ui.new_child(UiBuilder::new().max_rect(rect));
            screen.set_clip_rect(ui.clip_rect().intersect(rect));
            self.paint.show(&mut screen, shot, &frame);
            if let Some((target @ Target::Web(_), _)) = &link {
                underline(&mut screen, shot, &frame, target);
            }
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
            reports,
            link: link.map(|(target, chip)| LinkUse {
                target,
                is_clicked: is_clicked && !chip.is_some_and(|chip| chip.is_gone),
            }),
        }
    }

    /// Forgets what holds for another terminal only, when the app shows `terminal` for the first time.
    fn turn_to(&mut self, terminal: &SharedTerminal) {
        let is_shown = |shown: &SharedTerminal| shown.is_same(terminal);
        if !self.shown.as_ref().is_some_and(is_shown) {
            self.shown = Some(terminal.clone());
            self.pointer = Pointer::default();
            self.paint.forget_links();
            self.search.forget();
            self.aimed = None;
            self.facts = None;
            self.shot = None;
            self.resized_at = f64::NEG_INFINITY;
        }
    }

    /// Does `acts`: bytes go to `bytes`, the rest to `terminal`. Gives the link that was clicked.
    fn act(
        &mut self,
        acts: Vec<Act>,
        terminal: &SharedTerminal,
        links: &dyn Links,
        bytes: &mut Vec<u8>,
    ) -> Option<Link> {
        let mut clicked = None;
        for act in acts {
            match act {
                Act::Send(more) => bytes.extend(more),
                Act::Select(step) => {
                    if let SelectStep::Start { at, .. } = step {
                        // The snapshot is still the one that the person sees.
                        let shot = self.shot.as_ref();
                        self.aimed = shot.and_then(|shot| link_at(shot, at, links));
                    }
                    terminal.with(|terminal| terminal.select(step));
                }
                Act::Aim(at) => {
                    let shot = self.shot.as_ref();
                    self.aimed = shot.and_then(|shot| link_at(shot, at, links));
                }
                Act::Scroll(rows) => terminal.with(|terminal| terminal.scroll(rows)),
                Act::Click => clicked = self.aimed.take(),
            }
        }
        clicked
    }

    /// Takes the keyboard: the bytes for the program, a copy, the search bar. Typing goes back to the newest rows.
    fn keyboard(&mut self, ui: &Ui, terminal: &SharedTerminal, has_keys: bool) -> Vec<u8> {
        let typed = self.input.take(ui, has_keys, self.modes());
        if typed.wants_copy
            && let Some(text) = terminal.with(|terminal| terminal.selected_text())
        {
            ui.copy_text(text);
        }
        if typed.wants_search {
            self.search.open();
        }
        if self.is_scrolled() && typed.is_typing && !self.is_read_only {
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
        terminal.with(|terminal| terminal.resize(wanted));
        Some(wanted)
    }
}

/// Takes the keyboard on a click and keeps the program's keys: Tab, the arrows and Esc from egui, all but a few from the
/// app's actions. A read-only screen keeps none.
fn keep_focus(ui: &Ui, response: &Response, is_read_only: bool) -> bool {
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if is_read_only {
        return response.has_focus();
    }
    let grab = match Platform::of(ui.ctx()) {
        Platform::Mac => GRAB_MAC,
        Platform::Other => GRAB,
    };
    grab.declare(response);
    let filter = EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
    response.has_focus()
}

/// Takes what the program said outside a feed: answers go to `bytes`, the rest is for the app.
fn late(terminal: &SharedTerminal, bytes: &mut Vec<u8>) -> Vec<Report> {
    let mut reports = Vec::new();
    for report in terminal.take_late() {
        match report {
            Report::Answer(answer) => bytes.extend(answer),
            other => reports.push(other),
        }
    }
    reports
}

/// The link at the cell `at` and, for one of the app's own, its chip; one the app has no chip for is plain text.
fn link_at(shot: &Snapshot, at: At, links: &dyn Links) -> Option<Link> {
    let row = shot.rows.get(usize::from(at.row))?;
    let is_under = |link: &&LinkSpan| link.columns.contains(&at.column);
    let target = row.links.iter().find(is_under)?.target.clone();
    let chip = match &target {
        Target::Web(_) => None,
        Target::App(app) => Some(links.chip(app)?),
    };
    Some((target, chip))
}

/// The cells of the chip at `at`. Only a link that the app gave out has one: whatever else a program draws or marks as
/// a link of the app is the program's own, and so are the clicks on it.
fn chip_at(shot: &Snapshot, at: At, links: &dyn Links) -> Option<ChipCells> {
    let row = shot.rows.get(usize::from(at.row))?;
    let link = row
        .links
        .iter()
        .find(|link| link.columns.contains(&at.column))?;
    let Target::App(number) = &link.target else {
        return None;
    };
    links.chip(number)?;
    Some(ChipCells::new(at.row, &link.columns))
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

/// The card of the link under the pointer: a web address whole, one of the app's by its `chip`, which a plain click
/// opens also when the program takes the mouse.
fn card(response: &Response, target: &Target, chip: Option<&Chip>, modes: Modes) {
    let how = if chip.is_some_and(|chip| chip.is_gone) {
        t!("link-gone")
    } else if chip.is_none() && modes.takes_mouse() {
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

/// How many cells of `cell` fit into `space`, within the limits; `None` when it is too small for a screen.
fn size_in(space: Vec2, cell: Vec2) -> Option<Size> {
    // `as` cuts to the range of u16, which is what a screen can have.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a float cast saturates, and no space is negative"
    )]
    let count = |space: f32, cell: f32| (space / cell).floor() as u16;
    let size = Size {
        columns: count(space.x, cell.x).min(COLUMNS_MAX),
        rows: count(space.y, cell.y).min(ROWS_MAX),
    };
    (size.columns >= LEAST.columns && size.rows >= LEAST.rows).then_some(size)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_has_a_least_and_a_most_size() {
        let cell = vec2(10.0, 20.0);
        let size = |columns, rows| Some(Size { columns, rows });
        assert_eq!(size_in(vec2(805.0, 490.0), cell), size(80, 24));
        assert_eq!(size_in(vec2(99.0, 490.0), cell), None, "too narrow");
        assert_eq!(size_in(vec2(805.0, 39.0), cell), None, "too low");
        let endless = size_in(Vec2::splat(f32::INFINITY), cell);
        assert_eq!(endless, size(COLUMNS_MAX, ROWS_MAX));
    }
}
