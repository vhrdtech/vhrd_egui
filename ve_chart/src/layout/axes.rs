//! The axes of a pane whose axes stand at a right angle: lines that leave the plot and end in an arrowhead, the
//! ruler's ticks, the numbers, and the names level at the arrowheads.

use super::notes::split;
use super::{
    ABOVE, BAR, COLOURS, Canvas, FAR_SIDE, LONG_NUMBER, NUMBER_DROP, NUMBER_GAP, Sheet, State, X,
    Y, axis_of, has_first, has_numbers, heat_of, row, second_across, second_up,
};
use super::{ACROSS, RIGHT, UP};
use crate::chart::{Axis, Chart, Dash, LineAtZero};
use crate::place::{Place, Rect};
use crate::scale::{Placed, Scale, Span, TimeOrigin};
use crate::scene::{Edge, Form, Ink, LeftOut, Part, Run, Stroke, Text};
use crate::text::Measure;
use crate::ticks::{Ticks, Weight};
use crate::view::AxisSide;

/// How far an arrowhead's tip is beyond the plot, in points.
const REACH: f32 = 13.0;
/// How large a small picture has its arrowheads.
const SMALL: f32 = 0.75;
/// A picture narrower or lower than this is small, in points.
const SMALL_SIZE: [f32; 2] = [260.0, 150.0];
/// Half of an arrowhead: its tip, its far corner, and where its back meets the line, from the tip along and across.
const HEAD: [[f32; 2]; 3] = [[0.0, 0.0], [9.0, 3.4], [6.6, 0.0]];
/// How far under the tip a line ends, so that its end is inside the head.
const HEAD_LINE: f32 = 5.0;
/// The width of an axis' line in points, and in a small picture.
const LINE: [f32; 2] = [1.25, 1.0];
/// The room between an arrowhead and a text beside it, and between two texts of a row, in points.
const NAME_GAP: f32 = 9.0;
/// The room between an arrowhead and a number that makes room for it, in points.
const HEAD_GAP: f32 = 4.0;
/// How much of [`ve_ruler::ladder::tick_len`] a tick is long here, where the numbers stand close by.
const TICK: f32 = 0.4;
/// From this length by the ruler's rule a tick is a main one.
const TICK_MAIN: f32 = 9.0;
/// The most of the width that a name takes in the row of the numbers across.
const NAME_SHARE: f32 = 0.6;
/// The fewest characters of a cut name, its ellipsis and unit aside.
const NAME_MIN: usize = 3;
/// The most lines of a name in print, and the least size beside the font's before it breaks into them.
const NAME_LINES_MAX: usize = 4;
const NAME_SIZE_MIN: f32 = 0.8;
/// From this share of the longer side the shorter one is a similar amount, and to this one it stays so.
const SIMILAR: [f64; 2] = [0.5, 0.4];

/// What happens to the name of an axis that is longer than its room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum NameFit {
    /// Its end is cut, its unit stays: for a screen, where a tooltip has the whole.
    #[default]
    Cut,
    /// It gets smaller, then it breaks into lines: for print.
    Whole,
}

/// Room that a caller wants beside the names of the axes, in points: a mark before one, a sign of its menu after it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct NameRoom {
    /// Before the name of an axis up, at the left.
    pub before_left: f32,
    /// Before the name of an axis at the right.
    pub before_right: f32,
    /// After every name.
    pub after: f32,
    /// At the place of an axis at the right, where there is none: for an offer to add one.
    pub free_right: f32,
}

/// Which axis of a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AxisPart {
    /// An axis with values of its own.
    Axis(AxisSide),
    /// The second axis computed from that one, on the other side of the pane.
    Second(AxisSide),
    /// The bar of the colours.
    Colours,
}

/// Where the parts of an axis are.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct AxisPlace {
    /// Its pane.
    pub pane: usize,
    /// Which axis it is.
    pub of: AxisPart,
    /// Its name with the room of [`NameRoom`] about it; `None` where the picture is too small for it.
    pub name: Option<Rect>,
    /// Where its numbers stand.
    pub numbers: Rect,
    /// The whole name with its unit, for [`crate::Scene::text`].
    pub whole: Run,
    /// Whether the name is drawn shorter than it is, or not at all.
    pub is_cut: bool,
    /// Whether there is no axis, only the room of [`NameRoom::free_right`].
    pub is_free: bool,
}

/// The rows of a pane's names beside those that every pane has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct NameRows {
    /// The lines of the names over the pane after the first.
    pub(super) above: u8,
    /// The lines of the name across that have rows of their own.
    pub(super) below: u8,
}

/// How a name fits.
struct Fitted {
    size: f32,
    width: f32,
    /// The lines in the text, a line break between two.
    lines: usize,
    is_cut: bool,
    has_full_size: bool,
}

impl Fitted {
    /// Whether it is written as it is.
    fn is_whole(&self) -> bool {
        self.has_full_size && self.lines == 1 && !self.is_cut
    }
}

/// Where a name wants to stand: its near end, and whether that is its right one.
#[derive(Clone, Copy)]
struct Seat {
    x: f32,
    is_right: bool,
    before: f32,
    room: f32,
}

/// The names over a pane: at the left, at the right, over the bar of colours. Each with its seat, title and unit.
type Heads<'a> = [Option<(Seat, AxisPart, &'a str, &'a str)>; 3];

/// Whether a picture is small, and its axes with it.
fn is_small(canvas: &Canvas<'_>) -> bool {
    canvas.size[0] < SMALL_SIZE[0] || canvas.size[1] < SMALL_SIZE[1]
}

/// How far the arrowheads reach beyond the plot.
fn reach(canvas: &Canvas<'_>) -> f32 {
    REACH * if is_small(canvas) { SMALL } else { 1.0 }
}

/// Whether a scale gives its axis across a second row, which says what the numbers have in common.
fn has_groups(axis: &Axis) -> bool {
    matches!(axis.scale, Scale::Time(TimeOrigin::Calendar { .. }))
}

/// Whether an axis has a direction to point to: names stand in no order of size.
fn has_head(chart: &Chart, at: usize, i: usize) -> bool {
    has_numbers(chart, at, i) && axis_of(chart, at, i).is_some_and(|a| a.scale != Scale::Names)
}

/// Whether values grow to the right and down on screen.
fn grows(placed: &Placed) -> bool {
    let [lo, hi] = placed.ends();
    hi > lo
}

/// As [`grows`], for the ticks of a second axis.
fn ticks_grow(ticks: &Ticks) -> bool {
    let list = ticks.list();
    list.first()
        .zip(list.last())
        .is_none_or(|(a, b)| a.at <= b.at)
}

/// The room over and under a pane for its names and numbers.
pub(super) fn bands(chart: &Chart, at: usize, state: &State, canvas: &Canvas<'_>) -> [f32; 2] {
    let row = row(canvas);
    let has_heat = heat_of(&chart.panes[at]).is_some();
    let lines = 1.0 + f32::from(state.names.above);
    let Some(axis) = axis_of(chart, at, ACROSS) else {
        return [if has_heat { lines * row + 1.0 } else { 0.0 }, 0.0];
    };
    let second = if axis.second.is_some() && has_first(chart, at) {
        row + NUMBER_DROP
    } else {
        0.0
    };
    let below = if has_numbers(chart, at, ACROSS) {
        let groups = f32::from(u8::from(has_groups(axis)));
        // names that stand for the values of an axis leave no room for its own
        let own = u8::from(axis.scale == Scale::Names && !axis.title.is_empty());
        NUMBER_DROP + row * (1.0 + groups + f32::from(own.max(state.names.below)))
    } else {
        0.0
    };
    [lines * row + 1.0 + second, below]
}

/// Whether the line of the other axis stands at the 0 of `axis`, which shows `part` of `whole`.
pub(super) fn is_at_zero(axis: &Axis, i: usize, spans: [Option<Span>; 2], was: bool) -> bool {
    let [Some(part), Some(whole)] = spans else {
        return false;
    };
    if matches!(axis.scale, Scale::Names)
        || has_groups(axis)
        || !(part.lo() < 0.0 && part.hi() > 0.0)
    {
        return false;
    }
    match axis.line_at_zero {
        LineAtZero::On => true,
        LineAtZero::Off => false,
        LineAtZero::Auto => {
            let (low, high) = (-whole.lo(), whole.hi());
            let share = low.min(high) / low.max(high);
            i == UP && share >= SIMILAR[usize::from(was)]
        }
    }
}

/// The room that the numbers at a side need: those that a line across passes stand further out.
pub(super) fn gutter(ticks: &Ticks, canvas: &Canvas<'_>, crossed: &[f32]) -> f32 {
    let long = canvas.measure.width(LONG_NUMBER, canvas.font) + NUMBER_GAP;
    let list = ticks.list().iter().filter(|t| ticks.number(t).is_some());
    list.map(|t| ticks.width(t) + number_gap(ticks.middle(t), canvas, crossed))
        .fold(long, f32::max)
}

/// The room between an axis up and its number at `along`.
fn number_gap(along: f32, canvas: &Canvas<'_>, crossed: &[f32]) -> f32 {
    let is_crossed = crossed
        .iter()
        .any(|y| (y - along).abs() < canvas.font * 0.75);
    if is_crossed {
        reach(canvas) + HEAD_GAP
    } else {
        NUMBER_GAP
    }
}

/// The room beyond a side that an arrowhead across needs, where nothing else stands there.
pub(super) fn head_room(canvas: &Canvas<'_>) -> f32 {
    (reach(canvas) + 1.0 - super::notes::pad(canvas)).max(0.0)
}

/// The room between the plot and the bar of the colours.
pub(super) fn bar_gap(canvas: &Canvas<'_>) -> f32 {
    reach(canvas) + HEAD_GAP
}

/// Where the lines across meet the sides of a pane with an arrowhead beyond: at the left and at the right.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Crossed {
    sides: [[f32; 2]; 2],
    counts: [usize; 2],
}

impl Crossed {
    pub(super) fn of(
        chart: &Chart,
        at: usize,
        state: &State,
        (rect, place): (&Rect, &Place),
    ) -> Self {
        let mut crossed = Self::default();
        let Place::Xy { x, y, .. } = place else {
            return crossed;
        };
        let mut add = |to_right: bool, y: f32| {
            let side = usize::from(to_right);
            crossed.sides[side][crossed.counts[side]] = y;
            crossed.counts[side] += 1;
        };
        if has_head(chart, at, ACROSS) {
            add(grows(x), level(y, state.at_zero[1], rect.max[1]));
        }
        if has_first(chart, at) && axis_of(chart, at, ACROSS).is_some_and(|a| a.second.is_some()) {
            add(ticks_grow(&state.ticks[ABOVE]), rect.min[1]);
        }
        crossed
    }

    pub(super) fn at(&self, side: usize) -> &[f32] {
        &self.sides[side][..self.counts[side]]
    }
}

/// Where a line stands: at the 0 of the axis it crosses, or at the edge.
fn level(placed: &Placed, at_zero: bool, edge: f32) -> f32 {
    let zero = if at_zero { placed.px(0.0) } else { None };
    zero.map_or(edge, |z| z as f32)
}

/// How far the numbers across keep from the sides, where an arrow up or down passes their row.
pub(super) fn passed(chart: &Chart, at: usize, place: &Place, row: Edge) -> [bool; 2] {
    let Place::Xy { y, right, .. } = place else {
        return [false; 2];
    };
    let is_down = row == Edge::Below;
    let own = has_head(chart, at, UP) && grows(y) == is_down;
    let right = match right {
        Some(right) => grows(right) == is_down,
        None => second_up(chart, at, y).is_some() && grows(y) == is_down,
    };
    [own, right]
}

/// Between which points the numbers of a row stay whose arrows `passed` leave the plot at `ends`.
pub(super) fn within(room: [f32; 2], ends: [f32; 2], passed: [bool; 2]) -> [f32; 2] {
    const CLEAR: f32 = HEAD[1][1] + 3.0;
    [
        if passed[0] { ends[0] + CLEAR } else { room[0] },
        if passed[1] { ends[1] - CLEAR } else { room[1] },
    ]
}

/// Makes the name `title, unit` in `out`, as short as `room` wants it.
fn fit(
    out: &mut String,
    (title, unit): (&str, &str),
    room: f32,
    canvas: &Canvas<'_>,
) -> Option<Fitted> {
    let (measure, font) = (canvas.measure, canvas.font);
    write_name(out, title, "", unit);
    let width = measure.width(out, font);
    if out.is_empty() {
        return None;
    }
    let whole = Fitted {
        size: font,
        width,
        lines: 1,
        is_cut: false,
        has_full_size: true,
    };
    if width <= room {
        return Some(whole);
    }
    match canvas.name_fit {
        NameFit::Cut => cut(out, (title, unit), room, (measure, font)),
        NameFit::Whole => {
            let size = font * NAME_SIZE_MIN;
            if measure.width(out, size) <= room {
                let size = font * room / width;
                let width = measure.width(out, size);
                return Some(Fitted {
                    size,
                    width,
                    has_full_size: false,
                    ..whole
                });
            }
            wrap(out, room, (measure, size))
                .map(|(width, lines)| Fitted {
                    size,
                    width,
                    lines,
                    is_cut: false,
                    has_full_size: false,
                })
                .or_else(|| cut(out, (title, unit), room, (measure, size)))
        }
    }
}

/// Writes `title…, unit`, without what is empty.
fn write_name(out: &mut String, title: &str, end: &str, unit: &str) {
    out.clear();
    out.push_str(title);
    out.push_str(end);
    if !out.is_empty() && !unit.is_empty() {
        out.push_str(", ");
    }
    out.push_str(unit);
}

/// Cuts a name from its end, before its unit; the unit alone where not even three characters have room.
fn cut(
    out: &mut String,
    (title, unit): (&str, &str),
    room: f32,
    (measure, size): (&dyn Measure, f32),
) -> Option<Fitted> {
    let count = title.chars().count();
    let fitted = |width: f32| Fitted {
        size,
        width,
        lines: 1,
        is_cut: true,
        has_full_size: false,
    };
    for keep in (NAME_MIN..count).rev() {
        let end = title
            .char_indices()
            .nth(keep)
            .map_or(title.len(), |(i, _)| i);
        write_name(out, title[..end].trim_end(), "…", unit);
        let width = measure.width(out, size);
        if width <= room {
            return Some(fitted(width));
        }
    }
    write_name(out, "", "", unit);
    let width = measure.width(out, size);
    (!unit.is_empty() && !title.is_empty() && width <= room).then(|| fitted(width))
}

/// Breaks the name in `out` between its words. Gives its width and how many lines it has; `None` for too many, or for a
/// word longer than a line.
fn wrap(out: &mut String, room: f32, (measure, size): (&dyn Measure, f32)) -> Option<(f32, usize)> {
    let (mut from, mut width) = (0, 0.0f32);
    for lines in 1..=NAME_LINES_MAX {
        let (line, rest) = split(&out[from..], room, |t| measure.width(t, size));
        let long = measure.width(line, size);
        let end = from + line.len();
        width = width.max(long);
        if rest.is_empty() {
            return (long <= room).then_some((width, lines));
        }
        let next = out.len() - rest.len();
        // a word cut in two has no space between its parts
        if next == end {
            return None;
        }
        out.replace_range(end..next, "\n");
        from = end + 1;
    }
    None
}

/// What each of two names in one row gets of `room`: its own width where both fit, else the shorter one first.
fn share([a, b]: [f32; 2], room: f32) -> [f32; 2] {
    let half = room / 2.0;
    if a + b <= room {
        [a, b]
    } else if a <= half {
        [a, room - a]
    } else if b <= half {
        [room - b, b]
    } else {
        [half, half]
    }
}

/// The names over a pane and the room of each.
fn heads<'a>(
    chart: &'a Chart,
    at: usize,
    state: &'a State,
    (rect, place): (&Rect, &'a Place),
    (canvas, text): (&Canvas<'_>, &mut String),
) -> Heads<'a> {
    let room = &canvas.name_room;
    let mut all: Heads<'a> = [None, None, None];
    let edge = state.area.max[0] + state.gutters[1];
    let mut seat =
        |i: usize, seat: (f32, bool, f32), of: AxisPart, title: &'a str, unit: &'a str| {
            write_name(text, title, "", unit);
            let (x, is_right, before) = seat;
            let width = if text.is_empty() {
                0.0
            } else {
                canvas.measure.width(text, canvas.font) + before + room.after
            };
            let seat = Seat {
                x,
                is_right,
                before,
                room: width,
            };
            all[i] = Some((seat, of, title, unit));
        };
    let mut from = rect.min[0];
    if let Place::Xy { x, y, .. } = place {
        if has_numbers(chart, at, UP)
            && let Some(axis) = axis_of(chart, at, UP)
        {
            from = level(x, state.at_zero[0], rect.min[0]) + NAME_GAP;
            let of = AxisPart::Axis(AxisSide::Up);
            seat(
                0,
                (from, false, room.before_left),
                of,
                &axis.title,
                state.ticks[Y].unit(),
            );
        }
        let end = (rect.max[0] - NAME_GAP, true, room.before_right);
        let unit = state.ticks[FAR_SIDE].unit();
        if let Some(axis) = axis_of(chart, at, RIGHT) {
            seat(1, end, AxisPart::Axis(AxisSide::Right), &axis.title, unit);
        } else if let Some((second, _)) = second_up(chart, at, y) {
            seat(1, end, AxisPart::Second(AxisSide::Up), &second.title, unit);
        }
    }
    if let Some((heat, _)) = heat_of(&chart.panes[at]) {
        let end = (edge, true, 0.0);
        seat(
            2,
            end,
            AxisPart::Colours,
            &heat.title,
            state.ticks[COLOURS].unit(),
        );
    }
    // the bar's name is alone beyond the plot where an axis at the right has its own
    let [left, right, colours] = &mut all;
    if right.is_some()
        && let Some((seat, ..)) = colours
    {
        seat.room = seat.room.min(edge - rect.max[0] - NAME_GAP);
    }
    let other = right.as_mut().or(colours.as_mut()).map(|(seat, ..)| seat);
    let end = other.as_ref().map_or(rect.max[0], |s| s.x);
    match (left.as_mut().map(|(seat, ..)| seat), other) {
        (Some(a), Some(b)) => {
            [a.room, b.room] = share([a.room, b.room], end - from - NAME_GAP);
        }
        (Some(only), None) | (None, Some(only)) => only.room = only.room.min(end - from),
        (None, None) => {}
    }
    all
}

/// The lines that the names of a pane want in print beside the first.
pub(super) fn name_rows(
    chart: &Chart,
    at: usize,
    state: &State,
    (rect, place): (&Rect, &Place),
    (canvas, text): (&Canvas<'_>, &mut String),
) -> NameRows {
    let is_print = canvas.name_fit == NameFit::Whole;
    let mut above = 1;
    for (seat, _, title, unit) in heads(chart, at, state, (rect, place), (canvas, &mut *text))
        .into_iter()
        .flatten()
        .filter(|_| is_print)
    {
        let room = seat.room - seat.before - canvas.name_room.after;
        above = above.max(fit(text, (title, unit), room, canvas).map_or(1, |f| f.lines));
    }
    let mut below = 0;
    if let Place::Xy { x, .. } = place
        && has_numbers(chart, at, ACROSS)
        && let Some(axis) = axis_of(chart, at, ACROSS)
    {
        let names = (axis.title.as_str(), state.ticks[X].unit());
        let whole = rect.size()[0];
        let to_right = grows(x);
        let end = if to_right {
            rect.max[0]
        } else {
            rect.min[0] + NAME_GAP
        };
        let shared = if axis.scale == Scale::Names {
            whole
        } else {
            name_room(&state.ticks[X], (end, to_right), whole)
        };
        let after = canvas.name_room.after;
        let is_in =
            fit(text, names, shared - after, canvas).is_some_and(|f| !is_print || f.is_whole());
        // on a screen only where not even the unit has room beside the numbers, and never in a small picture
        if !is_in && (is_print || !is_small(canvas)) {
            below = fit(text, names, whole - after, canvas).map_or(0, |f| f.lines);
        }
    }
    NameRows {
        above: (above - 1) as u8,
        below: below as u8,
    }
}

/// The room of a name that ends at `end` in the row of the numbers across, or in that of what they have in common: a
/// part of the width, and never so much that fewer than two numbers stay.
fn name_room(ticks: &Ticks, (end, to_right): (f32, bool), width: f32) -> f32 {
    let far = |[at, width]: [f32; 2]| {
        let edge = at + if to_right { width / 2.0 } else { -width / 2.0 };
        (end - edge) * if to_right { 1.0 } else { -1.0 } - NAME_GAP
    };
    // the two that leave the most room
    let mut most = [0.0f32; 2];
    let mut add = |room: f32| {
        if room > most[0] {
            most = [room, most[0]];
        } else if room > most[1] {
            most[1] = room;
        }
    };
    let has_groups = !ticks.groups().is_empty();
    if has_groups {
        ticks
            .groups()
            .iter()
            .for_each(|g| add(far(ticks.group_at(g))));
    } else {
        let numbers = ticks.list().iter().filter(|t| ticks.number(t).is_some());
        numbers.for_each(|t| add(far([ticks.middle(t), ticks.width(t)])));
    }
    most[usize::from(!has_groups)].min(width * NAME_SHARE)
}

/// A line of an axis: its ends in the plot, how far its arrowhead is beyond, and which axis it is.
struct Shaft {
    edge: Edge,
    from: [f32; 2],
    to: [f32; 2],
    /// `None` for an axis whose numbers stand at another pane.
    beyond: Option<f32>,
}

/// The numbers of an axis across with its name in their row, or under them.
struct Row<'a> {
    edge: Edge,
    of: AxisPart,
    ticks: &'a Ticks,
    names: [&'a str; 2],
    /// The middle of the row of the numbers.
    y: f32,
    /// Where the name ends, and whether that is its right end.
    end: (f32, bool),
    /// How many rows under the numbers it has its own, 0 for one in theirs.
    own: usize,
}

impl Sheet<'_> {
    /// A line of an axis with its arrowhead.
    fn shaft(&mut self, shaft: &Shaft) {
        let small = usize::from(is_small(self.canvas));
        let scale = [1.0, SMALL][small];
        let way = [0, 1].map(|i| {
            let d = shaft.to[i] - shaft.from[i];
            if d == 0.0 { 0.0 } else { d.signum() }
        });
        // so far on, and so far to the side
        let at = |on: f32, side: f32| {
            [
                shaft.to[0] + way[0] * on - way[1] * side,
                shaft.to[1] + way[1] * on + way[0] * side,
            ]
        };
        let end = shaft
            .beyond
            .map_or(shaft.to, |b| at(b - HEAD_LINE * scale, 0.0));
        let stroke = Stroke {
            ink: Ink::Axis,
            width: LINE[small],
            dash: Dash::Solid,
        };
        let part = Part::Axis(shaft.edge);
        let points = self.scene.add_points([shaft.from, end]);
        self.scene
            .add(self.pane, part, Form::Line { points, stroke });
        let Some(tip) = shaft.beyond else { return };
        let [_, [back, half], [notch, _]] = HEAD.map(|p| p.map(|v| v * scale));
        let points = [
            at(tip, 0.0),
            at(tip - back, half),
            at(tip - notch, 0.0),
            at(tip - back, -half),
        ];
        let points = self.scene.add_points(points);
        let form = Form::Fill {
            points,
            ink: Ink::Axis,
            strength: 1.0,
        };
        self.scene.add(self.pane, part, form);
    }

    /// The faint lines that close the sides of a pane without an axis.
    fn closing(&mut self, rect: &Rect, open: [bool; 4]) {
        let ([x0, y0], [x1, y1]) = (rect.min, rect.max);
        let sides = [
            [[x0, y0], [x1, y0]],
            [[x1, y0], [x1, y1]],
            [[x0, y1], [x1, y1]],
            [[x0, y0], [x0, y1]],
        ];
        let from = self.scene.points.len();
        for (side, _) in sides.iter().zip(open).filter(|(_, is_open)| *is_open) {
            self.scene.points.extend(side);
        }
        let points = self.scene.points_since(from);
        if !points.is_empty() {
            let stroke = Stroke::thin(Ink::Grid(Weight::Main));
            let form = Form::Segments { points, stroke };
            self.scene.add(self.pane, Part::Frame, form);
        }
    }

    /// The ruler's ticks of an axis, outward from the side of the plot at `line`.
    fn ruler(&mut self, ticks: &Ticks, edge: Edge, line: f32) {
        let i = usize::from(matches!(edge, Edge::Left | Edge::Right));
        let out = if matches!(edge, Edge::Left | Edge::Above) {
            -TICK
        } else {
            TICK
        };
        for is_main in [false, true] {
            let from = self.scene.points.len();
            let notches = ticks.notches().iter();
            for notch in notches.filter(|n| (n.len >= TICK_MAIN) == is_main && n.len > 0.0) {
                let (mut a, mut b) = ([line; 2], [line + out * notch.len; 2]);
                (a[i], b[i]) = (notch.at, notch.at);
                self.scene.points.extend([a, b]);
            }
            let points = self.scene.points_since(from);
            if !points.is_empty() {
                let stroke = Stroke::thin(if is_main { Ink::Axis } else { Ink::Frame });
                let form = Form::Segments { points, stroke };
                self.scene.add(self.pane, Part::Axis(edge), form);
            }
        }
    }

    /// The grid, the lines, the numbers and the names of the axes.
    pub(super) fn xy(&mut self, chart: &Chart, state: &State, (rect, place): (&Rect, &Place)) {
        let (at, ticks) = (self.pane, &state.ticks);
        let Place::Xy { x, y, right } = place else {
            return;
        };
        // an axis without a number leaves the lines to the one at the right
        let is_bare = ticks[Y].list().is_empty() && right.is_some();
        let up = if is_bare { FAR_SIDE } else { Y };
        for weight in [Weight::Fine, Weight::Main, Weight::Zero] {
            self.lines([Some(&ticks[X]), Some(&ticks[up])], weight, rect);
        }
        let has_right = right.is_some() || second_up(chart, at, y).is_some();
        let base = level(y, state.at_zero[1], rect.max[1]);
        let side = level(x, state.at_zero[0], rect.min[0]);
        self.closing(
            rect,
            [
                second_across(chart, at).is_none(),
                !has_right,
                base != rect.max[1],
                is_bare || side != rect.min[0],
            ],
        );
        let line = (!is_bare).then_some(side);
        self.uprights(chart, state, (rect, place), (line, has_right));
        self.levels(chart, state, (rect, place), (base, has_right));
    }

    /// The axes up: at the left at `line`, unless it has no number, and at the right.
    fn uprights(
        &mut self,
        chart: &Chart,
        state: &State,
        (rect, place): (&Rect, &Place),
        (line, has_right): (Option<f32>, bool),
    ) {
        let (at, ticks) = (self.pane, &state.ticks);
        let Place::Xy { y, right, .. } = place else {
            return;
        };
        let over = reach(self.canvas);
        // over a row of numbers the arrows up go on to their names
        let second = second_across(chart, at);
        let above = over + second.map_or(0.0, |_| self.row() + NUMBER_DROP);
        let crossed = Crossed::of(chart, at, state, (rect, place));
        let [[x0, y0], [x1, y1]] = [rect.min, rect.max];
        let upright = |edge: Edge, x: f32, is_down: bool, has_head: bool| {
            let (from, to, tip) = if is_down {
                (y0, y1, over)
            } else {
                (y1, y0, above)
            };
            Shaft {
                edge,
                from: [x, from],
                to: [x, to],
                beyond: has_head.then_some(tip),
            }
        };
        if let Some(side) = line {
            self.shaft(&upright(
                Edge::Left,
                side,
                grows(y),
                has_head(chart, at, UP),
            ));
        }
        if has_numbers(chart, at, UP) {
            self.ruler(&ticks[Y], Edge::Left, x0);
            self.side_numbers(&ticks[Y], Edge::Left, x0, crossed.at(0));
        }
        if has_right {
            let is_down = right.as_ref().map_or_else(
                || ticks[FAR_SIDE].list().len() > 1 && ticks_grow(&ticks[FAR_SIDE]),
                grows,
            );
            let is_named = axis_of(chart, at, RIGHT).is_some_and(|a| a.scale == Scale::Names);
            self.shaft(&upright(Edge::Right, x1, is_down, !is_named));
            self.ruler(&ticks[FAR_SIDE], Edge::Right, x1);
            self.side_numbers(&ticks[FAR_SIDE], Edge::Right, x1, crossed.at(1));
        }
    }

    /// The axes across: under the pane, its line at `base`, and the second one over it.
    fn levels(
        &mut self,
        chart: &Chart,
        state: &State,
        (rect, place): (&Rect, &Place),
        (base, has_right): (f32, bool),
    ) {
        let (at, ticks) = (self.pane, &state.ticks);
        let Place::Xy { x, .. } = place else {
            return;
        };
        let over = reach(self.canvas);
        let [[x0, y0], [x1, y1]] = [rect.min, rect.max];
        let across = |edge: Edge, y: f32, to_right: bool, has_head: bool| {
            let (from, to) = if to_right { (x0, x1) } else { (x1, x0) };
            Shaft {
                edge,
                from: [from, y],
                to: [to, y],
                beyond: has_head.then_some(over),
            }
        };
        self.shaft(&across(
            Edge::Below,
            base,
            grows(x),
            has_head(chart, at, ACROSS),
        ));
        let Some(axis) = axis_of(chart, at, ACROSS) else {
            return;
        };
        // where a name ends: at the tip of the arrow, unless something else stands there
        let end = |to_right: bool, edge: Edge| {
            let [left, right] = passed(chart, at, place, edge);
            let x = match (to_right, right, left) {
                (true, true, _) => x1 - NAME_GAP,
                (true, ..) if has_right || state.has_heat => x1,
                (true, ..) if edge == Edge::Below && !has_head(chart, at, ACROSS) => x1,
                (true, ..) => x1 + over,
                (false, _, true) => x0 + NAME_GAP,
                (false, ..) => x0,
            };
            (x, to_right)
        };
        let half = self.row() / 2.0;
        if has_numbers(chart, at, ACROSS) {
            self.ruler(&ticks[X], Edge::Below, y1);
            let groups = usize::from(has_groups(axis));
            let has_own = axis.scale == Scale::Names || state.names.below > 0;
            self.across(&Row {
                edge: Edge::Below,
                of: AxisPart::Axis(AxisSide::Across),
                ticks: &ticks[X],
                names: [&axis.title, ticks[X].unit()],
                y: y1 + NUMBER_DROP + half,
                end: end(grows(x), Edge::Below),
                own: if has_own { 1 + groups } else { 0 },
            });
        }
        if let Some(second) = second_across(chart, at) {
            let to_right = ticks_grow(&ticks[ABOVE]);
            self.shaft(&across(Edge::Above, y0, to_right, true));
            self.ruler(&ticks[ABOVE], Edge::Above, y0);
            self.across(&Row {
                edge: Edge::Above,
                of: AxisPart::Second(AxisSide::Across),
                ticks: &ticks[ABOVE],
                names: [&second.title, ticks[ABOVE].unit()],
                y: y0 - NUMBER_DROP - half,
                end: end(to_right, Edge::Above),
                own: 0,
            });
        }
    }

    /// The numbers of an axis up beside `line`; one where a line across leaves the plot stands further out.
    fn side_numbers(&mut self, ticks: &Ticks, edge: Edge, line: f32, crossed: &[f32]) {
        let size = self.canvas.font;
        let out = if edge == Edge::Left { -1.0 } else { 1.0 };
        for tick in ticks.list() {
            let Some(text) = ticks.number(tick) else {
                continue;
            };
            let (width, along) = (ticks.width(tick), ticks.middle(tick));
            let gap = number_gap(along, self.canvas, crossed);
            self.text.clear();
            self.text.push_str(text);
            let at = [line + out * (gap + width / 2.0), along];
            self.put(Part::Number(edge), at, size, width);
        }
    }

    /// The numbers of an axis across, what they have in common, and its name; a number that the name needs gives way.
    fn across(&mut self, row: &Row<'_>) {
        let (canvas, height) = (self.canvas, self.row());
        let area = self.scene.panes[self.pane].rect;
        let after = canvas.name_room.after;
        let has_groups = !row.ticks.groups().is_empty();
        let (end, is_right) = row.end;
        let rows = if row.own > 0 {
            row.own
        } else {
            usize::from(has_groups)
        };
        let name_y = row.y + height * rows as f32;
        let whole = self.whole(row.names);
        let room = if row.own > 0 {
            area.size()[0]
        } else {
            name_room(row.ticks, row.end, area.size()[0])
        };
        let fitted = fit(self.text, row.names.into(), room - after, canvas);
        let is_cut = fitted.as_ref().map_or(row.names != [""; 2], |f| f.is_cut);
        let name = fitted.map(|f| {
            let width = f.width + after;
            let from = if is_right { end - width } else { end };
            let lines = f.lines as f32;
            let rect = Rect {
                min: [from, name_y - height / 2.0],
                max: [from + width, name_y + height * (lines - 0.5)],
            };
            let seat = (if is_right { from + f.width } else { from }, is_right);
            self.name_lines(row.edge, &f, seat, name_y);
            rect
        });
        self.note(row.edge, is_cut);
        let is_free = |at: f32, width: f32, y: f32| {
            let is_apart = |n: &Rect| {
                y != name_y
                    || at + width / 2.0 + NAME_GAP <= n.min[0]
                    || at - width / 2.0 - NAME_GAP >= n.max[0]
            };
            name.as_ref().is_none_or(is_apart)
        };
        let size = canvas.font;
        for tick in row.ticks.list() {
            let Some(text) = row.ticks.number(tick) else {
                continue;
            };
            let (width, along) = (row.ticks.width(tick), row.ticks.middle(tick));
            if is_free(along, width, row.y) {
                self.text.clear();
                self.text.push_str(text);
                self.put(Part::Number(row.edge), [along, row.y], size, width);
            }
        }
        let y = row.y + height;
        for group in row.ticks.groups() {
            let [along, width] = row.ticks.group_at(group);
            if is_free(along, width, y) {
                self.text.clear();
                self.text.push_str(row.ticks.group(group));
                self.put(Part::Group(row.edge), [along, y], size, width);
            }
        }
        let half = height / 2.0;
        let numbers = Rect {
            min: [area.min[0], row.y - half],
            max: [
                area.max[0],
                row.y + half + if has_groups { height } else { 0.0 },
            ],
        };
        self.scene.axes.push(AxisPlace {
            pane: self.pane,
            of: row.of,
            name,
            numbers,
            whole,
            is_cut,
            is_free: false,
        });
    }

    /// Keeps the whole name of an axis in the scene.
    fn whole(&mut self, [title, unit]: [&str; 2]) -> Run {
        write_name(self.text, title, "", unit);
        self.scene.add_text(self.text)
    }

    /// Writes the lines in the text of the sheet, the first at the height `y`, from `x` or up to it.
    fn name_lines(&mut self, edge: Edge, fitted: &Fitted, (x, is_right): (f32, bool), y: f32) {
        let text = std::mem::take(self.text);
        for (k, line) in text.split('\n').enumerate() {
            let width = if fitted.lines == 1 {
                fitted.width
            } else {
                self.canvas.measure.width(line, fitted.size)
            };
            let middle = if is_right {
                x - width / 2.0
            } else {
                x + width / 2.0
            };
            let run = self.scene.add_text(line);
            let text = Text {
                at: [middle, y + self.row() * k as f32],
                run,
                size: fitted.size,
                width,
                ink: Ink::Text,
                halo: false,
            };
            self.taken.text(text.rect());
            self.scene
                .add(self.pane, Part::Title(edge), Form::Text(text));
        }
        *self.text = text;
    }

    /// In print a name without room is told as left out; on a screen the axis' own place says so.
    fn note(&mut self, edge: Edge, is_cut: bool) {
        if is_cut && self.canvas.name_fit == NameFit::Whole {
            self.scene.left_out.push(LeftOut {
                pane: self.pane,
                part: Part::Title(edge),
                row: None,
            });
        }
    }

    /// The names over a pane, level at the arrowheads.
    pub(super) fn top_names(
        &mut self,
        chart: &Chart,
        state: &State,
        (rect, place): (&Rect, &Place),
    ) {
        let (at, canvas, row) = (self.pane, self.canvas, self.row());
        let room = canvas.name_room;
        let mut heads = heads(chart, at, state, (rect, place), (canvas, &mut *self.text));
        let has_second = axis_of(chart, at, ACROSS).is_some_and(|a| a.second.is_some());
        let base = rect_top(state, rect)
            - if has_second && has_first(chart, at) {
                row + NUMBER_DROP
            } else {
                0.0
            };
        // the letters stand beside the tip
        let low = base - 1.0 - row + canvas.font * 0.27;
        let line = |y: f32| [y - row / 2.0, y + row / 2.0];
        let is_xy = matches!(place, Place::Xy { .. });
        let free = room.free_right;
        if is_xy && free > 0.0 && heads[1].is_none() && heads[2].is_none() {
            let width = rect.size()[0];
            if free <= width / 2.0 {
                if let Some((seat, ..)) = &mut heads[0] {
                    seat.room = seat.room.min(rect.max[0] - free - NAME_GAP - seat.x);
                }
                let [top, end] = line(low);
                let spot = Rect {
                    min: [rect.max[0] - free, top],
                    max: [rect.max[0], end],
                };
                self.scene.axes.push(AxisPlace {
                    pane: at,
                    of: AxisPart::Axis(AxisSide::Right),
                    name: Some(spot),
                    numbers: spot,
                    whole: Run::default(),
                    is_cut: false,
                    is_free: true,
                });
            }
        }
        for (seat, of, title, unit) in heads.into_iter().flatten() {
            let edge = if of == AxisPart::Axis(AxisSide::Up) {
                Edge::Left
            } else {
                Edge::Right
            };
            let whole = self.whole([title, unit]);
            let beside = seat.before + room.after;
            let fitted = fit(self.text, (title, unit), seat.room - beside, canvas);
            let is_cut = fitted
                .as_ref()
                .map_or(!(title.is_empty() && unit.is_empty()), |f| f.is_cut);
            let name = fitted.map(|f| {
                let y = low - row * (f.lines - 1) as f32;
                let width = f.width + beside;
                let from = if seat.is_right {
                    seat.x - width
                } else {
                    seat.x
                };
                let x = from + seat.before + if seat.is_right { f.width } else { 0.0 };
                self.name_lines(edge, &f, (x, seat.is_right), y);
                Rect {
                    min: [from, line(y)[0]],
                    max: [from + width, line(low)[1]],
                }
            });
            self.note(edge, is_cut);
            self.scene.axes.push(AxisPlace {
                pane: at,
                of,
                name,
                numbers: side_rect(state, rect, of),
                whole,
                is_cut,
                is_free: false,
            });
        }
    }

    /// The bar of the colours at the right, with its numbers.
    pub(super) fn colours(&mut self, state: &State, rect: &Rect) {
        let ticks = &state.ticks[COLOURS];
        let left = side_rect(state, rect, AxisPart::Colours).min[0];
        let from = self.scene.bytes.len() as u32;
        self.scene.bytes.extend((1..=255u8).rev());
        let bytes = Run {
            from,
            to: from + 255,
        };
        let bar = Rect {
            min: [left, rect.min[1]],
            max: [left + BAR, rect.max[1]],
        };
        let form = Form::Raster {
            rect: bar,
            size: [1, 255],
            bytes,
        };
        self.scene.add(self.pane, Part::Frame, form);
        self.side_numbers(ticks, Edge::Right, left + BAR, &[]);
    }
}

/// The top of a pane whose names stand over it.
fn rect_top(state: &State, rect: &Rect) -> f32 {
    // a round plane is smaller than its place
    state.area.min[1].min(rect.min[1])
}

/// Where the numbers at a side stand, up to the edge of the pane's place; those of the colours with their bar.
fn side_rect(state: &State, rect: &Rect, of: AxisPart) -> Rect {
    let right = state.area.max[0] + state.gutters[1];
    let bar = right - state.bar;
    let [from, to] = match of {
        AxisPart::Axis(AxisSide::Up) => [rect.min[0] - state.gutters[0], rect.min[0]],
        AxisPart::Colours => [bar, right],
        _ if state.has_heat => [rect.max[0], bar],
        _ => [rect.max[0], right],
    };
    Rect {
        min: [from, rect.min[1]],
        max: [to, rect.max[1]],
    }
}
