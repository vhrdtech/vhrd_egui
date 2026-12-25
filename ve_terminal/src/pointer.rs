//! The pointer on the screen: what goes to the program as mouse bytes, and what selects, scrolls and clicks instead
//! (TERM-4).

use std::ops::Range;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Response, Ui, Vec2};

use crate::model::Size;
use crate::mouse::{MouseAct, MouseKind};
use crate::select::{SelectBy, SelectStep};
use crate::snapshot::{At, Modes};

/// Rows per second that a drag past the edge scrolls, for each row it is past it.
const EDGE_SPEED: f32 = 10.0;
/// Most rows per second that a drag past the edge scrolls.
const EDGE_SPEED_MAX: f32 = 80.0;
/// The longest frame that counts for scrolling at the edge, in seconds, so that a stall does not jump.
const EDGE_FRAME_MAX: f32 = 0.1;

/// The screen's place and cells.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Area {
    /// The whole screen.
    pub(crate) rect: Rect,
    /// One cell.
    pub(crate) cell: Vec2,
    /// How many cells there are.
    pub(crate) size: Size,
}

impl Area {
    /// The cell nearest to `pos`, and whether `pos` is on its right half or further right.
    pub(crate) fn cell(self, pos: Pos2) -> (At, bool) {
        let place = (pos - self.rect.min) / self.cell;
        let nearest = |place: f32, count: u16| {
            // `as` cuts to the range of u16; what is left or above counts as 0.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a float cast saturates"
            )]
            let at = place.floor() as u16;
            at.min(count.saturating_sub(1))
        };
        let at = At {
            row: nearest(place.y, self.size.rows),
            column: nearest(place.x, self.size.columns),
        };
        (at, place.x - f32::from(at.column) >= 0.5)
    }

    /// How many rows `pos` is past the edge, up when positive; 0 inside.
    fn past_edge(self, pos: Pos2) -> f32 {
        let above = (self.rect.top() - pos.y).max(0.0);
        let below = (pos.y - self.rect.bottom()).max(0.0);
        (above - below) / self.cell.y
    }
}

/// What the button held on the screen does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Held {
    #[default]
    Nothing,
    /// The primary button selects; `is_click` until the pointer leaves the cell it went down on.
    Selecting { is_click: bool },
    /// The program was told that it went down, and hears the rest too.
    Program(PointerButton),
    /// The primary button went down at `at` on `chip`, and the program was not told: it hears of the press once the
    /// pointer leaves the chip.
    Chip { chip: ChipCells, at: At },
}

/// The cells of a chip in one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChipCells {
    row: u16,
    start: u16,
    end: u16,
}

impl ChipCells {
    pub(crate) fn new(row: u16, columns: &Range<u16>) -> Self {
        Self {
            row,
            start: columns.start,
            end: columns.end,
        }
    }

    fn contains(self, at: At) -> bool {
        at.row == self.row && (self.start..self.end).contains(&at.column)
    }
}

/// A press of the primary button, for counting clicks.
#[derive(Clone, Copy, Debug)]
struct Pressed {
    at: At,
    time: f64,
    count: u8,
}

/// What the mouse asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// Bytes for the program.
    Send(Vec<u8>),
    Select(SelectStep),
    /// Rows, up when positive.
    Scroll(i32),
    /// The button went down on the chip at this cell, and the program does not hear of it.
    Aim(At),
    /// A click that neither the program nor a selection took.
    Click,
}

/// What holds for the mouse in a frame.
#[derive(Clone, Copy, Debug)]
struct Now<'a> {
    area: Area,
    modes: Modes,
    /// The chips that a button went down on in this frame.
    chips: &'a [ChipCells],
    modifiers: Modifiers,
    /// Whether the pointer is on the screen and on nothing over it.
    is_over: bool,
    time: f64,
    /// The longest time between two presses of a double click, in seconds.
    double_click: f64,
}

impl Now<'_> {
    /// For a button that the program has: Shift pressed since does not take it away.
    fn without_shift(self) -> Self {
        let modifiers = Modifiers {
            shift: false,
            ..self.modifiers
        };
        Self { modifiers, ..self }
    }
}

/// The pointer over the screen, between frames.
#[derive(Debug, Default)]
pub(crate) struct Pointer {
    held: Held,
    pressed: Option<Pressed>,
    /// The cell of the last move.
    last: Option<At>,
    /// The part of a row that the wheel has turned.
    wheel: f32,
    /// The part of a row that a drag past the edge has scrolled.
    edge: f32,
}

impl Pointer {
    /// Whether a drag or a press selects.
    pub(crate) fn is_selecting(&self) -> bool {
        matches!(self.held, Held::Selecting { .. })
    }

    /// The view goes to another window, with a clock of its own. A held button stays: the next frame lets it go, and
    /// the program hears the release.
    pub(crate) fn changed_window(&mut self) {
        *self = Self {
            held: self.held,
            last: self.last,
            ..Self::default()
        };
    }

    /// Takes the mouse's events of this frame. Those the program does not take select and scroll. `chip_at` gives the
    /// chip at a cell: a plain click there is the app's, also when the program takes the mouse.
    pub(crate) fn take(
        &mut self,
        ui: &Ui,
        response: &Response,
        (area, modes): (Area, Modes),
        chip_at: impl Fn(At) -> Option<ChipCells>,
    ) -> Vec<Act> {
        // Asked for before the input is read: the app may use egui to answer, whose context is locked then.
        let pressed: Vec<At> = ui.input(|input| {
            let pressed = input.events.iter().filter_map(|event| match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => Some(area.cell(*pos).0),
                _ => None,
            });
            pressed.collect()
        });
        let chips: Vec<ChipCells> = pressed.into_iter().filter_map(chip_at).collect();
        let is_over = response.hovered() || response.is_pointer_button_down_on();
        let double_click = ui
            .ctx()
            .options(|options| options.input_options.max_double_click_delay);
        let mut acts = Vec::new();
        ui.input(|input| {
            let now = Now {
                area,
                modes,
                chips: &chips,
                modifiers: input.modifiers,
                is_over,
                time: input.time,
                double_click,
            };
            for event in &input.events {
                acts.extend(self.event(event, now));
            }
            if !input.pointer.any_down() {
                // The button came up outside the window.
                acts.extend(self.let_go(now));
            }
        });
        let latest = ui.input(|input| input.pointer.latest_pos());
        if let Some(pos) = latest.filter(|_| is_over) {
            let turned = ui.input_mut(|input| {
                // Shift turns the wheel sideways, and there is nothing sideways.
                let turned = std::mem::take(&mut input.smooth_scroll_delta);
                (turned.x + turned.y, input.modifiers)
            });
            acts.extend(self.wheel(turned, area.cell(pos).0, (area.cell.y, modes)));
        } else {
            self.wheel = 0.0;
        }
        if self.is_selecting() {
            let secs = ui.input(|input| input.stable_dt);
            if let Some(pos) = latest.filter(|pos| area.past_edge(*pos) != 0.0) {
                acts.extend(self.past_edge(pos, secs, area));
                ui.request_repaint();
            }
        }
        acts
    }

    fn event(&mut self, event: &Event, now: Now<'_>) -> Option<Act> {
        match *event {
            Event::PointerMoved(pos) => self.moved(pos, now),
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers,
            } => self.down(pos, button, Now { modifiers, ..now }),
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers,
            } => self.up(pos, button, Now { modifiers, ..now }),
            Event::PointerGone => {
                // A held button still needs the cell for its release.
                if self.held == Held::Nothing {
                    self.last = None;
                }
                None
            }
            _ => None,
        }
    }

    /// The bytes of an act for the program, when it takes it.
    fn sent(kind: MouseKind, at: At, now: Now<'_>) -> Option<Act> {
        let act = MouseAct {
            kind,
            at,
            modifiers: now.modifiers,
        };
        act.bytes(now.modes).map(Act::Send)
    }

    fn down(&mut self, pos: Pos2, button: PointerButton, now: Now<'_>) -> Option<Act> {
        if !now.is_over || !now.area.rect.contains(pos) || self.held != Held::Nothing {
            return None;
        }
        let (at, is_right_half) = now.area.cell(pos);
        self.last = Some(at);
        if let Some(sent) = Self::sent(MouseKind::Down(button), at, now) {
            let chip = now.chips.iter().find(|chip| chip.contains(at));
            if let Some(chip) = chip
                && button == PointerButton::Primary
                && now.modifiers.is_none()
            {
                self.held = Held::Chip { chip: *chip, at };
                return Some(Act::Aim(at));
            }
            self.held = Held::Program(button);
            return Some(sent);
        }
        if button != PointerButton::Primary {
            return None;
        }
        let count = match self.pressed {
            Some(before) if before.at == at && now.time - before.time <= now.double_click => {
                before.count % 3 + 1
            }
            _ => 1,
        };
        self.pressed = Some(Pressed {
            at,
            time: now.time,
            count,
        });
        let is_plain = count == 1;
        self.held = Held::Selecting { is_click: is_plain };
        let by = match count {
            _ if now.modifiers.alt => SelectBy::Block,
            1 => SelectBy::Character,
            2 => SelectBy::Word,
            _ => SelectBy::Line,
        };
        Some(Act::Select(SelectStep::Start {
            at,
            is_right_half,
            by,
        }))
    }

    fn moved(&mut self, pos: Pos2, now: Now<'_>) -> Option<Act> {
        let (at, is_right_half) = now.area.cell(pos);
        let is_same_cell = self.last == Some(at);
        let is_inside = now.area.rect.contains(pos);
        match self.held {
            Held::Selecting { is_click } => {
                self.last = Some(at);
                self.held = Held::Selecting {
                    is_click: is_click && is_same_cell && is_inside,
                };
                // A shaking hand on one cell is still a click.
                let is_drag = !is_click || !is_same_cell || !is_inside;
                is_drag.then_some(Act::Select(SelectStep::To { at, is_right_half }))
            }
            Held::Chip { chip, .. } if chip.contains(at) && is_inside => None,
            Held::Chip { at: from, .. } => {
                // No click: the program gets the drag from its start.
                let down = self.give_to_program(from, now);
                self.last = Some(at);
                let button = Some(PointerButton::Primary);
                joined(
                    down,
                    Self::sent(MouseKind::Move(button), at, now.without_shift()),
                )
            }
            Held::Program(button) if !is_same_cell => {
                self.last = Some(at);
                Self::sent(MouseKind::Move(Some(button)), at, now.without_shift())
            }
            Held::Nothing if !is_same_cell && now.is_over && is_inside => {
                self.last = Some(at);
                Self::sent(MouseKind::Move(None), at, now)
            }
            Held::Program(_) | Held::Nothing => None,
        }
    }

    fn up(&mut self, pos: Pos2, button: PointerButton, now: Now<'_>) -> Option<Act> {
        let (at, _) = now.area.cell(pos);
        match self.held {
            Held::Selecting { is_click } if button == PointerButton::Primary => {
                self.held = Held::Nothing;
                let is_there = self.last == Some(at) && now.area.rect.contains(pos);
                (is_click && is_there).then_some(Act::Click)
            }
            Held::Program(held) if held == button => {
                self.last = Some(at);
                self.let_go(now)
            }
            Held::Chip { chip, at: from } if button == PointerButton::Primary => {
                if chip.contains(at) && now.area.rect.contains(pos) {
                    self.held = Held::Nothing;
                    return Some(Act::Click);
                }
                let down = self.give_to_program(from, now);
                self.last = Some(at);
                joined(down, self.let_go(now))
            }
            _ => None,
        }
    }

    /// Tells the program of the press at `from` that was held back for a chip; it hears the rest of it too.
    fn give_to_program(&mut self, from: At, now: Now<'_>) -> Option<Act> {
        self.held = Held::Program(PointerButton::Primary);
        let down = MouseKind::Down(PointerButton::Primary);
        Self::sent(down, from, now.without_shift())
    }

    /// Ends what the held button did. The program that heard the press hears the release, at the last cell.
    fn let_go(&mut self, now: Now<'_>) -> Option<Act> {
        let Held::Program(button) = std::mem::take(&mut self.held) else {
            return None;
        };
        let at = self.last.unwrap_or_default();
        Self::sent(MouseKind::Up(button), at, now.without_shift())
    }

    /// The wheel by `points`, up when positive, in whole rows; the rest is kept.
    fn wheel(
        &mut self,
        (points, modifiers): (f32, Modifiers),
        at: At,
        (row_height, modes): (f32, Modes),
    ) -> Option<Act> {
        let rows = whole(&mut self.wheel, points / row_height)?;
        let act = MouseAct {
            kind: MouseKind::Wheel(rows),
            at,
            modifiers,
        };
        let sent = act.bytes(modes).map(Act::Send);
        Some(sent.unwrap_or(Act::Scroll(rows)))
    }

    /// A drag at `pos` past the edge, for `secs`: scrolls, and selects on to the edge.
    fn past_edge(&mut self, pos: Pos2, secs: f32, area: Area) -> Vec<Act> {
        let speed = (area.past_edge(pos) * EDGE_SPEED).clamp(-EDGE_SPEED_MAX, EDGE_SPEED_MAX);
        let Some(rows) = whole(&mut self.edge, speed * secs.min(EDGE_FRAME_MAX)) else {
            return Vec::new();
        };
        let (at, is_right_half) = area.cell(pos);
        let to = SelectStep::To { at, is_right_half };
        vec![Act::Scroll(rows), Act::Select(to)]
    }
}

/// The bytes of two acts for the program, one after the other.
fn joined(first: Option<Act>, second: Option<Act>) -> Option<Act> {
    match (first, second) {
        (Some(Act::Send(mut bytes)), Some(Act::Send(more))) => {
            bytes.extend(more);
            Some(Act::Send(bytes))
        }
        (first, second) => first.or(second),
    }
}

/// Adds `more` to `rest` and takes the whole rows out of it; `None` for none.
fn whole(rest: &mut f32, more: f32) -> Option<i32> {
    *rest += more;
    let rows = rest.trunc();
    *rest -= rows;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a float cast saturates, and the scrollback has fewer rows"
    )]
    let rows = rows as i32;
    (rows != 0).then_some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::term::TermMode;
    use egui::{pos2, vec2};

    /// A screen of 10 by 4 cells, each 10 by 20 points.
    fn now() -> Now<'static> {
        let size = Size {
            columns: 10,
            rows: 4,
        };
        Now {
            area: Area {
                rect: Rect::from_min_size(Pos2::ZERO, vec2(100.0, 80.0)),
                cell: vec2(10.0, 20.0),
                size,
            },
            modes: Modes::default(),
            chips: &[],
            modifiers: Modifiers::NONE,
            is_over: true,
            time: 0.0,
            double_click: 0.3,
        }
    }

    const PRIMARY: PointerButton = PointerButton::Primary;

    #[test]
    fn a_click_is_no_drag() {
        let mut pointer = Pointer::default();
        pointer.down(pos2(12.0, 5.0), PRIMARY, now());
        assert_eq!(pointer.moved(pos2(13.0, 6.0), now()), None);
        assert_eq!(
            pointer.up(pos2(13.0, 6.0), PRIMARY, now()),
            Some(Act::Click)
        );
    }

    #[test]
    fn a_drag_selects_and_is_no_click() {
        let mut pointer = Pointer::default();
        pointer.down(pos2(12.0, 5.0), PRIMARY, now());
        let to = SelectStep::To {
            at: At { row: 1, column: 3 },
            is_right_half: true,
        };
        assert_eq!(
            pointer.moved(pos2(38.0, 25.0), now()),
            Some(Act::Select(to))
        );
        assert_eq!(pointer.up(pos2(38.0, 25.0), PRIMARY, now()), None);
    }

    #[test]
    fn a_drag_past_the_edge_from_the_last_row_is_no_click() {
        for y in [95.0_f32, -15.0] {
            let mut pointer = Pointer::default();
            pointer.down(pos2(12.0, y.clamp(5.0, 75.0)), PRIMARY, now());
            let act = pointer.moved(pos2(12.0, y), now());
            assert!(matches!(act, Some(Act::Select(_))), "{act:?}");
            assert_eq!(pointer.up(pos2(12.0, y), PRIMARY, now()), None);
        }
    }

    #[test]
    fn a_release_outside_the_window_still_reaches_the_program() {
        let taking = Now {
            modes: Modes(TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE),
            ..now()
        };
        let mut pointer = Pointer::default();
        pointer.down(pos2(12.0, 25.0), PRIMARY, taking);
        pointer.event(&Event::PointerGone, taking);
        let release = Act::Send(b"\x1b[<0;2;2m".to_vec());
        assert_eq!(pointer.let_go(taking), Some(release));
        assert_eq!(pointer.let_go(taking), None, "only once");
    }

    #[test]
    fn quick_clicks_take_a_word_then_a_line_and_start_again() {
        let mut pointer = Pointer::default();
        let pos = pos2(12.0, 5.0);
        let mut by = Vec::new();
        for time in [0.0, 0.1, 0.2, 0.3, 5.0] {
            let now = Now { time, ..now() };
            if let Some(Act::Select(SelectStep::Start { by: one, .. })) =
                pointer.down(pos, PRIMARY, now)
            {
                by.push(one);
            }
            pointer.up(pos, PRIMARY, now);
        }
        let expected = [
            SelectBy::Character,
            SelectBy::Word,
            SelectBy::Line,
            SelectBy::Character,
            SelectBy::Character,
        ];
        assert_eq!(by, expected);
    }

    #[test]
    fn a_program_with_the_mouse_gets_the_press_and_the_release_and_shift_selects() {
        let taking = Now {
            modes: Modes(TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE),
            ..now()
        };
        let mut pointer = Pointer::default();
        let pos = pos2(12.0, 25.0);
        let sent = |bytes: &[u8]| Some(Act::Send(bytes.to_vec()));
        assert_eq!(pointer.down(pos, PRIMARY, taking), sent(b"\x1b[<0;2;2M"));
        assert_eq!(pointer.up(pos, PRIMARY, taking), sent(b"\x1b[<0;2;2m"));
        let shifted = Now {
            modifiers: Modifiers::SHIFT,
            ..taking
        };
        let act = pointer.down(pos, PRIMARY, shifted);
        assert!(matches!(act, Some(Act::Select(_))), "{act:?}");
    }

    /// A program that takes the mouse with `mode`, and a chip over the cells 2 to 5 of the second row.
    fn on_chip(mode: TermMode) -> Now<'static> {
        const CHIP: ChipCells = ChipCells {
            row: 1,
            start: 2,
            end: 6,
        };
        Now {
            modes: Modes(mode | TermMode::SGR_MOUSE),
            chips: &[CHIP],
            ..now()
        }
    }

    fn sent(bytes: &[u8]) -> Option<Act> {
        Some(Act::Send(bytes.to_vec()))
    }

    #[test]
    fn a_plain_click_on_a_chip_is_kept_from_a_program_with_the_mouse() {
        let taking = on_chip(TermMode::MOUSE_REPORT_CLICK);
        let mut pointer = Pointer::default();
        let at = At { row: 1, column: 3 };
        let act = pointer.down(pos2(32.0, 25.0), PRIMARY, taking);
        assert_eq!(act, Some(Act::Aim(at)));
        // Another cell of the same chip.
        assert_eq!(pointer.moved(pos2(48.0, 25.0), taking), None);
        let act = pointer.up(pos2(48.0, 25.0), PRIMARY, taking);
        assert_eq!(act, Some(Act::Click));
        assert_eq!(pointer.let_go(taking), None, "nothing is held");
    }

    #[test]
    fn other_buttons_and_keys_on_a_chip_go_to_the_program() {
        let taking = on_chip(TermMode::MOUSE_REPORT_CLICK);
        let pos = pos2(32.0, 25.0);
        let act = Pointer::default().down(pos, PointerButton::Secondary, taking);
        assert_eq!(act, sent(b"\x1b[<2;4;2M"));
        let with_ctrl = Now {
            modifiers: Modifiers::CTRL,
            ..taking
        };
        let act = Pointer::default().down(pos, PRIMARY, with_ctrl);
        assert_eq!(act, sent(b"\x1b[<16;4;2M"));
    }

    #[test]
    fn a_drag_off_a_chip_reaches_the_program_from_its_start() {
        let taking = on_chip(TermMode::MOUSE_DRAG);
        let mut pointer = Pointer::default();
        pointer.down(pos2(32.0, 25.0), PRIMARY, taking);
        let there = pos2(82.0, 25.0);
        let act = pointer.moved(there, taking);
        assert_eq!(act, sent(b"\x1b[<0;4;2M\x1b[<32;9;2M"));
        let act = pointer.up(there, PRIMARY, taking);
        assert_eq!(act, sent(b"\x1b[<0;9;2m"));
    }

    #[test]
    fn a_release_off_a_chip_is_a_press_and_a_release_for_the_program() {
        let taking = on_chip(TermMode::MOUSE_REPORT_CLICK);
        let mut pointer = Pointer::default();
        pointer.down(pos2(32.0, 25.0), PRIMARY, taking);
        let act = pointer.up(pos2(82.0, 25.0), PRIMARY, taking);
        assert_eq!(act, sent(b"\x1b[<0;4;2M\x1b[<0;9;2m"));
    }

    #[test]
    fn shift_during_a_drag_leaves_it_with_the_program() {
        let taking = Now {
            modes: Modes(TermMode::MOUSE_DRAG | TermMode::SGR_MOUSE),
            ..now()
        };
        let shifted = Now {
            modifiers: Modifiers::SHIFT,
            ..taking
        };
        let mut pointer = Pointer::default();
        pointer.down(pos2(12.0, 25.0), PRIMARY, taking);
        let sent = |bytes: &[u8]| Some(Act::Send(bytes.to_vec()));
        let there = pos2(32.0, 25.0);
        assert_eq!(pointer.moved(there, shifted), sent(b"\x1b[<32;4;2M"));
        assert_eq!(pointer.up(there, PRIMARY, shifted), sent(b"\x1b[<0;4;2m"));
    }

    #[test]
    fn a_wheel_turns_whole_rows_and_keeps_the_rest() {
        let mut pointer = Pointer::default();
        let mut turn = |points| {
            let turned = (points, Modifiers::NONE);
            pointer.wheel(turned, At::default(), (20.0, Modes::default()))
        };
        assert_eq!(turn(15.0), None);
        assert_eq!(turn(15.0), Some(Act::Scroll(1)));
        assert_eq!(turn(-50.0), Some(Act::Scroll(-2)));
    }

    #[test]
    fn a_drag_past_the_edge_scrolls_faster_further_out() {
        let area = now().area;
        let rows = |y: f32| {
            let acts = Pointer::default().past_edge(pos2(5.0, y), 0.1, area);
            match acts.first() {
                Some(Act::Scroll(rows)) => *rows,
                _ => 0,
            }
        };
        assert_eq!([rows(-20.0), rows(-60.0)], [1, 3]);
        assert_eq!(rows(120.0), -2);
    }

    #[test]
    fn a_place_outside_is_its_nearest_cell() {
        let area = now().area;
        let last = At { row: 3, column: 9 };
        assert_eq!(area.cell(pos2(500.0, 500.0)), (last, true));
        assert_eq!(area.cell(pos2(-5.0, -5.0)), (At::default(), false));
    }
}
